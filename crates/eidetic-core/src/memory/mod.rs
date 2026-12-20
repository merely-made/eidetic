pub mod forgetting;
pub mod levels;
pub mod retirement;

pub use forgetting::{ForgetProposal, apply_forgetting};
pub use levels::{
    EvictionPolicy, MemoryCensus, MemoryLevel, MemoryRecord, census, evictable_short_term,
    level_of,
};
pub use retirement::{RetirementProposal, apply_retirement, propose_retirement};
