use super::{RecordResult, RecordSettings, evaluate};
use eidetic::capture::{BoundedRead, CaptureError, load_bounded, sealed, validate_schema};
use eidetic::{ManifestId, PayloadSealer};

pub async fn deposit_result(
    store: &mut dyn BoundedRead,
    sealer: &dyn PayloadSealer,
    result: &RecordResult,
) -> Result<ManifestId, CaptureError> {
    eidetic::records::bootstrap_record_schemas(store).await?;
    validate_schema(store, result).await?;
    let replay = evaluate(&result.snapshot, &result.query, &result.settings)
        .map_err(|e| format!("Saved result input refused: {e:?}"))?;
    if replay != *result {
        return Err("Saved result does not match its frozen inputs".into());
    }
    let id = sealed::save(store, sealer, result, 0).await?;
    if load_result(store, sealer, id).await? != *result {
        return Err("Saved result readback mismatch".into());
    }
    Ok(id)
}

pub async fn load_result(
    store: &mut dyn BoundedRead,
    sealer: &dyn PayloadSealer,
    id: ManifestId,
) -> Result<RecordResult, CaptureError> {
    load_result_bounded(store, sealer, id, usize::MAX, None).await
}

pub async fn load_result_bounded(
    store: &mut dyn BoundedRead,
    sealer: &dyn PayloadSealer,
    id: ManifestId,
    max_bytes: usize,
    current: Option<&RecordSettings>,
) -> Result<RecordResult, CaptureError> {
    let (result, _): (RecordResult, _) = load_bounded(store, sealer, id, max_bytes).await?;
    validate_schema(store, &result).await?;
    let mut effective = result.settings.clone();
    if let Some(current) = current {
        effective.max_sources = effective.max_sources.min(current.max_sources);
        effective.max_records = effective.max_records.min(current.max_records);
        effective.max_work = effective.max_work.min(current.max_work);
        effective.max_validation_bytes = effective
            .max_validation_bytes
            .min(current.max_validation_bytes);
        effective.max_rows = effective.max_rows.min(current.max_rows);
        effective.max_input_bytes = effective.max_input_bytes.min(current.max_input_bytes);
        effective.max_output_bytes = effective.max_output_bytes.min(current.max_output_bytes);
    }
    let replay = evaluate(&result.snapshot, &result.query, &effective)
        .map_err(|e| format!("Saved result input refused: {e:?}"))?;
    if replay.operation_version != result.operation_version || replay.rows != result.rows {
        return Err("Saved result does not match its frozen inputs".into());
    }
    Ok(result)
}
