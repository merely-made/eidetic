use std::collections::BTreeMap;
use std::collections::BTreeSet;
use std::marker::PhantomData;
use std::sync::Arc;

use futures_util::{StreamExt, stream, stream::BoxStream};
use muniment::{Backend, StoreError, WriteOp};
use p2panda_core::cbor::{decode_cbor, encode_cbor};
use p2panda_core::{
    AnyOperation, Body, Extensions, Hash, Header, LogId, Operation, Topic, VerifyingKey,
};
use p2panda_store::Transaction;
use p2panda_store::logs::{LogEntry, LogStore};
use p2panda_store::operations::OperationStore;
use p2panda_store::topics::TopicStore;
use proofs::{BlobRef, DigestAlg};
use tokio::sync::Mutex;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct BlobGcReport {
    pub examined: u64,
    pub collected: u64,
}

pub(crate) struct IndexedOperation<'a, E, L> {
    pub topic: &'a Topic,
    pub operation: &'a Operation<E>,
    pub log_id: &'a L,
    pub prune_before_current: bool,
    pub erase_payloads: &'a [Hash],
}

pub(crate) struct VerifiedBytes(Vec<u8>);

impl VerifiedBytes {
    pub(crate) fn assume_verified(bytes: Vec<u8>) -> Self {
        Self(bytes)
    }

    pub(crate) fn as_slice(&self) -> &[u8] {
        &self.0
    }

    pub(crate) fn into_inner(self) -> Vec<u8> {
        self.0
    }
}

struct PlannedOperation<E> {
    pointer: String,
    log_key: String,
    payload_ref: Option<String>,
    header: Header<E>,
    has_body: bool,
}

struct BatchPlan<E> {
    writes: BTreeMap<String, Option<Vec<u8>>>,
    planned: BTreeMap<String, PlannedOperation<E>>,
    by_log: BTreeSet<(String, u32, String)>,
}

impl<E> Default for BatchPlan<E> {
    fn default() -> Self {
        Self {
            writes: BTreeMap::new(),
            planned: BTreeMap::new(),
            by_log: BTreeSet::new(),
        }
    }
}

impl<E: Extensions> BatchPlan<E> {
    fn into_writes(self) -> Vec<WriteOp> {
        self.writes
            .into_iter()
            .map(|(key, value)| match value {
                Some(value) => WriteOp::Put { key, value },
                None => WriteOp::Delete { key },
            })
            .collect()
    }

    fn record(&mut self, write: WriteOp) {
        match write {
            WriteOp::Put { key, value } => self.writes.insert(key, Some(value)),
            WriteOp::Delete { key } => self.writes.insert(key, None),
        };
    }

    fn prune_planned(&mut self, prefix: &str, until: u32) {
        let stale: Vec<_> = self
            .by_log
            .range((prefix.to_owned(), 0, String::new())..(prefix.to_owned(), until, String::new()))
            .cloned()
            .collect();
        for key in stale {
            self.by_log.remove(&key);
            let Some(operation) = self.planned.remove(&key.2) else {
                continue;
            };
            self.writes.insert(operation.pointer, None);
            self.writes.insert(operation.log_key, None);
            if let Some(payload_ref) = operation.payload_ref {
                self.writes.insert(payload_ref, None);
            }
        }
    }

    fn plan_operation<L: LogId>(
        &mut self,
        entry: &IndexedOperation<'_, E, L>,
        topic: String,
        log_prefix: String,
        log_key: String,
        pointer: String,
    ) -> Result<(), StoreError> {
        self.writes.insert(topic, Some(Vec::new()));
        self.writes
            .insert(log_key.clone(), Some(encode_op(entry.operation)?));
        self.writes
            .insert(pointer.clone(), Some(log_key.clone().into_bytes()));
        let payload_ref = entry.operation.header.payload_hash.as_ref().map(|hash| {
            (
                payload_ref_key(hash, &entry.operation.hash),
                log_key.clone().into_bytes(),
            )
        });
        if let Some((key, value)) = payload_ref.as_ref() {
            self.writes.insert(key.clone(), Some(value.clone()));
        }
        let id_hex = entry.operation.hash.to_hex();
        self.by_log
            .insert((log_prefix, entry.operation.header.seq_num, id_hex.clone()));
        self.planned.insert(
            id_hex,
            PlannedOperation {
                pointer,
                log_key,
                payload_ref: payload_ref.map(|(key, _)| key),
                header: entry.operation.header.clone(),
                has_body: entry.operation.body.is_some(),
            },
        );
        Ok(())
    }
}

