use serde::{Deserialize, Serialize};

use crate::commit::Author;
use crate::edit::EdgeId;

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct AssertionBasis {
    #[serde(default)]
    pub note: Option<String>,
    #[serde(default)]
    pub method: Option<AssertionMethod>,
    #[serde(default)]
    pub evidence: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AssertionMethod {
    pub iri: String,
    #[serde(default)]
    pub version: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AssertionWithdrawal {
    pub at_ms: Option<u64>,
    pub by: Author,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct AssertionSpan {
    #[serde(default)]
    pub first_asserted_ms: Option<u64>,
    #[serde(default)]
    pub last_asserted_ms: Option<u64>,
    #[serde(default)]
    pub withdrawn: Option<AssertionWithdrawal>,
}

impl AssertionSpan {
    pub fn new(at_ms: Option<u64>) -> Self {
        Self {
            first_asserted_ms: at_ms,
            last_asserted_ms: at_ms,
            withdrawn: None,
        }
    }

    pub fn is_held(&self) -> bool {
        self.withdrawn.is_none()
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(bound(
    serialize = "Id: Serialize, E: Serialize",
    deserialize = "Id: Deserialize<'de>, E: Deserialize<'de>"
))]
pub struct AssertionRecord<Id, E> {
    pub id: EdgeId,
    pub from: Id,
    pub to: Id,
    pub edge: E,
    pub asserter: Option<Author>,
    pub span: AssertionSpan,
    #[serde(default)]
    pub basis: AssertionBasis,
}

impl<Id, E> AssertionRecord<Id, E> {
    pub fn is_held(&self) -> bool {
        self.span.is_held()
    }
}
