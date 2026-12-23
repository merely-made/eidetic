use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex};

use async_trait::async_trait;

use crate::error::StoreError;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum WriteOp {
    Put { key: String, value: Vec<u8> },
    Delete { key: String },
}

pub trait TransactionReader {
    fn get(&self, key: &str) -> Result<Option<Vec<u8>>, StoreError>;

    fn list(&self, prefix: &str) -> Result<Vec<String>, StoreError>;

    fn count(&self, prefix: &str) -> Result<usize, StoreError> {
        Ok(self.list(prefix)?.len())
    }
}

#[cfg(not(target_arch = "wasm32"))]
pub type TransactFn = Box<dyn FnOnce(&dyn TransactionReader) -> Vec<WriteOp> + Send>;
#[cfg(target_arch = "wasm32")]
pub type TransactFn = Box<dyn FnOnce(&dyn TransactionReader) -> Vec<WriteOp>>;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Reads {
    pub keys: Vec<String>,
    pub prefixes: Vec<String>,
    pub counts: Vec<String>,
}

pub(crate) struct DeclaredReader<'a> {
    keys: HashSet<&'a str>,
    prefixes: &'a [String],
    counts: &'a [String],
    inner: &'a dyn TransactionReader,
}

impl<'a> DeclaredReader<'a> {
    pub(crate) fn new(reads: &'a Reads, inner: &'a dyn TransactionReader) -> Self {
        Self {
            keys: reads.keys.iter().map(String::as_str).collect(),
            prefixes: &reads.prefixes,
            counts: &reads.counts,
            inner,
        }
    }
}

impl TransactionReader for DeclaredReader<'_> {
    fn get(&self, key: &str) -> Result<Option<Vec<u8>>, StoreError> {
        if !self.keys.contains(key) {
            return Err(StoreError::Backend(format!(
                "undeclared transaction read: {key}"
            )));
        }
        self.inner.get(key)
    }

    fn list(&self, prefix: &str) -> Result<Vec<String>, StoreError> {
        if !self
            .prefixes
            .iter()
            .any(|declared| prefix.starts_with(declared.as_str()))
        {
            return Err(StoreError::Backend(format!(
                "undeclared transaction list: {prefix}"
            )));
        }
        self.inner.list(prefix)
    }

    fn count(&self, prefix: &str) -> Result<usize, StoreError> {
        if !self.counts.iter().any(|declared| declared == prefix) {
            return Err(StoreError::Backend(format!(
                "undeclared transaction count: {prefix}"
            )));
        }
        self.inner.count(prefix)
    }
}

#[cfg(not(target_arch = "wasm32"))]
pub trait BackendThreads: Sync {}
#[cfg(not(target_arch = "wasm32"))]
impl<T: Sync + ?Sized> BackendThreads for T {}
#[cfg(target_arch = "wasm32")]
pub trait BackendThreads {}
#[cfg(target_arch = "wasm32")]
impl<T: ?Sized> BackendThreads for T {}

#[cfg_attr(not(target_arch = "wasm32"), async_trait)]
#[cfg_attr(target_arch = "wasm32", async_trait(?Send))]
pub trait Backend: BackendThreads {
    async fn get(&self, key: &str) -> Result<Option<Vec<u8>>, StoreError>;

    async fn get_many(&self, keys: &[String]) -> Result<Vec<Option<Vec<u8>>>, StoreError> {
        let mut values = Vec::with_capacity(keys.len());
        for key in keys {
            values.push(self.get(key).await?);
        }
        Ok(values)
    }

    async fn put(&self, key: &str, bytes: &[u8]) -> Result<(), StoreError>;

    async fn delete(&self, key: &str) -> Result<(), StoreError>;

    async fn list(&self, prefix: &str) -> Result<Vec<String>, StoreError>;

    async fn scan(&self, start: &str, end: &str) -> Result<Vec<String>, StoreError>;

    async fn apply(&self, ops: &[WriteOp]) -> Result<(), StoreError>;

    async fn transact(&self, f: TransactFn) -> Result<(), StoreError> {
        let _ = f;
        Err(StoreError::NotTransactional)
    }

    async fn transact_reading(&self, reads: Reads, f: TransactFn) -> Result<(), StoreError> {
        self.transact(Box::new(move |reader| {
            f(&DeclaredReader::new(&reads, reader))
        }))
        .await
    }

    fn single_owner(&self) -> bool {
        false
    }

    fn accepts_key(&self, _key: &str) -> bool {
        true
    }
}

#[cfg_attr(not(target_arch = "wasm32"), async_trait)]
#[cfg_attr(target_arch = "wasm32", async_trait(?Send))]
impl<B: Backend + Sync + ?Sized> Backend for Box<B> {
    async fn get(&self, key: &str) -> Result<Option<Vec<u8>>, StoreError> {
        (**self).get(key).await
    }

