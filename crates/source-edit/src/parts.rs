//! Owner-managed durable identities. A pin is a citation, not a live cursor.
use crate::CommittedEdit;
use serde::{Deserialize, Serialize};
use std::ops::Range;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Retention {
    Reference,
    Keep,
    Named(String),
}

/// Owners allocate IDs on retention and persist the result outside the source.
/// Edition includes owner, resource, revision and interpretation profile.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Part<Id, Edition, Selector> {
    pub id: Id,
    pub reason: Retention,
    pub original: Pin<Edition, Selector>,
    pub derived_from: Option<Id>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Pin<Edition, Selector> {
    pub edition: Edition,
    pub selector: Selector,
}

impl<I: Clone + Eq, E, S> Part<I, E, S> {
    /// A transfer between documents always derives, even if both owners
    /// happen to agree on the same byte offsets.
    pub fn derive(&self, id: I, original: Pin<E, S>, reason: Retention) -> Option<Self> {
        (id != self.id).then(|| Self {
            id,
            original,
            reason,
            derived_from: Some(self.id.clone()),
        })
    }
}

#[derive(Clone, Debug)]
pub(crate) struct Transfer {
    pub source: Range<usize>,
    pub destination: usize,
    pub moving: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Continuity {
    Untouched(Range<usize>),
    Moved(Range<usize>),
    Detached,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Tracking {
    pub original: Continuity,
    pub copies: Vec<Range<usize>>,
}

impl CommittedEdit {
    /// Map a retained, nonempty selector in the before edition. Copies
    /// are derivation evidence, never replacement candidates. A rewrite
    /// without a separate owner attestation remains detached.
    pub fn track(&self, selector: Range<usize>) -> Tracking {
        let mut result = Tracking {
            original: Continuity::Detached,
            copies: Vec::new(),
        };
        if selector.is_empty() || self.before().source().get(selector.clone()).is_none() {
            return result;
        }
        if let Ok(mapped) = self.map_untouched(selector.clone()) {
            result.original = Continuity::Untouched(mapped);
        }
        for transfer in &self.transfers {
            if transfer.source.start <= selector.start
                && selector.end <= transfer.source.end
                && let Some(offset) = self.inserted_at(transfer.destination)
            {
                let start = offset + (selector.start - transfer.source.start);
                let destination = start..start + selector.len();
                if transfer.moving {
                    result.original = Continuity::Moved(destination);
                } else {
                    result.copies.push(destination);
                }
            }
        }
        result
    }
}
