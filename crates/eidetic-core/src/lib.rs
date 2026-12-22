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

#[cfg(feature = "browsing")]
pub use browsing::frecency::{FrecencyConfig, TransitionWeights, frecency, frecency_by};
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
pub use periplus::resource_id;
pub use codicil::{Codicil, TimeBounds};
#[cfg(feature = "deleted")]
pub use deleted::{DeletedNode, clear_deleted, list_deleted, purge_deleted, record_deleted};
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
pub use payload::{list_payloads, load_payload_sealed, load_payloads_sealed, save_payload_sealed};
pub use typed::{
    TypedPayload, list_typed, load_all_typed_sealed, load_typed, load_typed_sealed, save_typed, save_typed_sealed,
};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Request {
    LoadBlob { key: String },
    SaveBlob { key: String, value: Vec<u8> },
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Response {
    BlobLoaded { key: String, value: Option<Vec<u8>> },
    BlobSaved { key: String },
}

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

pub type Result<T> = std::result::Result<T, Error>;

pub use muniment::{Backend, Backend as Store, MemoryBackend, WriteOp};

impl From<muniment::error::StoreError> for Error {
    fn from(err: muniment::error::StoreError) -> Self {
        Self {
            message: err.to_string(),
            storage_error: Some(err),
        }
    }
}

pub async fn bootstrap(store: &mut dyn Store) -> Result<()> {
    bootstrap_meta_schema(store).await
}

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
