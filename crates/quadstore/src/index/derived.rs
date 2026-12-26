//! Quads that follow from the held ones. They are in the same orders, and only [`View::Combined`] shows them.

use super::builder::{Chunks, fill};
use super::{DERIVED, HELD, MANY, QuadIndex, STATE, WIDTH};
use crate::block::Row;
use crate::{Graphs, Quad, QuadMeta, TermId};

pub(super) fn row(quad: &Quad) -> Row<WIDTH> {
    let mut row = super::row(quad, &QuadMeta::HELD);
    row[STATE] = DERIVED;
    row
}

impl QuadIndex {
    /// Takes derived quads back, and then adds others.
    ///
    /// A quad that is held is not added. [`Self::apply`] takes a derived quad back when it asserts it, and does not
    /// know whether to add it again when it withdraws it.
    pub fn derive(
        &mut self,
        added: impl IntoIterator<Item = Quad>,
        removed: impl IntoIterator<Item = Quad>,
    ) {
        let removed = removed.into_iter().map(|quad| (row(&quad), false));
        let mut named: Vec<_> = removed.collect();
        let (mut default, mut others) = (Chunks::default(), Chunks::default());
        for quad in added {
            let [subject, predicate, object, graph, ..] = row(&quad);
            if quad.graph.is_default_graph() {
                default.push([subject, predicate, object]);
            } else {
                others.push([subject, predicate, object, graph]);
            }
        }
        let default_graph = TermId::DEFAULT_GRAPH.as_u32();
        let full = |[a, b, c, d]: [u32; 4]| [a, b, c, d, DERIVED, 0, 0];
        let in_default = |[a, b, c]: [u32; 3]| full([a, b, c, default_graph]);
        if default.len() + others.len() < MANY {
            let rows = default.take().map(in_default);
            let rows = rows.chain(others.take().map(full));
            named.extend(rows.filter(|row| !self.holds(row)).map(|row| (row, true)));
            self.set(named);
            return;
        }
        self.set(named);
        let default = fill(&mut self.default, default.sorting(), in_default, &|| false);
        let others = fill(&mut self.named, others.sorting(), full, &|| false);
        let (Some(default), Some(others)) = (default, others) else {
            unreachable!("nothing stops it")
        };
        self.derived += default.len() + others.len();
        // They are sorted by their graphs.
        let graphs = others.chunk_by(|a, b| a[3] == b[3]);
        self.count_graphs(graphs.map(|rows| (rows[0][3], DERIVED, rows.len() as i64)));
    }

    /// Whether somebody holds the quad of a row.
    fn holds(&self, row: &Row<WIDTH>) -> bool {
        let [subject, predicate, object, graph, ..] = *row;
        let sorted = if graph == TermId::DEFAULT_GRAPH.as_u32() {
            &self.default[0]
        } else {
            &self.named[0]
        };
        let held = [subject, predicate, object, graph, HELD];
        sorted.span(&held).rows != 0
    }

    #[must_use]
    pub fn is_derived(&self, quad: &Quad) -> bool {
        self.derived != 0 && self.part(Graphs::One(quad.graph))[0].contains(&row(quad))
    }

    /// Takes all derived quads back.
    pub fn clear_derived(&mut self) {
        if self.derived == 0 {
            return;
        }
        for sorted in self.default.iter_mut().chain(&mut self.named) {
            sorted.take_out(STATE, DERIVED);
        }
        self.derived = 0;
        self.list_graphs();
    }
}
