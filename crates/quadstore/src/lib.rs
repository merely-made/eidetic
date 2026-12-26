#[cfg(test)]
mod apply_tests;
mod block;
#[cfg(test)]
mod derived_tests;
mod dictionary;
mod hash_index;
mod index;
mod sorted;
#[cfg(test)]
mod sorted_tests;
mod sorting;
#[cfg(test)]
mod sorting_tests;
#[cfg(test)]
mod term_tests;
#[cfg(test)]
mod tests;

use std::num::NonZeroU32;

pub use dictionary::{Dictionary, next_id};
pub use hash_index::HashIndex;
pub use index::{Estimate, QuadIndex, QuadIndexBuilder, Terms};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct TermId(NonZeroU32);

impl TermId {
    pub const DEFAULT_GRAPH: TermId = TermId(NonZeroU32::MAX);

    #[must_use]
    pub const fn from_u32(raw: u32) -> Option<TermId> {
        match NonZeroU32::new(raw) {
            Some(raw) => Some(TermId(raw)),
            None => None,
        }
    }

    #[must_use]
    pub const fn as_u32(self) -> u32 {
        self.0.get()
    }

    #[must_use]
    pub const fn is_default_graph(self) -> bool {
        self.0.get() == u32::MAX
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Quad {
    pub subject: TermId,
    pub predicate: TermId,
    pub object: TermId,
    pub graph: TermId,
}

impl Quad {
    #[must_use]
    pub const fn in_default_graph(subject: TermId, predicate: TermId, object: TermId) -> Quad {
        Quad {
            subject,
            predicate,
            object,
            graph: TermId::DEFAULT_GRAPH,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct QuadMeta {
    pub held: bool,
    pub asserter: Option<TermId>,
    pub statement: Option<TermId>,
}

impl QuadMeta {
    pub const HELD: QuadMeta = QuadMeta {
        held: true,
        asserter: None,
        statement: None,
    };

    /// Of several rows of a quad, a reader gets the first in this order.
    #[cfg(test)]
    pub(crate) fn rank(&self) -> (bool, Option<TermId>, Option<TermId>) {
        (!self.held, self.asserter, self.statement)
    }
}

/// The graphs in which a pattern looks.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Graphs {
    /// The default graph and all named ones.
    #[default]
    All,
    /// All but the default graph.
    Named,
    One(TermId),
}

/// One of the four ids of a quad.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Place {
    Subject,
    Predicate,
    Object,
    Graph,
}

/// What a reader sees.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum View {
    /// What is held.
    Live,
    /// What is held, and what was withdrawn.
    History,
    /// What is held, and what [`QuadIndex::derive`] added. The latter is not `held`.
    Combined,
}

impl View {
    /// Whether it shows a quad that was asserted or withdrawn with this.
    #[must_use]
    pub const fn admits(self, meta: &QuadMeta) -> bool {
        match self {
            View::Live | View::Combined => meta.held,
            View::History => true,
        }
    }
}
