mod body;
mod chain;
mod policy;
#[cfg(test)]
mod tests;
mod wire;

pub use body::{
    ContentRef, EditionBody, EditionId, EditionKind, EditionLimits, Provenance, SealedMarker,
};
pub use chain::{Edition, EditionChain, EditionWriter, verify_edition_chain};
pub use p2panda_core::{SigningKey, VerifyingKey};
pub use policy::{EditionPolicy, check_edition_operation, edition_topic};
pub use wire::{decode_evidence, encode_evidence, merge_evidence};

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct EditionExt {
    pub version: u8,
}

impl Default for EditionExt {
    fn default() -> Self {
        Self { version: 1 }
    }
}

pub type EditionOperation = p2panda_core::Operation<EditionExt>;

#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum EditionError {
    #[error("invalid edition operation: {0}")]
    Invalid(String),
    #[error("edition is signed by a key other than the log key")]
    WrongAuthor,
    #[error("edition body refused: {0}")]
    Body(String),
    #[error("log key equivocated at sequence {seq_num}")]
    Equivocation { seq_num: u32 },
    #[error("edition chain is not contiguous at sequence {seq_num}")]
    Discontinuous { seq_num: u32 },
    #[error("no editions supplied")]
    Empty,
    #[error("edition evidence refused: {0}")]
    Evidence(String),
    #[error("fork source edition is not in the supplied chain")]
    ForkSourceMissing,
    #[error("first edition names no fork source")]
    NotAFork,
    #[error("edition sequence is exhausted")]
    SequenceExhausted,
    #[error("the edition signer refused: {0}")]
    Refused(String),
}
