use super::ResearchError;
use super::suggestions::{
    KeepingTier, PersonalTagAssertionDraftV1, SuggestionFilter, SuggestionView,
    TagSuggestionReviewV1, TagSuggestionV1, accept, reject, suggestions_for, validate_review,
    validate_suggestion,
};
use crate::Hash;
use crate::models::recall::RecallSourceId;
use muniment::{Backend, Journal, JsonSlots, Seq, StoreError};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

pub const LEDGER_PREFIX: &str = "eidetic/tag-suggestions";

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LedgerEntry {
    Suggestion(Box<TagSuggestionV1>),
    Review(TagSuggestionReviewV1),
}

#[derive(Debug)]
pub enum LedgerError {
    Store(StoreError),
    Invalid(ResearchError),
    UnknownSuggestion(Hash),
    Corrupt(String),
}
impl From<StoreError> for LedgerError {
    fn from(e: StoreError) -> Self {
        Self::Store(e)
    }
}
impl From<ResearchError> for LedgerError {
    fn from(e: ResearchError) -> Self {
        Self::Invalid(e)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Recorded {
    New,
    Existing,
}

pub struct SuggestionLedger<B: Backend> {
    slots: JsonSlots<B>,
    journal: Journal<LedgerEntry>,
    flushed: Seq,
    suggestions: Vec<TagSuggestionV1>,
    reviews: Vec<TagSuggestionReviewV1>,
    tiers: HashMap<Hash, KeepingTier>,
}

impl<B: Backend> SuggestionLedger<B> {
    pub async fn open(backend: B) -> Result<Self, LedgerError> {
        let slots = JsonSlots::new(backend);
        let journal =
            Journal::<LedgerEntry>::load_entries(&slots, LEDGER_PREFIX, None, None).await?;
        let mut ledger = Self {
            flushed: journal.next_seq(),
            slots,
            journal: Journal::new(),
            suggestions: Vec::new(),
            reviews: Vec::new(),
            tiers: HashMap::new(),
        };
        for entry in journal.entries() {
            match entry {
                LedgerEntry::Suggestion(s) => {
                    validate_suggestion(s).map_err(|e| LedgerError::Corrupt(format!("{e:?}")))?;
                    ledger.tiers.insert(s.id(), s.keeping);
                    ledger.suggestions.push((**s).clone());
                }
                LedgerEntry::Review(r) => {
                    if !ledger.tiers.contains_key(&r.suggestion) {
                        return Err(LedgerError::Corrupt(format!(
                            "review names unknown suggestion {}",
                            r.suggestion
                        )));
                    }
                    ledger.reviews.push(r.clone());
                }
            }
        }
        ledger.journal = journal;
        Ok(ledger)
    }

    pub async fn record_suggestion(
        &mut self,
        suggestion: TagSuggestionV1,
    ) -> Result<(Hash, Recorded), LedgerError> {
        validate_suggestion(&suggestion)?;
        let id = suggestion.id();
        if self.tiers.contains_key(&id) {
            self.flush().await?;
            return Ok((id, Recorded::Existing));
        }
        self.tiers.insert(id, suggestion.keeping);
        self.suggestions.push(suggestion.clone());
        if suggestion.keeping != KeepingTier::Runtime {
            self.journal
                .append(LedgerEntry::Suggestion(Box::new(suggestion)));
        }
        self.flush().await?;
        Ok((id, Recorded::New))
    }

    pub async fn record_review(
        &mut self,
        review: TagSuggestionReviewV1,
    ) -> Result<(), LedgerError> {
        validate_review(&review)?;
        let Some(tier) = self.tiers.get(&review.suggestion).copied() else {
            return Err(LedgerError::UnknownSuggestion(review.suggestion));
        };
        self.reviews.push(review.clone());
        if tier != KeepingTier::Runtime {
            self.journal.append(LedgerEntry::Review(review));
        }
        self.flush().await
    }

    pub async fn accept_suggestion(
        &mut self,
        id: &Hash,
        reviewer: &str,
        at_unix_micros: i64,
    ) -> Result<PersonalTagAssertionDraftV1, LedgerError> {
        let s = self.get(id).ok_or(LedgerError::UnknownSuggestion(*id))?;
        let (review, draft) = accept(s, reviewer, at_unix_micros);
        self.record_review(review).await?;
        Ok(draft)
    }

    pub async fn reject_suggestion(
        &mut self,
        id: &Hash,
        reviewer: &str,
        at_unix_micros: i64,
        reason: Option<String>,
    ) -> Result<(), LedgerError> {
        let s = self.get(id).ok_or(LedgerError::UnknownSuggestion(*id))?;
        let review = reject(s, reviewer, at_unix_micros, reason);
        self.record_review(review).await
    }

    pub async fn flush(&mut self) -> Result<(), LedgerError> {
        self.journal
            .append_entries(&self.slots, LEDGER_PREFIX, self.flushed)
            .await?;
        self.flushed = self.journal.next_seq();
        Ok(())
    }

    pub fn get(&self, id: &Hash) -> Option<&TagSuggestionV1> {
        self.tiers
            .contains_key(id)
            .then(|| self.suggestions.iter().find(|s| &s.id() == id))
            .flatten()
    }
    pub fn suggestions(&self) -> &[TagSuggestionV1] {
        &self.suggestions
    }
    pub fn reviews(&self) -> &[TagSuggestionReviewV1] {
        &self.reviews
    }
    pub fn suggestions_for<'a>(
        &'a self,
        subject: &RecallSourceId,
        filter: &SuggestionFilter,
    ) -> Vec<SuggestionView<'a>> {
        suggestions_for(subject, &self.suggestions, &self.reviews, filter)
    }
}

#[cfg(test)]
#[path = "suggestion_ledger_tests.rs"]
mod tests;
