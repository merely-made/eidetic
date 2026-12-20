pub mod bm25;
pub mod candidates;
pub mod compare;
pub mod document;
pub mod fusion;
pub mod goal;
pub mod goal_model;
pub mod index;
pub mod query;
pub mod recall;
pub mod recall_mint;
pub mod records;
pub mod spec;
pub mod tag_suggest;
pub mod tokenize;

pub use bm25::{Bm25Config, Bm25Index};
pub use candidates::CandidateIndex;
pub use document::{DocumentHit, DocumentIndex, DocumentIndexConfig, SearchDocument};
pub use fusion::{FusedHit, Ranking, fuse, fuse_many};
pub use goal::{
    CandidateLabel, GoalAssessment, GoalAssessor, GoalRecord, GoalSettings, GoalVerdict,
    SelectionChoice, SelectionRule,
};
pub use goal_model::{
    EmbedRole, GoalEmbedder, ModelAssessRule, ModelAssessment, ModelGoalAssessor, ModelGoalRecord,
    ModelGoalSettings, ModelSelectMode, ModelSelection, ModelStatus, SelectionWinner, chunk_text,
};
pub use index::{FieldWeights, Hit, IndexConfig, TrailIndex};
pub use spec::{SEARCH_INDEX_SCHEMA_REF, SPEC_SIDECAR, SearchIndexSpec, bootstrap_search_schema};
pub use tag_suggest::{
    TAG_SUGGEST_OPERATION_VERSION, TAG_SUGGEST_RULE, TagConcept, TagSuggestSettings, settings_digest,
    suggest_tags,
};
pub use tokenize::{Stemmer, Tokenizer};

#[derive(Debug, thiserror::Error)]
pub enum SearchError {
    #[error("index format mismatch: on disk {found}, this build {current} — re-mint from traces")]
    FormatMismatch { found: String, current: String },
    #[error("no trail index at {0} — build one from traces first")]
    Missing(String),
    #[error("search engine: {0}")]
    Engine(String),
    #[error("search io: {0}")]
    Io(String),
}

impl From<std::io::Error> for SearchError {
    fn from(e: std::io::Error) -> Self {
        SearchError::Io(e.to_string())
    }
}

pub type Result<T> = std::result::Result<T, SearchError>;
