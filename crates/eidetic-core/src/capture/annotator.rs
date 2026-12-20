use super::{CaptureError, FetchedDocument};
use crate::{Hash, ManifestId, Store, Timestamp, TypedPayload};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AcquisitionEvidence {
    pub final_source: String,
    pub capture_hash: Hash,
    pub captured_at: Timestamp,
    pub response_content_type: Option<String>,
    pub raw_manifest: Option<ManifestId>,
    pub source_dom: bool,
    pub has_replay_manifest: bool,
    pub authoritative: bool,
}

impl AcquisitionEvidence {
    #[must_use]
    pub fn is_html(&self) -> bool {
        is_html(self.response_content_type.as_deref())
    }
}

#[must_use]
pub fn is_html(content_type: Option<&str>) -> bool {
    content_type.is_some_and(|value| {
        value
            .split(';')
            .next()
            .is_some_and(|media| media.trim().eq_ignore_ascii_case("text/html"))
    })
}

#[async_trait::async_trait(?Send)]
pub trait SourceAnnotator {
    type Record: TypedPayload + Send + Sync;

    fn schema_manifest(&self) -> ManifestId;

    fn annotate(&self, document: &FetchedDocument) -> Result<Self::Record, CaptureError>;

    fn validate(&self, record: &Self::Record) -> Result<(), CaptureError>;

    fn evidence(&self, record: &Self::Record) -> Option<AcquisitionEvidence>;

    fn association(&self, record: &Self::Record) -> (String, Hash);

    async fn bootstrap_schema(&self, store: &mut dyn Store) -> Result<(), CaptureError>;

    async fn save(
        &self,
        store: &mut dyn Store,
        record: &Self::Record,
        at_ms: u64,
    ) -> Result<(), CaptureError>;

    async fn load(
        &self,
        store: &mut dyn Store,
        id: ManifestId,
    ) -> Result<Option<Self::Record>, CaptureError>;
}
