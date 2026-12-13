// Copyright 2026 Mark Alan Boykin
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.
// SPDX-License-Identifier: MPL-2.0

//! # Eidetic
//!
//! Private local-memory lane for the [`mere`](https://crates.io/crates/mere)
//! browser. Eidetic owns portable intake, typed retained content, owner-scoped
//! local blobs, caches, and accumulated browsing memory — the lane that "keeps the impressions
//! over time" in Mere's printing-press metaphor (engines → inker → platen →
//! eidetic).
//!
//! Eidetic defines typed [`Request`] / [`Response`] enums, an async [`Store`]
//! trait that storage backends implement (fjall, redb, IndexedDB, …), and a
//! [`dispatch`] helper that routes requests to a store. Eidetic does not pick
//! a storage backend, mount filesystems, or know about graphs — it is the
//! portable intake and durable-content layer over caller-selected stores.
//!
//! ## Why async
//!
//! Browser-side stores (IndexedDB through promises, or other
//! wasm-bindgen-backed implementations) cannot expose a synchronous
//! I/O surface from Rust — there is no `block_on` in wasm32-unknown-unknown.
//! The trait is therefore async, with native fjall/redb implementations
//! returning ready futures (no actual async work) and browser implementations
//! actually awaiting JS Promises. The trait uses `?Send` so it works on both
//! single-threaded wasm and multi-threaded native; consumers `.await`
//! eidetic calls in their existing context rather than spawning them.
//!
//! Eidetic is distinct from:
//!
//! - [`transport`](https://crates.io/crates/transport) (peer
//!   transport state — networked, not local-private),
//! - [`gemot`](https://crates.io/crates/gemot) (community governance,
//!   shared records, Standing, Tulpa, and FLORA),
//! - host UI state (transient, not durable).
//!
//! ## Temporal-integrity contract (R0 invariant)
//!
//! Adopted from the donor `graphshell` history/memory subsystem (per the
//! [adoption roadmap](../../../../design_docs/mere_docs/implementation_strategy/2026-05-27_adoption_roadmap.md)
//! R0; the same contract binds the navigation side in
//! [`node-lineage`](https://docs.rs/node-lineage)). Three invariants, already
//! embodied by [`codicil::Codicil`] and the [`Store`] trait, named here so they
//! hold as backends and tiers are added:
//!
//! 1. **Temporal-integrity** — a [`codicil::Codicil`] is immutable and
//!    content-hashed; edits do not exist. A refresh produces a *new* codicil
//!    with a fresh hash; a stored blob is never mutated in place.
//! 2. **Replay-isolation** — reading or replaying stored memory does not mutate
//!    the store. A [`Store`] read leaves history untouched, so re-deriving a
//!    past state is side-effect-free.
//! 3. **Shared-projection** — derived views ("recent", caches, indices) are
//!    projections over the single codicil store, never a second authoritative
//!    store.

#![doc(html_root_url = "https://docs.rs/eidetic/0.0.1")]

use serde::{Deserialize, Serialize};

#[cfg(feature = "browsing")]
pub mod browsing;
pub mod bundle;
#[cfg(feature = "capture")]
pub mod capture;
#[cfg(feature = "clip_profile")]
pub mod clip_profile;
pub mod codicil;
#[cfg(feature = "content_store")]
pub mod content_store;
pub mod custody;
#[cfg(feature = "deleted")]
pub mod deleted;
#[cfg(feature = "image_content")]
pub mod image_content;
#[cfg(feature = "import")]
pub mod import;
#[cfg(feature = "kept_text")]
pub mod kept_text;
#[cfg(all(test, feature = "kept_text"))]
mod kept_text_tests;
pub mod schema_facets;
/// Compatibility surface for pre-rename readers. New code uses [`crate::codicil`].
#[deprecated(since = "0.0.3", note = "renamed to eidetic::codicil")]
pub mod engram {
    pub use crate::codicil::{Codicil as Engram, TimeBounds};
}
pub mod manifest;
#[cfg(feature = "memory")]
pub mod memory;
pub mod retention;
#[cfg(feature = "records")]
pub mod records;
#[cfg(feature = "models")]
pub mod models;
pub mod pack;
pub mod payload;
pub mod schema;
pub mod schema_def;
pub mod seal;
pub mod typed;

