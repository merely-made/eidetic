use serde::{Deserialize, Serialize};
use std::{fmt, sync::Arc};

pub mod authoring;
pub mod grant;
pub mod joint;
pub mod parts;
mod refresh;
pub use refresh::{CommittedEdit, RefreshError};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SourceStamp {
    pub document: String,
    pub instance: u64,
    pub revision: u64,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TextEdit {
    pub start: usize,
    pub end: usize,
    pub text: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct ChangedRange {
    pub base_start: usize,
    pub base_end: usize,
    pub result_start: usize,
    pub result_end: usize,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct EditReceipt {
    pub base: SourceStamp,
    pub result: SourceStamp,
    pub ranges: Vec<ChangedRange>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Application {
    pub text: String,
    pub receipt: EditReceipt,
}

#[derive(Clone, Debug)]
pub struct SourceSnapshot {
    stamp: SourceStamp,
    source: Arc<str>,
}

impl SourceSnapshot {
    pub fn capture(stamp: SourceStamp, source: &str) -> Self {
        Self {
            stamp,
            source: Arc::from(source),
        }
    }
    pub fn stamp(&self) -> &SourceStamp {
        &self.stamp
    }
    pub fn source(&self) -> &str {
        &self.source
    }
    /// # Errors
    /// Refuses a wrong document, stale revision or mismatched source.
    pub fn check(&self, current: &SourceStamp, source: &str) -> Result<(), EditError> {
        if current.document != self.stamp.document || current.instance != self.stamp.instance {
            return Err(EditError::WrongDocument);
        }
        if current.revision != self.stamp.revision {
            return Err(EditError::StaleRevision);
        }
        if source != self.source.as_ref() {
            return Err(EditError::SourceChanged);
        }
        Ok(())
    }
    /// # Errors
    /// Refuses invalid batches and exhausted revision counters.
    pub fn propose(&self, edits: Vec<TextEdit>) -> Result<Proposal, EditError> {
        Proposal::from_snapshot(self.clone(), edits)
    }
}

#[derive(Clone, Debug)]
pub struct Proposal {
    base: SourceSnapshot,
    edits: Vec<TextEdit>,
    preview: String,
    ranges: Vec<ChangedRange>,
    transfers: Vec<parts::Transfer>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EditError {
    EmptyBatch,
    InvalidBoundary,
    Overlap,
    WrongDocument,
    StaleRevision,
    SourceChanged,
    RevisionExhausted,
}

impl fmt::Display for EditError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::EmptyBatch => "empty edit batch",
            Self::InvalidBoundary => "edit range must use UTF-8 byte boundaries",
            Self::Overlap => "overlapping or same-start edits",
            Self::WrongDocument => "wrong document instance",
            Self::StaleRevision => "stale base revision",
            Self::SourceChanged => "source changed without a matching revision",
            Self::RevisionExhausted => "source revision exhausted",
        })
    }
}
impl std::error::Error for EditError {}

impl Proposal {
    /// # Errors
    /// Refuses invalid batches and exhausted revision counters.
    pub fn prepare(
        base: SourceStamp,
        source: &str,
        edits: Vec<TextEdit>,
    ) -> Result<Self, EditError> {
        SourceSnapshot::capture(base, source).propose(edits)
    }

    fn from_snapshot(base: SourceSnapshot, mut edits: Vec<TextEdit>) -> Result<Self, EditError> {
        let source = base.source();
        if edits.is_empty() {
            return Err(EditError::EmptyBatch);
        }
        base.stamp
            .revision
            .checked_add(1)
            .ok_or(EditError::RevisionExhausted)?;
        edits.sort_by_key(|e| (e.start, e.end));
        for (i, edit) in edits.iter().enumerate() {
            if edit.start > edit.end
                || edit.end > source.len()
                || !source.is_char_boundary(edit.start)
                || !source.is_char_boundary(edit.end)
            {
                return Err(EditError::InvalidBoundary);
            }
            if i > 0 && (edit.start < edits[i - 1].end || edit.start == edits[i - 1].start) {
                return Err(EditError::Overlap);
            }
        }
        let mut preview = String::new();
        let mut cursor = 0;
        let mut ranges = Vec::with_capacity(edits.len());
        for edit in &edits {
            preview.push_str(&source[cursor..edit.start]);
            let result_start = preview.len();
            preview.push_str(&edit.text);
            ranges.push(ChangedRange {
                base_start: edit.start,
                base_end: edit.end,
                result_start,
                result_end: preview.len(),
            });
            cursor = edit.end;
        }
        preview.push_str(&source[cursor..]);
        Ok(Self {
            base,
            edits,
            preview,
            ranges,
            transfers: vec![],
        })
    }

    pub fn base(&self) -> &SourceStamp {
        self.base.stamp()
    }
    pub fn edits(&self) -> &[TextEdit] {
        &self.edits
    }
    pub fn preview(&self) -> &str {
        &self.preview
    }

    /// # Errors
    /// Refuses a changed snapshot or exhausted revision counter.
    pub fn application(
        &self,
        current: &SourceStamp,
        source: &str,
    ) -> Result<Application, EditError> {
        self.base.check(current, source)?;
        let mut result = self.base.stamp().clone();
        result.revision = result
            .revision
            .checked_add(1)
            .ok_or(EditError::RevisionExhausted)?;
        Ok(Application {
            text: self.preview.clone(),
            receipt: EditReceipt {
                base: self.base.stamp().clone(),
                result,
                ranges: self.ranges.clone(),
            },
        })
    }
}

#[cfg(test)]
mod tests;
