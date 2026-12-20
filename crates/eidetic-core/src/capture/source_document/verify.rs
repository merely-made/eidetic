use crate::capture::{CaptureError, SourceAnnotator, StoredSourceDocument};
use crate::{ManifestId, PrivacyClass, ProvenanceOrigin, TypedPayload};

fn manifest_id(value: &str) -> Result<ManifestId, String> {
    serde_json::from_value(serde_json::Value::String(value.to_owned()))
        .map_err(|error| format!("source manifest identity: {error}"))
}

async fn checked_manifest(
    store: &mut dyn crate::Store,
    id: ManifestId,
) -> Result<crate::BlobManifest, CaptureError> {
    let manifest = crate::manifest::load_manifest(store, id)
        .await
        .map_err(|error| CaptureError::from(error).context("source manifest read"))?
        .ok_or_else(|| format!("source manifest {id} is missing"))?;
    if manifest.privacy != PrivacyClass::LocalOnly {
        return Err(format!("source manifest {id} is not private local evidence").into());
    }
    if manifest.manifest_version != crate::BlobManifest::LEGACY_VERSION {
        return Err("Scoped source evidence needs a custody-aware reader".into());
    }
    let key = format!("blob:{}", manifest.content_hash.to_hex());
    if !manifest
        .sources
        .iter()
        .any(|source| matches!(source, crate::BlobSource::Local { key: local } if local == &key))
    {
        return Err(format!("source manifest {id} has no exact local payload").into());
    }
    let bytes = store
        .get(&key)
        .await
        .map_err(|error| CaptureError::from(error).context("source payload read"))?
        .ok_or_else(|| format!("source payload {id} is missing"))?;
    if manifest.verify_content(&bytes).is_err() {
        return Err(format!("source payload integrity mismatch at {id}").into());
    }
    Ok(manifest)
}

pub async fn verify_source_document<A: SourceAnnotator>(
    store: &mut dyn crate::Store,
    annotator: &A,
    stored: &StoredSourceDocument,
) -> Result<(), String> {
    verify_source_document_typed(store, annotator, stored)
        .await
        .map_err(|error| error.to_string())
}

pub async fn verify_source_document_typed<A: SourceAnnotator>(
    store: &mut dyn crate::Store,
    annotator: &A,
    stored: &StoredSourceDocument,
) -> Result<(), CaptureError> {
    let raw_id = manifest_id(&stored.raw_manifest)?;
    let annotation_id = manifest_id(&stored.annotation_manifest)?;
    let raw_manifest = checked_manifest(store, raw_id).await?;
    let annotation_manifest = checked_manifest(store, annotation_id).await?;
    let record = annotator
        .load(store, annotation_id)
        .await
        .map_err(|error| error.context("source annotation validation"))?
        .ok_or_else(|| "source annotation is missing".to_string())?;
    let evidence = annotator
        .evidence(&record)
        .ok_or_else(|| "source annotation lacks acquisition evidence".to_string())?;
    if !evidence.authoritative
        || !evidence.source_dom
        || !evidence.is_html()
        || evidence.raw_manifest != Some(raw_id)
        || evidence.capture_hash != raw_manifest.content_hash
        || evidence.has_replay_manifest
        || !matches!(raw_manifest.provenance.origin, ProvenanceOrigin::Imported { .. })
        || annotation_manifest.created_at != evidence.captured_at
        || annotation_manifest.provenance.generated_at != evidence.captured_at
        || annotation_manifest.provenance.origin != ProvenanceOrigin::Generated
    {
        return Err("source annotation and raw acquisition provenance disagree".into());
    }
    crate::load_typed::<crate::models::OpaqueBlob>(store, &mut crate::NoFetcher, raw_id)
        .await
        .map_err(|error| CaptureError::from(error).context("raw source validation"))?
        .ok_or_else(|| "raw source is missing".to_string())?;
    Ok(())
}

pub async fn verify_scoped_source_document<A: SourceAnnotator>(
    store: &mut dyn crate::Store,
    sealer: &dyn crate::PayloadSealer,
    scope: crate::custody::CustodyScope,
    annotator: &A,
    stored: &StoredSourceDocument,
) -> Result<(), CaptureError> {
    let raw_id = manifest_id(&stored.raw_manifest)?;
    let annotation_id = manifest_id(&stored.annotation_manifest)?;
    let raw = crate::manifest::load_manifest(store, raw_id)
        .await?
        .ok_or("Scoped acquisition raw manifest is missing")?;
    let annotation = crate::manifest::load_manifest(store, annotation_id)
        .await?
        .ok_or("Scoped acquisition annotation manifest is missing")?;
    if raw.custody_scope()? != Some(scope)
        || annotation.custody_scope()? != Some(scope)
        || raw.privacy != annotation.privacy
        || raw.privacy == PrivacyClass::PublicPortable
        || raw.schema != crate::models::OpaqueBlob::schema_ref()
        || annotation.schema != A::Record::schema_ref()
    {
        return Err("Scoped acquisition has conflicting roles or custody".into());
    }
    crate::resolve_sealed_blob(store, &mut crate::NoFetcher, Some(sealer), &raw).await?;
    let annotation_bytes =
        crate::resolve_sealed_blob(store, &mut crate::NoFetcher, Some(sealer), &annotation).await?;
    let record = A::Record::deserialize_from_bytes(&annotation_bytes)?;
    annotator.validate(&record)?;
    let evidence = annotator
        .evidence(&record)
        .ok_or("Scoped acquisition annotation lacks evidence")?;
    if !evidence.authoritative
        || !evidence.source_dom
        || !evidence.is_html()
        || evidence.final_source.is_empty()
        || evidence.captured_at == crate::Timestamp::ZERO
        || evidence.raw_manifest != Some(raw_id)
        || evidence.capture_hash != raw.content_hash
        || evidence.has_replay_manifest
    {
        return Err("Scoped source annotation and raw acquisition disagree".into());
    }
    Ok(())
}
