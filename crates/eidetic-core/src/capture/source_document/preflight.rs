use crate::capture::CaptureError;

pub async fn preflight_source_artifact(
    store: &mut dyn crate::Store,
    id: crate::ManifestId,
    schema: crate::SchemaRef,
    privacy: crate::PrivacyClass,
    expected: Option<&[u8]>,
) -> Result<bool, CaptureError> {
    let manifest = crate::manifest::load_manifest(store, id)
        .await
        .map_err(|error| CaptureError::from(error).context("source artifact preflight manifest"))?;
    if let Some(manifest) = &manifest
        && (manifest.id != id
            || manifest.content_hash != id.0
            || manifest.schema != schema
            || manifest.privacy != privacy)
    {
        return Err(format!(
            "source artifact preflight: incompatible existing manifest role at {id}"
        )
        .into());
    }
    let key = format!("blob:{}", id.0.to_hex());
    let bytes = store
        .get(&key)
        .await
        .map_err(|error| CaptureError::from(error).context("source artifact preflight payload"))?;
    if let Some(bytes) = &bytes
        && (crate::Hash::of(bytes) != id.0 || expected.is_some_and(|expected| expected != bytes))
    {
        return Err(
            format!("source artifact preflight: payload integrity mismatch at {id}").into(),
        );
    }
    if let Some(manifest) = &manifest {
        let bytes = bytes
            .as_ref()
            .ok_or_else(|| format!("source artifact preflight: missing local payload at {id}"))?;
        if manifest.byte_size != bytes.len() as u64
            || !manifest.sources.iter().any(
                |source| matches!(source, crate::BlobSource::Local { key: local } if local == &key),
            )
        {
            return Err(
                format!("source artifact preflight: inconsistent local payload at {id}").into(),
            );
        }
    }
    Ok(manifest.is_some())
}
