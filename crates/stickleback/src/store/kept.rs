use super::*;
use p2panda_core::validate_operation;

const LOG: &str = "log/";
const POINTER: &str = "op/";

fn refused(reason: impl Into<String>) -> StoreError {
    StoreError::Backend(reason.into())
}

fn stored(key: &str, bytes: &[u8]) -> Result<AnyOperation, StoreError> {
    let operation = decode_any_op(bytes)?;
    validate_operation(&operation)
        .map_err(|error| refused(format!("{key} holds an invalid operation: {error}")))?;
    Ok(operation)
}

fn split(key: &str) -> Result<(&str, u32), StoreError> {
    let at = key
        .rfind('/')
        .ok_or_else(|| refused(format!("{key} is not a log key")))?;
    let prefix = &key[..=at];
    Ok((prefix, seq_from_key(key, prefix)?))
}

struct Kept<'a, B> {
    backend: &'a B,
    incoming: BTreeMap<&'a str, AnyOperation>,
}

impl<B: Backend> Kept<'_, B> {
    async fn hash_at(&self, key: &str) -> Result<Option<Hash>, StoreError> {
        if let Some(operation) = self.incoming.get(key) {
            return Ok(Some(operation.hash));
        }
        self.backend
            .get(key)
            .await?
            .map(|bytes| decode_any_op(&bytes).map(|operation| operation.hash))
            .transpose()
    }

    async fn entry(&self, key: &str, operation: &AnyOperation) -> Result<(), StoreError> {
        let (prefix, seq) = split(key)?;
        let author = format!("{LOG}{}/", operation.header.verifying_key.to_hex());
        if !prefix.starts_with(&author)
            || seq != operation.header.seq_num
            || key != format!("{prefix}{seq:016x}")
        {
            return Err(refused(format!("{key} names another author or position")));
        }
        if let Some(bytes) = self.backend.get(key).await? {
            let held = decode_any_op(&bytes)?;
            if held.hash != operation.hash {
                return Err(refused(format!(
                    "{key} already holds a different operation"
                )));
            }
            if held.body.is_some() && operation.body.is_none() {
                return Err(refused(format!("{key} would lose its body")));
            }
        }
        if seq == 0 {
            return Ok(());
        }
        let before = format!("{prefix}{:016x}", seq - 1);
        if self.hash_at(&before).await? != operation.header.backlink {
            return Err(refused(format!(
                "{key} does not follow the entry before it"
            )));
        }
        Ok(())
    }

    async fn pointer(&self, key: &str, value: &[u8]) -> Result<(), StoreError> {
        let target = std::str::from_utf8(value).map_err(codec)?;
        let held = match target.starts_with(LOG) {
            true => self.hash_at(target).await?,
            false => None,
        };
        if held.map(|hash| op_ptr(&hash)).as_deref() != Some(key) {
            return Err(refused(format!("{key} does not point at its operation")));
        }
        Ok(())
    }
}

pub async fn check_kept_writes<B: Backend>(
    backend: &B,
    writes: &[WriteOp],
) -> Result<(), StoreError> {
    let mut seen = BTreeSet::new();
    let mut incoming = BTreeMap::new();
    for write in writes {
        let key = match write {
            WriteOp::Put { key, .. } | WriteOp::Delete { key } => key.as_str(),
        };
        if !seen.insert(key) {
            return Err(refused(format!("{key} is written twice")));
        }
        match write {
            WriteOp::Delete { .. } if key.starts_with(LOG) || key.starts_with(POINTER) => {
                return Err(refused(format!("{key} is kept and cannot be removed")));
            }
            WriteOp::Put { value, .. } if key.starts_with(LOG) => {
                incoming.insert(key, stored(key, value)?);
            }
            _ => {}
        }
    }
    let kept = Kept { backend, incoming };
    for (key, operation) in &kept.incoming {
        kept.entry(key, operation).await?;
    }
    for write in writes {
        if let WriteOp::Put { key, value } = write
            && key.starts_with(POINTER)
        {
            kept.pointer(key, value).await?;
        }
    }
    Ok(())
}

#[cfg(test)]
#[path = "kept/tests.rs"]
mod tests;