pub struct MunimentStore<B, E> {
    backend: B,
    ingress: Arc<Mutex<BTreeMap<String, Arc<Mutex<()>>>>>,
    _ext: PhantomData<fn() -> E>,
}

impl<B: Clone, E> Clone for MunimentStore<B, E> {
    fn clone(&self) -> Self {
        Self {
            backend: self.backend.clone(),
            ingress: Arc::clone(&self.ingress),
            _ext: PhantomData,
        }
    }
}

impl<B, E> MunimentStore<B, E> {
    pub fn new(backend: B) -> Self {
        Self {
            backend,
            ingress: Arc::new(Mutex::new(BTreeMap::new())),
            _ext: PhantomData,
        }
    }

    pub fn backend(&self) -> &B {
        &self.backend
    }

    pub(crate) async fn ingress_lock<L: LogId>(
        &self,
        author: &VerifyingKey,
        log_id: &L,
    ) -> Result<Arc<Mutex<()>>, StoreError> {
        let key = format!("{}/{}", author.to_hex(), log_seg(log_id)?);
        let mut locks = self.ingress.lock().await;
        Ok(Arc::clone(
            locks.entry(key).or_insert_with(|| Arc::new(Mutex::new(()))),
        ))
    }
}

impl<B, E> MunimentStore<B, E>
where
    B: Backend,
    E: Extensions,
{
    pub async fn get_latest_entry<L: LogId>(
        &self,
        author: &VerifyingKey,
        log_id: &L,
    ) -> Result<Option<Operation<E>>, StoreError> {
        let prefix = log_prefix(author, log_id)?;
        let keys = self.backend.scan(&prefix, &scan_end(&prefix)).await?;
        match keys.last() {
            Some(key) => match self.backend.get(key).await? {
                Some(blob) => Ok(Some(decode_op(&blob)?)),
                None => Ok(None),
            },
            None => Ok(None),
        }
    }

    pub fn log_entries<L: LogId>(
        &self,
        author: &VerifyingKey,
        log_id: &L,
        after: Option<u32>,
        until: Option<u32>,
    ) -> Result<BoxStream<'static, Result<LogEntry<Operation<E>, L>, StoreError>>, StoreError>
    where
        B: Clone + Send + 'static,
        E: Send + 'static,
        L: Send + 'static,
    {
        <Self as LogStore<Operation<E>, VerifyingKey, L, u32, Hash>>::log_entries(
            self, author, log_id, after, until,
        )
    }

    pub async fn get_log_entries<L: LogId>(
        &self,
        author: &VerifyingKey,
        log_id: &L,
        after: Option<u32>,
        until: Option<u32>,
    ) -> Result<Option<Vec<(Operation<E>, Vec<u8>)>>, StoreError> {
        let prefix = log_prefix(author, log_id)?;
        let keys = self.backend.scan(&prefix, &scan_end(&prefix)).await?;
        let mut out = Vec::new();
        for key in &keys {
            if !in_range(seq_from_key(key, &prefix)?, after, until) {
                continue;
            }
            if let Some(blob) = self.backend.get(key).await? {
                let op = decode_op::<E>(&blob)?;
                let header = op.header.encode();
                out.push((op, header));
            }
        }
        Ok((!out.is_empty()).then_some(out))
    }
}

struct StoredBody(Vec<u8>);

impl<'de> serde::Deserialize<'de> for StoredBody {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct BytesOrArray;

        impl<'de> serde::de::Visitor<'de> for BytesOrArray {
            type Value = StoredBody;

            fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                f.write_str("bytes or an array of bytes")
            }

            fn visit_bytes<E>(self, bytes: &[u8]) -> Result<StoredBody, E> {
                Ok(StoredBody(bytes.to_vec()))
            }

            fn visit_seq<A: serde::de::SeqAccess<'de>>(
                self,
                mut array: A,
            ) -> Result<StoredBody, A::Error> {
                let mut bytes = Vec::with_capacity(array.size_hint().unwrap_or(0));
                while let Some(byte) = array.next_element()? {
                    bytes.push(byte);
                }
                Ok(StoredBody(bytes))
            }
        }

        deserializer.deserialize_any(BytesOrArray)
    }
}

fn encode_blob<E: Extensions>(
    header: &Header<E>,
    body: Option<&[u8]>,
) -> Result<Vec<u8>, StoreError> {
    let body = body.map(serde_bytes::Bytes::new);
    encode_cbor(&(serde_bytes::Bytes::new(&header.encode()), body)).map_err(codec)
}

