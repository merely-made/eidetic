use super::*;

pub(super) fn op_ptr(hash: &Hash) -> String {
    format!("op/{}", hash.to_hex())
}

pub(super) fn log_seg<L: LogId>(log_id: &L) -> Result<String, StoreError> {
    let bytes = encode_cbor(log_id).map_err(codec)?;
    Ok(hex::encode(bytes))
}

pub(super) fn log_prefix<L: LogId>(
    author: &VerifyingKey,
    log_id: &L,
) -> Result<String, StoreError> {
    Ok(format!("log/{}/{}/", author.to_hex(), log_seg(log_id)?))
}

pub(super) fn scan_end(prefix: &str) -> String {
    format!("{prefix}g")
}

pub(super) fn seq_from_key(key: &str, prefix: &str) -> Result<u32, StoreError> {
    let seq = key
        .strip_prefix(prefix)
        .ok_or_else(|| StoreError::Codec("log key missing its prefix".into()))?;
    u32::from_str_radix(seq, 16).map_err(codec)
}

pub(super) fn topic_key<L: LogId>(
    topic: &Topic,
    author: &VerifyingKey,
    log_id: &L,
) -> Result<String, StoreError> {
    Ok(format!(
        "topic/{}/{}/{}",
        topic.to_hex(),
        author.to_hex(),
        log_seg(log_id)?
    ))
}

pub(super) fn payload_ref_prefix(payload_hash: &Hash) -> String {
    format!("payload-ref/{}/", payload_hash.to_hex())
}

pub(super) fn payload_ref_key(payload_hash: &Hash, operation_hash: &Hash) -> String {
    format!(
        "{}{}",
        payload_ref_prefix(payload_hash),
        operation_hash.to_hex()
    )
}

pub(crate) fn pending_payload_key(payload_hash: &Hash) -> String {
    format!("pending-payload/{}", payload_hash.to_hex())
}

pub(super) fn in_range(seq: u32, after: Option<u32>, until: Option<u32>) -> bool {
    after.is_none_or(|a| seq > a) && until.is_none_or(|u| seq <= u)
}

pub(super) fn codec(err: impl std::fmt::Display) -> StoreError {
    StoreError::Codec(err.to_string())
}
