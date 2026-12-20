use p2panda_core::operation::validate_operation;
use p2panda_core::{Hash, Operation, Topic};

use super::{EditionBody, EditionError, EditionExt, EditionLimits};
use crate::processor::{Admission, OperationPolicy, Reject, StoreTarget};

pub fn edition_topic(log_key: &[u8; 32]) -> Topic {
    let mut input = b"stickleback/edition/v1".to_vec();
    input.extend_from_slice(log_key);
    Topic::from(Hash::digest(input))
}

pub fn check_edition_operation(
    operation: &Operation<EditionExt>,
    expected: Option<&[u8; 32]>,
    limits: EditionLimits,
) -> Result<EditionBody, EditionError> {
    validate_operation(operation).map_err(|e| EditionError::Invalid(e.to_string()))?;
    if operation.hash != operation.header.hash() {
        return Err(EditionError::Invalid(
            "operation id does not match its signed header".into(),
        ));
    }
    if operation.header.extensions.version != 1 {
        return Err(EditionError::Body("unsupported edition version".into()));
    }
    if expected.is_some_and(|key| key != operation.header.verifying_key.as_bytes()) {
        return Err(EditionError::WrongAuthor);
    }
    let bytes = operation
        .body
        .as_ref()
        .ok_or_else(|| EditionError::Body("edition has no body".into()))?
        .to_bytes();
    let body = EditionBody::decode(&bytes, limits)?;
    if operation.header.seq_num > 0 && body.fork_of.is_some() {
        return Err(EditionError::Body(
            "only the first edition of a log names a fork source".into(),
        ));
    }
    Ok(body)
}

#[derive(Clone, Copy, Debug, Default)]
pub struct EditionPolicy {
    pub only_key: Option<[u8; 32]>,
    pub limits: EditionLimits,
}

impl OperationPolicy<EditionExt> for EditionPolicy {
    type LogId = u64;

    fn admit(&self, operation: &Operation<EditionExt>) -> Result<Admission<u64>, Reject> {
        check_edition_operation(operation, self.only_key.as_ref(), self.limits).map_err(
            |error| {
                let code = match error {
                    EditionError::WrongAuthor => "edition-wrong-author",
                    _ => "edition-refused",
                };
                Reject::new(code, error.to_string())
            },
        )?;
        let key = *operation.header.verifying_key.as_bytes();
        Ok(Admission::keep(StoreTarget::new(edition_topic(&key), 0)))
    }
}