    async fn put(&self, key: &str, bytes: &[u8]) -> Result<(), StoreError> {
        (**self).put(key, bytes).await
    }

    async fn delete(&self, key: &str) -> Result<(), StoreError> {
        (**self).delete(key).await
    }

    async fn list(&self, prefix: &str) -> Result<Vec<String>, StoreError> {
        (**self).list(prefix).await
    }

    async fn scan(&self, start: &str, end: &str) -> Result<Vec<String>, StoreError> {
        (**self).scan(start, end).await
    }

    async fn apply(&self, ops: &[WriteOp]) -> Result<(), StoreError> {
        (**self).apply(ops).await
    }

    async fn transact(&self, f: TransactFn) -> Result<(), StoreError> {
        (**self).transact(f).await
    }

    async fn get_many(&self, keys: &[String]) -> Result<Vec<Option<Vec<u8>>>, StoreError> {
        (**self).get_many(keys).await
    }

    async fn transact_reading(&self, reads: Reads, f: TransactFn) -> Result<(), StoreError> {
        (**self).transact_reading(reads, f).await
    }

    fn single_owner(&self) -> bool {
        (**self).single_owner()
    }

    fn accepts_key(&self, key: &str) -> bool {
        (**self).accepts_key(key)
    }
}

#[cfg_attr(not(target_arch = "wasm32"), async_trait)]
#[cfg_attr(target_arch = "wasm32", async_trait(?Send))]
impl<B: Backend + Send + Sync + ?Sized> Backend for std::sync::Arc<B> {
    async fn get(&self, key: &str) -> Result<Option<Vec<u8>>, StoreError> {
        (**self).get(key).await
    }

    async fn put(&self, key: &str, bytes: &[u8]) -> Result<(), StoreError> {
        (**self).put(key, bytes).await
    }

    async fn delete(&self, key: &str) -> Result<(), StoreError> {
        (**self).delete(key).await
    }

    async fn list(&self, prefix: &str) -> Result<Vec<String>, StoreError> {
        (**self).list(prefix).await
    }

    async fn scan(&self, start: &str, end: &str) -> Result<Vec<String>, StoreError> {
        (**self).scan(start, end).await
    }

    async fn apply(&self, ops: &[WriteOp]) -> Result<(), StoreError> {
        (**self).apply(ops).await
    }

    async fn transact(&self, f: TransactFn) -> Result<(), StoreError> {
        (**self).transact(f).await
    }

    async fn get_many(&self, keys: &[String]) -> Result<Vec<Option<Vec<u8>>>, StoreError> {
        (**self).get_many(keys).await
    }

    async fn transact_reading(&self, reads: Reads, f: TransactFn) -> Result<(), StoreError> {
        (**self).transact_reading(reads, f).await
    }

    fn single_owner(&self) -> bool {
        (**self).single_owner()
    }

    fn accepts_key(&self, key: &str) -> bool {
        (**self).accepts_key(key)
    }
}

#[cfg_attr(not(target_arch = "wasm32"), async_trait)]
#[cfg_attr(target_arch = "wasm32", async_trait(?Send))]
impl<B: Backend + Sync + ?Sized> Backend for &B {
    async fn get(&self, key: &str) -> Result<Option<Vec<u8>>, StoreError> {
        (**self).get(key).await
    }

    async fn put(&self, key: &str, bytes: &[u8]) -> Result<(), StoreError> {
        (**self).put(key, bytes).await
    }

    async fn delete(&self, key: &str) -> Result<(), StoreError> {
        (**self).delete(key).await
    }

    async fn list(&self, prefix: &str) -> Result<Vec<String>, StoreError> {
        (**self).list(prefix).await
    }

    async fn scan(&self, start: &str, end: &str) -> Result<Vec<String>, StoreError> {
        (**self).scan(start, end).await
    }

    async fn apply(&self, ops: &[WriteOp]) -> Result<(), StoreError> {
        (**self).apply(ops).await
    }

    async fn transact(&self, f: TransactFn) -> Result<(), StoreError> {
        (**self).transact(f).await
    }

    async fn get_many(&self, keys: &[String]) -> Result<Vec<Option<Vec<u8>>>, StoreError> {
        (**self).get_many(keys).await
    }

    async fn transact_reading(&self, reads: Reads, f: TransactFn) -> Result<(), StoreError> {
        (**self).transact_reading(reads, f).await
    }

    fn single_owner(&self) -> bool {
        (**self).single_owner()
    }

    fn accepts_key(&self, key: &str) -> bool {
        (**self).accepts_key(key)
    }
}

#[derive(Clone, Default)]
pub struct MemoryBackend {
    map: Arc<Mutex<HashMap<String, Vec<u8>>>>,
}