fn decode_blob<E: Extensions>(bytes: &[u8]) -> Result<(Header<E>, Option<Vec<u8>>), StoreError> {
    let (header_bytes, body): (serde_bytes::ByteBuf, Option<StoredBody>) =
        decode_cbor(bytes).map_err(stale_blob)?;
    let header = Header::decode(&header_bytes).map_err(stale_blob)?;
    Ok((header, body.map(|body| body.0)))
}

fn stale_blob(error: impl std::fmt::Display) -> StoreError {
    StoreError::Codec(format!(
        "stored operation is not p2panda 0.7.1 format; export semantic events with the previous build and re-author them into a fresh store: {error}"
    ))
}

fn encode_op<E: Extensions>(op: &Operation<E>) -> Result<Vec<u8>, StoreError> {
    let body = op.body.as_ref().map(|b| b.to_bytes());
    encode_blob(&op.header, body.as_deref())
}

fn decode_op<E: Extensions>(bytes: &[u8]) -> Result<Operation<E>, StoreError> {
    let (header, body) = decode_blob(bytes)?;
    Ok(Operation {
        hash: header.hash(),
        header,
        body: body.map(Body::from),
    })
}

fn decode_any_op(bytes: &[u8]) -> Result<AnyOperation, StoreError> {
    let (header_bytes, body): (serde_bytes::ByteBuf, Option<StoredBody>) =
        decode_cbor(bytes).map_err(stale_blob)?;
    let header = p2panda_core::AnyHeader::decode(&header_bytes).map_err(stale_blob)?;
    let hash = header.hash();
    Ok(AnyOperation {
        hash,
        header,
        body: body.map(|body| Body::from(body.0)),
    })
}

impl<B, E> Transaction for MunimentStore<B, E>
where
    B: Backend,
{
    type Error = StoreError;
    type Permit = ();

    async fn begin(&self) -> Result<(), StoreError> {
        Ok(())
    }

    async fn rollback(&self, _permit: ()) -> Result<(), StoreError> {
        Ok(())
    }

    async fn commit(&self, _permit: ()) -> Result<(), StoreError> {
        Ok(())
    }
}

impl<B, E> OperationStore<Operation<E>, Hash> for MunimentStore<B, E>
where
    B: Backend,
    E: Extensions,
{
    type Error = StoreError;

    async fn insert_operation_tx<L: LogId>(
        &self,
        id: &Hash,
        operation: &Operation<E>,
        log_id: &L,
    ) -> Result<bool, StoreError> {
        let ptr = op_ptr(id);
        if self.backend.get(&ptr).await?.is_some() {
            return Ok(false);
        }
        let prefix = log_prefix(&operation.header.verifying_key, log_id)?;
        let log_key = format!("{prefix}{:016x}", operation.header.seq_num);
        let blob = encode_op(operation)?;
        self.backend
            .apply(&{
                let mut writes = vec![
                    WriteOp::Put {
                        key: log_key.clone(),
                        value: blob,
                    },
                    WriteOp::Put {
                        key: ptr,
                        value: log_key.clone().into_bytes(),
                    },
                ];
                if let Some(payload_hash) = operation.header.payload_hash.as_ref() {
                    writes.push(WriteOp::Put {
                        key: payload_ref_key(payload_hash, &operation.hash),
                        value: log_key.into_bytes(),
                    });
                }
                writes
            })
            .await?;
        Ok(true)
    }

    async fn get_operation(&self, id: &Hash) -> Result<Option<Operation<E>>, StoreError> {
        self.get_operation(id).await
    }

    async fn get_operation_tx(&self, id: &Hash) -> Result<Option<Operation<E>>, StoreError> {
        self.get_operation(id).await
    }

    async fn has_operation_tx(&self, id: &Hash) -> Result<bool, StoreError> {
        self.has_operation(id).await
    }

    async fn delete_operation_tx(&self, id: &Hash) -> Result<bool, StoreError> {
        self.delete_operation(id).await
    }

    async fn delete_operation_payload_tx(&self, id: &Hash) -> Result<bool, StoreError> {
        self.delete_operation_payload(id).await
    }
}


#[cfg(test)]
#[path = "store/tests.rs"]
mod tests;

#[path = "store/commit.rs"]
mod commit;

#[path = "store/logs.rs"]
mod logs;

#[path = "store/topics.rs"]
mod topics;

#[path = "store/keys.rs"]
mod keys;

#[path = "store/kept.rs"]
mod kept;

pub use kept::check_kept_writes;

use keys::{
    codec, in_range, log_prefix, log_seg, op_ptr, payload_ref_key, payload_ref_prefix, scan_end,
    seq_from_key, topic_key,
};

pub(crate) use keys::pending_payload_key;
