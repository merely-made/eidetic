//! Directory lookup is supplied by the host of the place. Never cache an
//! admission across operations: an intervening signed list can remove a key.
use super::*;
use std::time::{SystemTime, UNIX_EPOCH};

pub(super) const WAIT: &str = "group-key-awaiting-documents";
type Id = [u8; 32];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PlaceWriterStatus {
    Accepted,
    AwaitingDocuments,
    Refused,
}

type Check = dyn Fn(Id, Id, Id, Id) -> PlaceWriterStatus + Send + Sync;

/// (group, persona, author, signed operation hash). The last argument
/// distinguishes a specific accepted historical edit from a fresh append.
#[derive(Clone)]
pub struct PlaceWriterCheck(Arc<Check>);

impl PlaceWriterCheck {
    pub fn new(
        check: impl Fn(Id, Id, Id, Id) -> PlaceWriterStatus + Send + Sync + 'static,
    ) -> Self {
        Self(Arc::new(check))
    }

    pub fn verify(&self, group: Id, persona: Id, author: Id, operation: Id) -> Result<(), Reject> {
        match (self.0)(group, persona, author, operation) {
            PlaceWriterStatus::Accepted => Ok(()),
            PlaceWriterStatus::AwaitingDocuments => {
                Err(Reject::new(WAIT, "waiting for a place writer"))
            }
            PlaceWriterStatus::Refused => {
                Err(Reject::new("group-key-unlisted", "unlisted place writer"))
            }
        }
    }
}

impl<B: Backend + Clone> GroupKeyLane<B> {
    pub fn for_listed(
        backend: B,
        group: GroupSessionId,
        writer: Writer,
        check: PlaceWriterCheck,
    ) -> Result<Self, GroupKeyLaneError> {
        let stable_author = writer.persona().ok_or(GroupKeyLaneError::RootMismatch)?;
        Ok(Self {
            store: MunimentStore::new(backend),
            group,
            writer,
            stable_author,
            attestation: None,
            check: Some(check),
            limits: GroupKeyLimits::default(),
        })
    }
}

fn clock() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

fn prefix(group: GroupSessionId) -> String {
    format!("group-key/{group}/awaiting-documents/")
}

type Processor<B> = OperationProcessor<B, GroupKeyExt, GroupKeyPolicy>;

pub(super) async fn hold<B: Backend>(
    processor: &Processor<B>,
    op: &Operation<GroupKeyExt>,
) -> Result<(), GroupKeyLaneError> {
    let backend = processor.store().backend();
    let prefix = prefix(processor.policy().group);
    let key = format!("{prefix}{:010}/{}", op.header.seq_num, op.hash);
    if backend.get(&key).await?.is_some() {
        return Ok(());
    }
    let count = backend.list(&prefix).await?.len();
    if count >= processor.policy().limits.max_parked {
        return Err(GroupKeyLaneError::ParkedLimit(count));
    }
    let bytes = encode_cbor(&(clock(), operation_record(op, true))).map_err(wire)?;
    backend.put(&key, &bytes).await?;
    Ok(())
}

pub(super) async fn reconsider<B: Backend>(
    processor: &Processor<B>,
) -> Result<Vec<Id>, GroupKeyLaneError> {
    let mut pending = Vec::new();
    if processor.policy().check.is_none() {
        return Ok(pending);
    }
    let backend = processor.store().backend();
    let mut keys = backend.list(&prefix(processor.policy().group)).await?;
    keys.sort();
    for key in keys {
        let Some(bytes) = backend.get(&key).await? else {
            continue;
        };
        let (since, record): (u64, DropRecord) =
            decode_cbor_strict(bytes.as_slice()).map_err(wire)?;
        if clock().saturating_sub(since) < 30 * 24 * 60 * 60 {
            let op = decode_operation_record(&record)
                .map_err(wire)?
                .ok_or_else(|| wire("missing held group operation"))?;
            match accept_operation(processor, &op).await {
                Err(GroupKeyLaneError::Process(ProcessError::Rejected(reason)))
                    if reason.code == WAIT =>
                {
                    pending.push(*op.hash.as_bytes());
                    continue;
                }
                Ok(_)
                | Err(GroupKeyLaneError::Process(
                    ProcessError::Rejected(_)
                    | ProcessError::StaleOperation { .. }
                    | ProcessError::Backlink(_),
                )) => {}
                Err(error) => return Err(error),
            }
        }
        backend.delete(&key).await?;
    }
    Ok(pending)
}
