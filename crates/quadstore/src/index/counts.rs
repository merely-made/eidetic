use std::collections::VecDeque;
use std::ops::Range;

use super::found::Shown;
use super::{ORDERS, QuadIndex, STATE, WIDTH, span_in, term};
use crate::block::Block;
use crate::sorted::Runs;
use crate::{Graphs, Place, TermId, View};

impl QuadIndex {
    /// The different terms that the quads of a pattern have in a place, in the order of their ids, each with
    /// how many of the quads have it. A block with only one of the terms is counted without reading it.
    ///
    /// Nothing for `Graphs::All`, and if no order of the rows has equal terms together.
    pub fn counts(
        &self,
        subject: Option<TermId>,
        predicate: Option<TermId>,
        object: Option<TermId>,
        graphs: Graphs,
        place: Place,
        view: View,
    ) -> Option<impl Iterator<Item = (TermId, usize)> + '_> {
        if graphs == Graphs::All {
            return None;
        }
        let bound = [subject, predicate, object, graphs.one()];
        let column = bound.iter().flatten().count();
        let orders = self.part(graphs);
        let order = ORDERS.into_iter().take(orders.len()).find(|order| {
            let columns = order.columns();
            columns[..column].iter().all(|&at| bound[at].is_some())
                && columns.get(column) == Some(&(place as usize))
        })?;
        let (_, sorted, span) = span_in(orders, order, bound);
        Some(Counts {
            runs: sorted.runs(span),
            column,
            view,
            last: [0; 4],
            ready: VecDeque::new(),
        })
    }
}

struct Counts<'a> {
    runs: Runs<'a, WIDTH>,
    /// The column with the terms.
    column: usize,
    view: View,
    /// The ids of the last quad that was counted.
    last: [u32; 4],
    /// What the blocks so far have. The last term can go on in the next block.
    ready: VecDeque<(u32, usize)>,
}

impl Counts<'_> {
    fn read(&mut self, block: &Block<WIDTH>, rows: Range<usize>) {
        let shown = Shown::of(block, self.view);
        if shown == Shown::None {
            return;
        }
        if shown == Shown::ByState && self.view == View::Combined
            || matches!(shown, Shown::All { .. })
        {
            self.last = block.read(rows.end - 1, [0, 1, 2, 3]).next();
            if let Some(id) = block.only(self.column) {
                self.add(id, rows.len());
                return;
            }
            let mut ids = block.read(rows.start, [self.column]);
            for _ in rows {
                let [id] = ids.next();
                self.add(id, 1);
            }
            return;
        }
        let mut reader = block.read(rows.start, [0, 1, 2, 3, STATE]);
        for _ in rows {
            let [a, b, c, d, state] = reader.next();
            let ids = [a, b, c, d];
            if ids == self.last || !self.view.shows(state) {
                continue;
            }
            self.last = ids;
            self.add(ids[self.column], 1);
        }
    }

    fn add(&mut self, id: u32, quads: usize) {
        match self.ready.back_mut() {
            Some((last, count)) if *last == id => *count += quads,
            _ => self.ready.push_back((id, quads)),
        }
    }
}

impl Iterator for Counts<'_> {
    type Item = (TermId, usize);

    fn next(&mut self) -> Option<(TermId, usize)> {
        while self.ready.len() < 2 {
            let Some((block, rows)) = self.runs.next() else {
                break;
            };
            self.read(block, rows);
        }
        let (id, quads) = self.ready.pop_front()?;
        Some((term(id), quads))
    }
}