// `frecency::ranked` stays behind its module path: the bare name says nothing
// at the crate root.
#[cfg(feature = "browsing")]
pub use browsing::frecency::{FrecencyConfig, TransitionWeights, frecency, frecency_by};
// `page::simhash` and `normalize_text` stay behind the module path for the
// same reason `ranked` does.
#[cfg(feature = "browsing")]
pub use browsing::captures::{CaptureContent, ResourceCaptureRef, ResourceCaptureStore};
#[cfg(feature = "browsing")]
pub use browsing::page::{
    FingerprintSource, PageFingerprint, PageRecord, PageTable, PageTableConfig, canonical_url,
    frecency_by_page, page_table, page_table_with,
};
#[cfg(feature = "browsing")]
pub use browsing::text::{PageTextRef, PageTextStore, PageTexts};
#[cfg(feature = "browsing")]
pub use browsing::{
    BROWSING_TRACE_SCHEMA_REF, BrowsingMemory, BrowsingTrace, PageRef, TraceEvent, TraceTransition,
    bootstrap_browsing_schema, save_trace,
};
pub use bundle::{
    BUNDLE_SCHEMA_REF, Bundle, BundleMember, bundle_schema_ref, load_bundle, save_bundle,
    verify_required_members,
};
/// Stable resource identity from the shared canonical IRI.
pub use periplus::resource_id;
pub use codicil::{Codicil, TimeBounds};
#[cfg(feature = "deleted")]
pub use deleted::{DeletedNode, clear_deleted, list_deleted, purge_deleted, record_deleted};
/// Compatibility name for serialized and source consumers written before the
/// Engram-to-Codicil migration. The serialized representation is unchanged.
#[deprecated(since = "0.0.3", note = "use eidetic::Codicil")]
pub type Engram = Codicil;
pub use manifest::{BlobFetcher, BlobManifest, BlobSource, NoFetcher, delete_manifest};
#[cfg(feature = "models")]
pub use models::{
    AdapterRuntimeCompat, EVAL_REPORT_SCHEMA_REF, EvalMetric, EvalReport, EvalTally,
    LEGACY_TRAINING_CORPUS_SCHEMA_REF, MODEL_ADAPTER_MANIFEST_SCHEMA_REF, ModelAdapterManifest,
    ModelComponents, ModelLibrary, ModelManifest, TRAINING_CORPUS_SCHEMA_REF, TrainingCorpus,
    load_training_corpus,
};
pub use schema::{
    Hash, ManifestId, ModerationState, PrivacyClass, ProvenanceOrigin, ProvenanceRecord, SchemaRef,
    SignatureRef, Timestamp, TrustEnvelope, TrustLevel,
};
#[allow(deprecated)]
pub use schema_def::{
    JsonLdValidator, JsonSchemaValidator, META_SCHEMA_REF, MereNativeFieldSpec,
    MereNativeSchemaBody, MereNativeSchemaBuilder, MereNativeValidator, SchemaDefinition,
    SchemaFormat, SchemaValidator, bootstrap_meta_schema, find_schema_by_id, load_schema,
    meta_schema_codicil, meta_schema_engram, meta_schema_ref, save_schema, validate_against_schema,
    validate_payload,
};
pub use seal::{
    PayloadSealer, SealEpochId, SealedBlobRef, is_private_lane, resolve_sealed_blob, seal_marker,
    seal_payload_for_store,
};
pub use payload::{list_payloads, load_payload_sealed, save_payload_sealed};
pub use typed::{
    TypedPayload, list_typed, load_typed, load_typed_sealed, save_typed, save_typed_sealed,
};

/// Request emitted by reducers and routed to a [`Store`].
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Request {
    /// Load a blob by key. The store returns `None` if the key is unknown.
    LoadBlob { key: String },
    /// Save a blob under the given key. Overwrites any previous value.
    SaveBlob { key: String, value: Vec<u8> },
}

/// Response returned by [`dispatch`] after a [`Request`] resolves.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Response {
    BlobLoaded { key: String, value: Option<Vec<u8>> },
    BlobSaved { key: String },
}

/// Error type returned by [`Store`] implementations and [`dispatch`].
///
/// Eidetic uses a small, owned error vocabulary so downstream crates can
/// `From`-convert into their own error types without taking a dependency on
/// any particular error library.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Error {
    pub message: String,
    storage_error: Option<muniment::error::StoreError>,
}

impl Error {
    pub fn new(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
            storage_error: None,
        }
    }

    /// Return the original Muniment error when this error came from storage.
    /// Semantic errors created with [`Error::new`] have no storage cause.
    pub fn storage_error(&self) -> Option<&muniment::error::StoreError> {
        self.storage_error.as_ref()
    }
}

