use super::receipt::{key, put_receipt, read_receipt};
use super::{SEALED_TAG, load, parse_id, save};
use crate::PayloadSealer;
use crate::capture::{
    CaptureError, CaptureRequest, DepositReceipt, FetchedDocument, SourceAnnotator, SourceIdentity,
    StoredSourceDocument, is_html,
};
use crate::models::OpaqueBlob;

const MAX_CUSTODY_PAYLOAD: usize = 512 * 1024;

fn within_limit(document: &FetchedDocument) -> Result<(), CaptureError> {
    if document.bytes.len() > MAX_CUSTODY_PAYLOAD || document.body.len() > MAX_CUSTODY_PAYLOAD {
        return Err("Private source exceeds the custody payload limit".into());
    }
    Ok(())
}

fn check_document<A: SourceAnnotator>(
    annotator: &A,
    document: &FetchedDocument,
) -> Result<A::Record, CaptureError> {
    if document.acquired_at_ms == 0 || !is_html(document.content_type.as_deref()) {
        return Err("sealed capture needs observed HTML acquisition".into());
    }
    if document.effective_url.is_none() {
        return Err("sealed capture needs final URL".into());
    }
    annotator.annotate(document)
}

async fn resolve_document<'a>(
    store: &mut dyn crate::Store,
    sealer: &dyn PayloadSealer,
    source: &SourceIdentity,
    have_receipt: bool,
    document: Option<&'a FetchedDocument>,
) -> Result<std::borrow::Cow<'a, FetchedDocument>, CaptureError> {
    match document {
        Some(doc) if SourceIdentity::of(doc) == *source => Ok(std::borrow::Cow::Borrowed(doc)),
        _ if have_receipt => {
            let raw: OpaqueBlob = load(store, sealer, parse_id(&source.hash)?).await?;
            let body: OpaqueBlob = load(store, sealer, parse_id(&source.body_hash)?).await?;
            let recovered = FetchedDocument {
                bytes: raw.0,
                body: String::from_utf8(body.0)
                    .map_err(|_| "sealed capture decoded body invalid")?,
                effective_url: source.effective_url.clone(),
                content_type: source.content_type.clone(),
                acquired_at_ms: source.acquired_at_ms,
            };
            if SourceIdentity::of(&recovered) != *source {
                return Err("sealed capture recovery identity mismatch".into());
            }
            Ok(std::borrow::Cow::Owned(recovered))
        }
        _ => Err("sealed capture request does not match live source".into()),
    }
}

pub async fn capture_request<A: SourceAnnotator>(
    store: &mut dyn crate::Store,
    sealer: &dyn PayloadSealer,
    annotator: &A,
    request: &CaptureRequest,
    document: Option<&FetchedDocument>,
) -> Result<StoredSourceDocument, CaptureError> {
    let source = request
        .source
        .as_ref()
        .ok_or("sealed capture missing source identity")?;
    let existing = held_receipt(store, sealer, request).await?;
    if let Some(stored) = existing.as_ref().and_then(|held| held.stored.as_ref()) {
        verify(store, sealer, annotator, request, stored).await?;
        return Ok(stored.clone());
    }
    let document = resolve_document(store, sealer, source, existing.is_some(), document).await?;
    within_limit(&document)?;
    let record = check_document(annotator, &document)?;
    let started = existing.is_some();
    deposit(
        store, sealer, annotator, request, &document, &record, started, false,
    )
    .await
}

pub async fn accept_request<A: SourceAnnotator>(
    store: &mut dyn crate::Store,
    sealer: &dyn PayloadSealer,
    annotator: &A,
    request: &CaptureRequest,
    document: &FetchedDocument,
    record: &A::Record,
) -> Result<StoredSourceDocument, CaptureError> {
    let source = request
        .source
        .as_ref()
        .ok_or("sealed capture missing source identity")?;
    if SourceIdentity::of(document) != *source {
        return Err("sealed capture request does not match the arriving source".into());
    }
    within_limit(document)?;
    check_acquisition(annotator, record, source)?;
    let existing = held_receipt(store, sealer, request).await?;
    if let Some(stored) = existing.as_ref().and_then(|held| held.stored.as_ref()) {
        verify(store, sealer, annotator, request, stored).await?;
        return Ok(stored.clone());
    }
    let started = existing.is_some();
    deposit(
        store, sealer, annotator, request, document, record, started, true,
    )
    .await
}

async fn held_receipt(
    store: &mut dyn crate::Store,
    sealer: &dyn PayloadSealer,
    request: &CaptureRequest,
) -> Result<Option<DepositReceipt>, CaptureError> {
    let existing = read_receipt(store, sealer, &key(request.id)).await?;
    if existing
        .as_ref()
        .is_some_and(|held| held.request != *request)
    {
        return Err("sealed capture request identity conflict".into());
    }
    Ok(existing)
}