impl MemoryBackend {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn len(&self) -> usize {
        self.map.lock().unwrap().len()
    }

    pub fn is_empty(&self) -> bool {
        self.map.lock().unwrap().is_empty()
    }
}

#[cfg_attr(not(target_arch = "wasm32"), async_trait)]
#[cfg_attr(target_arch = "wasm32", async_trait(?Send))]
impl Backend for MemoryBackend {
    async fn get(&self, key: &str) -> Result<Option<Vec<u8>>, StoreError> {
        Ok(self.map.lock().unwrap().get(key).cloned())
    }

    async fn put(&self, key: &str, bytes: &[u8]) -> Result<(), StoreError> {
        self.map
            .lock()
            .unwrap()
            .insert(key.to_string(), bytes.to_vec());
        Ok(())
    }

    async fn delete(&self, key: &str) -> Result<(), StoreError> {
        self.map.lock().unwrap().remove(key);
        Ok(())
    }

    async fn list(&self, prefix: &str) -> Result<Vec<String>, StoreError> {
        Ok(self
            .map
            .lock()
            .unwrap()
            .keys()
            .filter(|k| k.starts_with(prefix))
            .cloned()
            .collect())
    }

    async fn scan(&self, start: &str, end: &str) -> Result<Vec<String>, StoreError> {
        let mut keys: Vec<String> = self
            .map
            .lock()
            .unwrap()
            .keys()
            .filter(|k| k.as_str() >= start && k.as_str() < end)
            .cloned()
            .collect();
        keys.sort();
        Ok(keys)
    }

    async fn apply(&self, ops: &[WriteOp]) -> Result<(), StoreError> {
        let mut map = self.map.lock().unwrap();
        for op in ops {
            match op {
                WriteOp::Put { key, value } => {
                    map.insert(key.clone(), value.clone());
                }
                WriteOp::Delete { key } => {
                    map.remove(key);
                }
            }
        }
        Ok(())
    }

    async fn transact(&self, f: TransactFn) -> Result<(), StoreError> {
        struct MapReader<'a>(&'a HashMap<String, Vec<u8>>);
        impl TransactionReader for MapReader<'_> {
            fn get(&self, key: &str) -> Result<Option<Vec<u8>>, StoreError> {
                Ok(self.0.get(key).cloned())
            }