impl std::fmt::Display for Error {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(&self.message)
    }
}

impl std::error::Error for Error {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        self.storage_error
            .as_ref()
            .map(|cause| cause as &(dyn std::error::Error + 'static))
    }
}

/// Crate-level result alias.
pub type Result<T> = std::result::Result<T, Error>;

/// The storage seam, **muniment's** (2026-07-12).
///
/// Eidetic used to declare its own `Store` trait — get/put/delete/list over
/// `&str -> Vec<u8>`, async, one method per operation. That was
/// [`muniment::Backend`] written twice: eidetic poured its own floor before
/// muniment existed. It now consumes the real one, and `Store` remains as an
/// alias so every layer above (manifests, schemas, sealing, codicils) reads
/// unchanged.
///
/// What the swap buys beyond deleting a duplicate: backends take `&self`,
/// `delete`/`list` are required rather than `Err`-by-default, muniment's
/// `scan` (ordered range) and `apply` (atomic batch) come along, and every
/// muniment backend (memory, redb, Fjall) is now an eidetic store. Concrete
/// databases live in Muniment; network blob acquisition lives in Fetch.
pub use muniment::{Backend, Backend as Store, MemoryBackend, WriteOp};

/// muniment's store errors flow into eidetic's owned error vocabulary, so the
/// layers above keep returning [`Result`] and `?` still works at every call.
impl From<muniment::error::StoreError> for Error {
    fn from(err: muniment::error::StoreError) -> Self {
        Self {
            message: err.to_string(),
            storage_error: Some(err),
        }
    }
}

/// Idempotent first-init seeding for any [`Store`].
///
/// Currently equivalent to [`bootstrap_meta_schema`]; in the future will
/// also seed any other well-known schemas eidetic itself ships with
/// (e.g. the `OpaqueBlob` schema). Higher-layer consumers that ship their
/// own schemas (model storage, vector indices, browsing memory) should
/// follow this pattern with their own `bootstrap_*` helpers.
pub async fn bootstrap(store: &mut dyn Store) -> Result<()> {
    bootstrap_meta_schema(store).await
}

/// Route a [`Request`] to a [`Store`] and produce the matching [`Response`].
pub async fn dispatch(store: &mut dyn Store, request: &Request) -> Result<Response> {
    match request {
        Request::LoadBlob { key } => Ok(Response::BlobLoaded {
            key: key.clone(),
            value: store.get(key).await?,
        }),
        Request::SaveBlob { key, value } => {
            store.put(key, value).await?;
            Ok(Response::BlobSaved { key: key.clone() })
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use async_trait::async_trait;
    use muniment::error::{StoreError, StoreLimitKind};

    // The in-memory test store is muniment's (2026-07-12): eidetic's
    // hand-rolled one was the same map behind the same seam.
    use muniment::MemoryBackend as InMemoryStore;

    #[test]
    fn dispatch_round_trips_save_then_load() {
        pollster::block_on(async {
            let mut store = InMemoryStore::default();
            let saved = dispatch(
                &mut store,
                &Request::SaveBlob {
                    key: "k".into(),
                    value: b"hello".to_vec(),
                },
            )
            .await
            .unwrap();
            assert_eq!(
                saved,
                Response::BlobSaved {
                    key: "k".to_string()
                }
            );

            let loaded = dispatch(&mut store, &Request::LoadBlob { key: "k".into() })
                .await
                .unwrap();
            assert_eq!(
                loaded,
                Response::BlobLoaded {
                    key: "k".to_string(),
                    value: Some(b"hello".to_vec()),
                }
            );
        });
    }

    #[test]
    fn dispatch_load_returns_none_for_unknown_key() {
        pollster::block_on(async {
            let mut store = InMemoryStore::default();
            let loaded = dispatch(
                &mut store,
                &Request::LoadBlob {
                    key: "missing".into(),
                },
            )
            .await
            .unwrap();
            assert_eq!(
                loaded,
                Response::BlobLoaded {
                    key: "missing".to_string(),
                    value: None,
                }
            );
        });
    }

    #[test]
    fn dispatch_propagates_store_errors() {
        // A backend whose disk is on fire, in muniment's vocabulary.
        struct FailingStore;
        type R<T> = std::result::Result<T, StoreError>;
        #[cfg_attr(not(target_arch = "wasm32"), async_trait)]
        #[cfg_attr(target_arch = "wasm32", async_trait(?Send))]
        impl Backend for FailingStore {
            async fn get(&self, _key: &str) -> R<Option<Vec<u8>>> {
                Err(StoreError::Backend("disk on fire".into()))
            }
            async fn put(&self, _key: &str, _bytes: &[u8]) -> R<()> {
                Err(StoreError::Backend("disk on fire".into()))
            }
            async fn delete(&self, _key: &str) -> R<()> {
                Err(StoreError::Backend("disk on fire".into()))
            }
            async fn list(&self, _prefix: &str) -> R<Vec<String>> {
                Err(StoreError::Backend("disk on fire".into()))
            }
            async fn scan(&self, _start: &str, _end: &str) -> R<Vec<String>> {
                Err(StoreError::Backend("disk on fire".into()))
            }
            async fn apply(&self, _ops: &[WriteOp]) -> R<()> {
                Err(StoreError::Backend("disk on fire".into()))
            }
        }

        pollster::block_on(async {
            let err = dispatch(&mut FailingStore, &Request::LoadBlob { key: "k".into() })
                .await
                .unwrap_err();
            // muniment's StoreError Display prefixes its variant ("backend: …"),
            // and eidetic's From carries that through — the error vocabulary is
            // now the seam's, which is the point of the swap.
            assert_eq!(err.message, "backend: disk on fire");
            assert_eq!(
                err.storage_error(),
                Some(&StoreError::Backend("disk on fire".into()))
            );
        });
    }

    #[test]
    fn storage_error_conversion_preserves_the_exact_cause_without_changing_display() {
        let cause = StoreError::LimitExceeded {
            kind: StoreLimitKind::BlockDecodedBytes,
            limit: 4096,
        };
        let error = Error::from(cause.clone());

        assert_eq!(error.message, cause.to_string());
        assert_eq!(error.to_string(), cause.to_string());
        assert_eq!(error.storage_error(), Some(&cause));
        assert!(Error::new("missing material").storage_error().is_none());
    }

    #[test]
    fn typed_loads_preserve_a_storage_refusal_from_manifest_lookup() {
        #[derive(Debug, serde::Serialize, serde::Deserialize)]
        struct Payload;

        impl typed::TypedPayload for Payload {
            fn schema_ref() -> schema::SchemaRef {
                schema::SchemaRef::from_id(schema::ManifestId::of_blob(b"payload-schema"))
            }
        }

        struct LimitStore;
        type StoreResult<T> = std::result::Result<T, StoreError>;

        #[cfg_attr(not(target_arch = "wasm32"), async_trait)]
        #[cfg_attr(target_arch = "wasm32", async_trait(?Send))]
        impl Backend for LimitStore {
            async fn get(&self, _key: &str) -> StoreResult<Option<Vec<u8>>> {
                Err(StoreError::LimitExceeded {
                    kind: StoreLimitKind::MetadataBytes,
                    limit: 8192,
                })
            }
            async fn put(&self, _key: &str, _bytes: &[u8]) -> StoreResult<()> {
                unreachable!("load does not write")
            }
            async fn delete(&self, _key: &str) -> StoreResult<()> {
                unreachable!("load does not delete")
            }
            async fn list(&self, _prefix: &str) -> StoreResult<Vec<String>> {
                unreachable!("load does not list")
            }
            async fn scan(&self, _start: &str, _end: &str) -> StoreResult<Vec<String>> {
                unreachable!("load does not scan")
            }
            async fn apply(&self, _ops: &[WriteOp]) -> StoreResult<()> {
                unreachable!("load does not apply writes")
            }
        }

        pollster::block_on(async {
            let id = schema::ManifestId::of_blob(b"manifest-id");
            let mut fetcher = manifest::NoFetcher;
            let mut store = LimitStore;

            let err = typed::load_typed::<Payload>(&mut store, &mut fetcher, id)
                .await
                .unwrap_err();
            assert!(matches!(
                err.storage_error(),
                Some(StoreError::LimitExceeded {
                    kind: StoreLimitKind::MetadataBytes,
                    limit: 8192,
                })
            ));

            let err = typed::load_typed_sealed::<Payload>(
                &mut store,
                &mut fetcher,
                None,
                id,
            )
            .await
            .unwrap_err();
            assert!(matches!(
                err.storage_error(),
                Some(StoreError::LimitExceeded {
                    kind: StoreLimitKind::MetadataBytes,
                    limit: 8192,
                })
            ));
        });
    }
}