#[allow(clippy::too_many_arguments)]
async fn deposit<A: SourceAnnotator>(
    store: &mut dyn crate::Store,
    sealer: &dyn PayloadSealer,
    annotator: &A,
    request: &CaptureRequest,
    document: &FetchedDocument,
    record: &A::Record,
    started: bool,
    saved: bool,
) -> Result<StoredSourceDocument, CaptureError> {
    let annotation_bytes = crate::TypedPayload::serialize_to_bytes(record)
        .map_err(|_| "sealed annotation encoding")?;
    if annotation_bytes.len() > MAX_CUSTODY_PAYLOAD {
        return Err("Private source exceeds the custody payload limit".into());
    }
    let raw = crate::ManifestId::of_blob(&document.bytes);
    let annotation_id = crate::ManifestId::of_blob(&annotation_bytes);
    let body_id = crate::ManifestId::of_blob(document.body.as_bytes());
    let schema = annotator.schema_manifest();
    if raw == annotation_id
        || body_id == annotation_id
        || raw == schema
        || body_id == schema
        || annotation_id == schema
    {
        return Err("sealed capture artifact roles collide".into());
    }
    if !started {
        put_receipt(
            store,
            sealer,
            &DepositReceipt {
                request: request.clone(),
                stored: None,
                saved: false,
            },
        )
        .await?;
    }
    save(
        store,
        sealer,
        &OpaqueBlob(document.bytes.clone()),
        document.acquired_at_ms,
    )
    .await?;
    save(
        store,
        sealer,
        &OpaqueBlob(document.body.as_bytes().to_vec()),
        document.acquired_at_ms,
    )
    .await?;
    save(store, sealer, record, document.acquired_at_ms).await?;
    let stored = StoredSourceDocument {
        raw_manifest: raw.to_string(),
        annotation_manifest: format!("{SEALED_TAG}{annotation_id}"),
    };
    verify(store, sealer, annotator, request, &stored).await?;
    put_receipt(
        store,
        sealer,
        &DepositReceipt {
            request: request.clone(),
            stored: Some(stored.clone()),
            saved,
        },
    )
    .await?;
    Ok(stored)
}

pub async fn verify<A: SourceAnnotator>(
    store: &mut dyn crate::Store,
    sealer: &dyn PayloadSealer,
    annotator: &A,
    request: &CaptureRequest,
    stored: &StoredSourceDocument,
) -> Result<(), CaptureError> {
    let source = request
        .source
        .as_ref()
        .ok_or("sealed capture source missing")?;
    if stored.raw_manifest != source.hash {
        return Err("sealed capture raw identity mismatch".into());
    }
    let id = parse_id(
        stored
            .annotation_manifest
            .strip_prefix(SEALED_TAG)
            .ok_or("sealed source marker missing")?,
    )?;
    let record: A::Record = load(store, sealer, id).await?;
    let raw_id = check_acquisition(annotator, &record, source)?;
    let _: OpaqueBlob = load(store, sealer, raw_id).await?;
    let _: OpaqueBlob = load(store, sealer, parse_id(&source.body_hash)?).await?;
    Ok(())
}

fn check_acquisition<A: SourceAnnotator>(
    annotator: &A,
    record: &A::Record,
    source: &SourceIdentity,
) -> Result<crate::ManifestId, CaptureError> {
    annotator
        .validate(record)
        .map_err(|_| "sealed source annotation invalid")?;
    let evidence = annotator
        .evidence(record)
        .ok_or("sealed source acquisition evidence missing")?;
    let raw_id = parse_id(&source.hash)?;
    if !evidence.authoritative
        || !evidence.source_dom
        || evidence.has_replay_manifest
        || !evidence.is_html()
        || evidence.raw_manifest != Some(raw_id)
        || evidence.capture_hash != raw_id.0
        || source.effective_url.as_deref() != Some(&evidence.final_source)
        || source.acquired_at_ms != evidence.captured_at.0
        || source.content_type != evidence.response_content_type
    {
        return Err("sealed capture acquisition mismatch".into());
    }
    Ok(raw_id)
}

pub async fn acknowledge<A: SourceAnnotator>(
    store: &mut dyn crate::Store,
    sealer: &dyn PayloadSealer,
    annotator: &A,
    request: &CaptureRequest,
) -> Result<(), CaptureError> {
    let mut receipt = read_receipt(store, sealer, &key(request.id))
        .await?
        .ok_or("sealed capture receipt missing")?;
    if receipt.request != *request {
        return Err("sealed capture acknowledgement conflict".into());
    }
    verify(
        store,
        sealer,
        annotator,
        request,
        receipt
            .stored
            .as_ref()
            .ok_or("sealed capture deposit incomplete")?,
    )
    .await?;
    if !receipt.saved {
        receipt.saved = true;
        put_receipt(store, sealer, &receipt).await?;
    }
    Ok(())
}