            fn list(&self, prefix: &str) -> Result<Vec<String>, StoreError> {
                Ok(self
                    .0
                    .keys()
                    .filter(|k| k.starts_with(prefix))
                    .cloned()
                    .collect())
            }
        }

        let mut map = self.map.lock().unwrap();
        let ops = f(&MapReader(&map));
        for op in ops {
            match op {
                WriteOp::Put { key, value } => {
                    map.insert(key, value);
                }
                WriteOp::Delete { key } => {
                    map.remove(&key);
                }
            }
        }
        Ok(())
    }

    fn single_owner(&self) -> bool {
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Silent(MemoryBackend);
    #[cfg_attr(not(target_arch = "wasm32"), async_trait)]
    #[cfg_attr(target_arch = "wasm32", async_trait(?Send))]
    impl Backend for Silent {
        async fn get(&self, key: &str) -> Result<Option<Vec<u8>>, StoreError> {
            self.0.get(key).await
        }
        async fn put(&self, key: &str, bytes: &[u8]) -> Result<(), StoreError> {
            self.0.put(key, bytes).await
        }
        async fn delete(&self, key: &str) -> Result<(), StoreError> {
            self.0.delete(key).await
        }
        async fn list(&self, prefix: &str) -> Result<Vec<String>, StoreError> {
            self.0.list(prefix).await
        }
        async fn scan(&self, start: &str, end: &str) -> Result<Vec<String>, StoreError> {
            self.0.scan(start, end).await
        }
        async fn apply(&self, ops: &[WriteOp]) -> Result<(), StoreError> {
            self.0.apply(ops).await
        }
        async fn transact(&self, f: TransactFn) -> Result<(), StoreError> {
            self.0.transact(f).await
        }
    }

    #[test]
    fn a_declared_transaction_reads_only_what_it_named() {
        pollster::block_on(async {
            let store = MemoryBackend::new();
            for key in ["head", "log/0", "log/1", "other"] {
                store.put(key, key.as_bytes()).await.unwrap();
            }
            let reads = Reads {
                keys: vec!["head".into(), "absent".into()],
                prefixes: vec!["log/".into()],
                counts: vec!["o".into()],
            };
            store
                .transact_reading(
                    reads,
                    Box::new(|reader| {
                        assert_eq!(reader.get("head").unwrap(), Some(b"head".to_vec()));
                        assert_eq!(reader.get("absent").unwrap(), None);
                        assert_eq!(reader.list("log/").unwrap().len(), 2);
                        assert_eq!(reader.count("o").unwrap(), 1);
                        assert!(reader.count("log/").is_err());
                        assert!(reader.list("o").is_err());
                        assert!(reader.get("other").is_err());
                        assert!(reader.get("log/0").is_err());
                        assert!(reader.list("").is_err());
                        vec![WriteOp::Delete { key: "head".into() }]
                    }),
                )
                .await
                .unwrap();
            let keys = ["head".to_string(), "other".to_string()];
            assert_eq!(
                store.get_many(&keys).await.unwrap(),
                [None, Some(b"other".to_vec())]
            );
        });
    }

    #[test]
    fn single_owner_is_declared_and_forwarded() {
        fn owner(backend: impl Backend) -> bool {
            backend.single_owner()
        }
        let memory = MemoryBackend::new();
        assert!(owner(memory.clone()));
        assert!(owner(&memory));
        let boxed: Box<dyn Backend + Sync> = Box::new(memory.clone());
        assert!(owner(boxed));
        let silent = Silent(memory);
        assert!(!owner(&silent));
        assert!(!owner(Box::new(silent)));
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn backend_futures_are_send_on_native() {
        fn assert_send<T: Send>(_: T) {}
        let b = MemoryBackend::new();
        assert_send(b.get("k"));
        assert_send(b.put("k", b"v"));
        assert_send(b.apply(&[]));
    }

    #[test]
    fn a_borrowed_backend_shares_the_keyspace() {
        pollster::block_on(async {
            let owned = MemoryBackend::new();
            let borrowed: &MemoryBackend = &owned;
            borrowed.put("k", b"v").await.unwrap();
            assert_eq!(owned.get("k").await.unwrap(), Some(b"v".to_vec()));
            assert_eq!(borrowed.list("").await.unwrap(), vec!["k".to_string()]);
        });
    }

    fn seed() -> MemoryBackend {
        let b = MemoryBackend::new();
        pollster::block_on(async {
            for (k, v) in [
                ("log/a/0/0000000000000002", "two"),
                ("log/a/0/0000000000000000", "zero"),
                ("log/a/0/0000000000000001", "one"),
                ("log/b/0/0000000000000000", "other-log"),
            ] {
                b.put(k, v.as_bytes()).await.unwrap();
            }
        });
        b
    }

    #[test]
    fn scan_returns_the_range_in_ascending_order() {
        pollster::block_on(async {
            let b = seed();
            let keys = b
                .scan("log/a/0/0000000000000000", "log/a/0/0000000000000003")
                .await
                .unwrap();
            assert_eq!(
                keys,
                vec![
                    "log/a/0/0000000000000000".to_string(),
                    "log/a/0/0000000000000001".to_string(),
                    "log/a/0/0000000000000002".to_string(),
                ]
            );
            let one = b
                .scan("log/a/0/0000000000000001", "log/a/0/0000000000000002")
                .await
                .unwrap();
            assert_eq!(one, vec!["log/a/0/0000000000000001".to_string()]);
        });
    }

    #[test]
    fn apply_lands_the_whole_batch() {
        pollster::block_on(async {
            let b = MemoryBackend::new();
            b.put("keep", b"v").await.unwrap();
            b.put("drop", b"v").await.unwrap();
            b.apply(&[
                WriteOp::Put {
                    key: "op/h".into(),
                    value: b"header".to_vec(),
                },
                WriteOp::Put {
                    key: "op/h/payload".into(),
                    value: b"body".to_vec(),
                },
                WriteOp::Delete { key: "drop".into() },
            ])
            .await
            .unwrap();
            assert_eq!(b.get("op/h").await.unwrap(), Some(b"header".to_vec()));
            assert_eq!(b.get("op/h/payload").await.unwrap(), Some(b"body".to_vec()));
            assert_eq!(b.get("drop").await.unwrap(), None);
            assert_eq!(b.get("keep").await.unwrap(), Some(b"v".to_vec()));
        });
    }

    #[test]
    fn apply_takes_the_whole_batch_in_one_call() {
        pollster::block_on(async {
            let b = MemoryBackend::new();
            b.apply(&[]).await.unwrap();
            assert!(b.is_empty(), "empty batch writes nothing");
            b.apply(&[WriteOp::Put {
                key: "k".into(),
                value: b"v".to_vec(),
            }])
            .await
            .unwrap();
            assert_eq!(b.len(), 1);
        });
    }

    #[test]
    fn a_backend_chosen_at_runtime_is_still_a_backend() {
        pollster::block_on(async {
            fn store<B: Backend>(backend: B) -> B {
                backend
            }
            let chosen: Box<dyn Backend + Send + Sync> = Box::new(MemoryBackend::new());
            let backend = store(chosen);
            backend.put("k", b"v").await.unwrap();
            assert_eq!(backend.get("k").await.unwrap(), Some(b"v".to_vec()));
        });
    }
}
