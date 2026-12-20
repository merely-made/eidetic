use std::collections::{BTreeMap, BTreeSet};

use muniment::{Backend, StoreError, WriteOp};
use p2panda_core::operation::validate_operation;
use p2panda_core::prune::validate_prunable_backlink;
use p2panda_core::{Extensions, Hash, LogId, Operation, Topic};

use crate::MunimentStore;
use crate::store::IndexedOperation;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StoreTarget<L> {
    pub topic: Topic,
    pub log_id: L,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum HistoryAction {
    #[default]
    Keep,
    PruneBeforeCurrent,
}

impl HistoryAction {
    fn prunes(self) -> bool {
        matches!(self, Self::PruneBeforeCurrent)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Admission<L> {
    pub target: StoreTarget<L>,
    pub history: HistoryAction,
    pub erase_payloads: Vec<Hash>,
}

impl<L> Admission<L> {
    pub fn keep(target: StoreTarget<L>) -> Self {
        Self {
            target,
            history: HistoryAction::Keep,
            erase_payloads: Vec::new(),
        }
    }

    pub fn prune_before_current(target: StoreTarget<L>) -> Self {
        Self {
            target,
            history: HistoryAction::PruneBeforeCurrent,
            erase_payloads: Vec::new(),
        }
    }

    pub fn erasing_payloads(mut self, payloads: impl IntoIterator<Item = Hash>) -> Self {
        self.erase_payloads.extend(payloads);
        self
    }
}

impl<L> StoreTarget<L> {
    pub fn new(topic: Topic, log_id: L) -> Self {
        Self { topic, log_id }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
#[error("{code}: {detail}")]
pub struct Reject {
    pub code: &'static str,
    pub detail: String,
}

impl Reject {
    pub fn new(code: &'static str, detail: impl Into<String>) -> Self {
        Self {
            code,
            detail: detail.into(),
        }
    }
}

pub trait OperationPolicy<E>: Send + Sync {
    type LogId: LogId;

    fn admit(&self, operation: &Operation<E>) -> Result<Admission<Self::LogId>, Reject>;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProcessOutcome {
    Inserted {
        pruned_entries: u64,
        erased_payloads: u64,
    },
    HydratedPayload,
    Duplicate,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct BatchProcessOutcome {
    pub inserted: u64,
    pub duplicate: u64,
    pub hydrated_payloads: u64,
}

impl ProcessOutcome {
    pub fn inserted(self) -> bool {
        matches!(self, Self::Inserted { .. })
    }

    pub fn hydrated_payload(self) -> bool {
        matches!(self, Self::HydratedPayload)
    }

    pub fn pruned_entries(self) -> u64 {
        match self {
            Self::Inserted { pruned_entries, .. } => pruned_entries,
            Self::HydratedPayload | Self::Duplicate => 0,
        }
    }

    pub fn erased_payloads(self) -> u64 {
        match self {
            Self::Inserted {
                erased_payloads, ..
            } => erased_payloads,
            Self::HydratedPayload | Self::Duplicate => 0,
        }
    }
}

#[derive(Debug, thiserror::Error)]
pub enum ProcessError {
    #[error("invalid operation: {0}")]
    InvalidOperation(String),
    #[error("operation rejected: {0}")]
    Rejected(#[from] Reject),
    #[error("operation at sequence {seq_num} is missing its predecessor")]
    MissingPredecessor { seq_num: u64 },
    #[error("operation at sequence {seq_num} does not advance retained frontier {frontier}")]
    StaleOperation { seq_num: u64, frontier: u64 },
    #[error("operation does not extend the current log: {0}")]
    Backlink(String),
    #[error("replication store: {0}")]
    Store(#[from] StoreError),
}

#[derive(Clone)]
pub struct OperationProcessor<B, E, P> {
    store: MunimentStore<B, E>,
    policy: P,
}

impl<B, E, P> OperationProcessor<B, E, P> {
    pub fn new(store: MunimentStore<B, E>, policy: P) -> Self {
        Self { store, policy }
    }

    pub fn store(&self) -> &MunimentStore<B, E> {
        &self.store
    }

    pub fn policy(&self) -> &P {
        &self.policy
    }
}

impl<B, E, P> OperationProcessor<B, E, P>
where
    B: Backend,
    E: Extensions,
    P: OperationPolicy<E>,
{
    pub fn preflight(&self, operation: &Operation<E>) -> Result<Admission<P::LogId>, ProcessError> {
        validate_operation(operation)
            .map_err(|err| ProcessError::InvalidOperation(err.to_string()))?;
        if operation.hash != operation.header.hash() {
            return Err(ProcessError::InvalidOperation(
                "operation id does not match its signed header".into(),
            ));
        }
        Ok(self.policy.admit(operation)?)
    }

    pub async fn process(&self, operation: &Operation<E>) -> Result<ProcessOutcome, ProcessError> {
        let admission = self.preflight(operation)?;
        let ingress = self
            .store
            .ingress_lock(&operation.header.verifying_key, &admission.target.log_id)
            .await?;
        let _guard = ingress.lock().await;

        if self.store.has_operation(&operation.hash).await? {
            if let (Some(payload_hash), Some(body)) = (
                operation.header.payload_hash.as_ref(),
                operation.body.as_ref(),
            ) && self
                .store
                .attach_payload(payload_hash, &body.to_bytes())
                .await?
                > 0
            {
                return Ok(ProcessOutcome::HydratedPayload);
            }
            return Ok(ProcessOutcome::Duplicate);
        }

        let latest = self
            .store
            .get_latest_entry(&operation.header.verifying_key, &admission.target.log_id)
            .await?;
        if let Some(previous) = latest.as_ref()
            && operation.header.seq_num <= previous.header.seq_num
        {
            return Err(ProcessError::StaleOperation {
                seq_num: u64::from(operation.header.seq_num),
                frontier: u64::from(previous.header.seq_num),
            });
        }
        match (operation.header.seq_num, latest.as_ref(), admission.history) {
            (0, None, _) => {}
            (seq_num, None, HistoryAction::Keep) => {
                return Err(ProcessError::MissingPredecessor {
                    seq_num: u64::from(seq_num),
                });
            }
            (_, previous, history) => validate_prunable_backlink(
                previous.map(|operation| &operation.header),
                &operation.header,
                history.prunes(),
            )
            .map_err(|err| ProcessError::Backlink(err.to_string()))?,
        }

        let (inserted, pruned_entries, erased_payloads) = self
            .store
            .insert_indexed_operation_with_effects(
                &admission.target.topic,
                operation,
                &admission.target.log_id,
                admission.history.prunes(),
                &admission.erase_payloads,
            )
            .await?;
        Ok(if inserted {
            ProcessOutcome::Inserted {
                pruned_entries,
                erased_payloads,
            }
        } else {
            ProcessOutcome::Duplicate
        })
    }

    pub async fn process_with_writes(
        &self,
        operation: &Operation<E>,
        writes: &[WriteOp],
    ) -> Result<bool, ProcessError> {
        let admission = self.preflight(operation)?;
        let ingress = self
            .store
            .ingress_lock(&operation.header.verifying_key, &admission.target.log_id)
            .await?;
        let _guard = ingress.lock().await;
        let outcome = self
            .process_batch_atomic(std::slice::from_ref(operation), &[], writes)
            .await?;
        Ok(outcome.inserted == 1)
    }

    pub(crate) async fn process_batch_atomic(
        &self,
        operations: &[Operation<E>],
        leading_writes: &[WriteOp],
        trailing_writes: &[WriteOp],
    ) -> Result<BatchProcessOutcome, ProcessError> {
        let mut prepared = Vec::with_capacity(operations.len());
        for operation in operations {
            let admission = self.preflight(operation)?;
            prepared.push((operation, admission));
        }
        prepared.sort_by(|(left, left_admission), (right, right_admission)| {
            left.header
                .verifying_key
                .cmp(&right.header.verifying_key)
                .then_with(|| {
                    left_admission
                        .target
                        .log_id
                        .cmp(&right_admission.target.log_id)
                })
                .then_with(|| left.header.seq_num.cmp(&right.header.seq_num))
        });

        let mut frontiers: BTreeMap<_, Option<Operation<E>>> = BTreeMap::new();
        let mut seen = BTreeSet::new();
        let mut accepted = Vec::new();
        let mut hydration_writes = leading_writes.to_vec();
        let mut outcome = BatchProcessOutcome::default();
        for (operation, admission) in prepared {
            let id = operation.hash.to_hex();
            if !seen.insert(id) {
                outcome.duplicate += 1;
                continue;
            }
            if self.store.has_operation(&operation.hash).await? {
                if let (Some(payload_hash), Some(body)) = (
                    operation.header.payload_hash.as_ref(),
                    operation.body.as_ref(),
                ) {
                    let (writes, attached) = self
                        .store
                        .payload_attachment_writes(payload_hash, &body.to_bytes())
                        .await?;
                    hydration_writes.extend(writes);
                    outcome.hydrated_payloads += attached;
                }
                outcome.duplicate += 1;
                continue;
            }
            let key = (
                operation.header.verifying_key,
                admission.target.log_id.clone(),
            );
            if !frontiers.contains_key(&key) {
                let latest = self.store.get_latest_entry(&key.0, &key.1).await?;
                frontiers.insert(key.clone(), latest);
            }
            let latest = frontiers.get(&key).and_then(Option::as_ref);
            if let Some(previous) = latest
                && operation.header.seq_num <= previous.header.seq_num
            {
                return Err(ProcessError::StaleOperation {
                    seq_num: u64::from(operation.header.seq_num),
                    frontier: u64::from(previous.header.seq_num),
                });
            }
            match (operation.header.seq_num, latest, admission.history) {
                (0, None, _) => {}
                (seq_num, None, HistoryAction::Keep) => {
                    return Err(ProcessError::MissingPredecessor {
                        seq_num: u64::from(seq_num),
                    });
                }
                (_, previous, history) => validate_prunable_backlink(
                    previous.map(|operation| &operation.header),
                    &operation.header,
                    history.prunes(),
                )
                .map_err(|err| ProcessError::Backlink(err.to_string()))?,
            }
            frontiers.insert(key, Some(operation.clone()));
            accepted.push((operation, admission));
            outcome.inserted += 1;
        }

        let indexed: Vec<_> = accepted
            .iter()
            .map(|(operation, admission)| IndexedOperation {
                topic: &admission.target.topic,
                operation,
                log_id: &admission.target.log_id,
                prune_before_current: admission.history.prunes(),
                erase_payloads: &admission.erase_payloads,
            })
            .collect();
        self.store
            .apply_indexed_operation_batch(&indexed, &hydration_writes, trailing_writes)
            .await?;
        Ok(outcome)
    }
}

#[cfg(test)]
#[path = "processor/tests.rs"]
mod tests;
