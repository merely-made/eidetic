use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FetchedDocument {
    pub bytes: Vec<u8>,
    pub body: String,
    pub effective_url: Option<String>,
    pub content_type: Option<String>,
    pub acquired_at_ms: u64,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SourceIdentity {
    pub hash: String,
    pub body_hash: String,
    pub effective_url: Option<String>,
    pub content_type: Option<String>,
    pub acquired_at_ms: u64,
}

impl SourceIdentity {
    #[must_use]
    pub fn of(document: &FetchedDocument) -> Self {
        Self {
            hash: crate::Hash::of(&document.bytes).to_string(),
            body_hash: crate::Hash::of(document.body.as_bytes()).to_string(),
            effective_url: document.effective_url.clone(),
            content_type: document.content_type.clone(),
            acquired_at_ms: document.acquired_at_ms,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CaptureRequest {
    pub id: uuid::Uuid,
    pub session: uuid::Uuid,
    pub graph: uuid::Uuid,
    pub node: uuid::Uuid,
    pub url: String,
    pub source: Option<SourceIdentity>,
    #[serde(default)]
    pub keep: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct StoredSourceDocument {
    pub raw_manifest: String,
    pub annotation_manifest: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DepositReceipt {
    #[serde(default)]
    pub saved: bool,
    pub request: CaptureRequest,
    pub stored: Option<StoredSourceDocument>,
}
