pub mod atomic_file;
pub mod backend;
pub mod blob;
pub mod codec;
#[cfg(test)]
mod custody_transact_tests;
#[cfg(feature = "directory")]
pub mod directory_backend;
pub mod error;
#[cfg(all(feature = "fjall", not(target_arch = "wasm32")))]
pub mod fjall_backend;
#[cfg(all(feature = "fjall", not(target_arch = "wasm32")))]
pub mod fjall_limits;
#[cfg(all(feature = "fjall", not(target_arch = "wasm32")))]
pub use fjall_backend::FjallStore;
#[cfg(all(feature = "fjall", not(target_arch = "wasm32")))]
pub use fjall_limits::{
    FjallBoundError, FjallLimitKind, FjallOwnerLimits, FjallReadBudget, FjallReadLimits,
    FjallRecoveryLimits,
};
#[cfg(any(test, all(feature = "indexeddb", target_arch = "wasm32")))]
mod idb_lifecycle;
#[cfg(all(feature = "indexeddb", target_arch = "wasm32"))]
pub mod indexeddb_backend;
pub mod journal;
pub mod key_range;
#[cfg(feature = "redb")]
pub mod redb_backend;
pub mod slot;
#[cfg(feature = "zip")]
pub mod zip_backend;

pub use backend::{
    Backend, BackendThreads, MemoryBackend, Reads, TransactFn, TransactionReader, WriteOp,
};
pub use blob::{BlobStore, Hash};
pub use codec::Codec;
#[cfg(feature = "directory")]
pub use directory_backend::DirectoryBackend;
pub use error::{StoreError, StoreLimitKind};
pub use journal::{CausalError, Journal, LogId, Provenance, Seq};
pub use slot::SlotStore;

#[cfg(all(feature = "indexeddb", target_arch = "wasm32"))]
pub use indexeddb_backend::IndexedDbBackend;

#[cfg(feature = "redb")]
pub use redb_backend::RedbBackend;

#[cfg(feature = "zip")]
pub use zip_backend::ZipBackend;

#[cfg(feature = "json")]
pub use codec::JsonCodec;
#[cfg(feature = "postcard")]
pub use codec::PostcardCodec;

#[cfg(feature = "json")]
pub type JsonSlots<B> = slot::SlotStore<B, codec::JsonCodec>;

#[cfg(feature = "postcard")]
pub type PostcardSlots<B> = slot::SlotStore<B, codec::PostcardCodec>;
