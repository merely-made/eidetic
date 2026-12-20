mod annotator;
mod error;
mod records;
pub mod sealed;
mod seams;
pub mod source_document;
mod types;

pub use annotator::{AcquisitionEvidence, SourceAnnotator, is_html};
pub use error::CaptureError;
pub use records::{
    deposit_definition, deposit_record, load_bounded, load_definition, load_record,
    load_record_bounded, validate_schema,
};
#[cfg(not(target_arch = "wasm32"))]
pub use seams::SystemClock;
pub use seams::{BoundedRead, CaptureClock, FixedClock};
pub use source_document::{
    capture_source_document_in, preflight_source_artifact, verify_scoped_source_document,
    verify_source_document, verify_source_document_typed,
};
pub use types::{
    CaptureRequest, DepositReceipt, FetchedDocument, SourceIdentity, StoredSourceDocument,
};
