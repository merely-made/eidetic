use super::{Order, QuadIndex, STATE, WIDTH, WITHDRAWN, row};
use crate::block::Row;
use crate::sorted::Sorted;
use crate::sorting::{Sorting, Stop, each};
use crate::{Quad, QuadMeta, TermId};

/// How many rows a builder keeps in one piece.
const CHUNK: usize = 1 << 16;

/// Collects rows for a new index.
#[derive(Debug, Default)]
pub struct QuadIndexBuilder {
    /// The held rows that have neither asserter nor statement: in the default graph, and in the others.
    default: Chunks<3>,
    named: Chunks<4>,
    /// All others.
    more: Chunks<WIDTH>,
}

/// Grows without a copy of everything.
#[derive(Debug, Default)]
pub(super) struct Chunks<const N: usize>(Vec<Vec<[u32; N]>>);

impl<const N: usize> Chunks<N> {
    pub(super) fn push(&mut self, row: [u32; N]) {
        match self.0.last_mut() {
            Some(last) if last.len() < CHUNK => last.push(row),
            _ => self.0.push(vec![row]),
        }
    }

    pub(super) fn len(&self) -> usize {
        self.0.iter().map(Vec::len).sum()
    }

    pub(super) fn take(self) -> impl Iterator<Item = [u32; N]> {
        self.0.into_iter().flatten()
    }

    pub(super) fn sorting(self) -> Sorting<N> {
        let mut rows = Vec::with_capacity(self.len());
        self.0.into_iter().for_each(|chunk| rows.extend(chunk));
        Sorting::new(rows)
    }
}

impl QuadIndexBuilder {
    pub fn push(&mut self, quad: &Quad, meta: &QuadMeta) {
        let row = row(quad, meta);
        let [subject, predicate, object, graph, more @ ..] = row;
        if more != [0; 3] {
            self.more.push(row);
        } else if quad.graph.is_default_graph() {
            self.default.push([subject, predicate, object]);
        } else {
            self.named.push([subject, predicate, object, graph]);
        }
    }

    /// How many rows there are, counting a repeated one each time.
    #[must_use]
    pub fn len(&self) -> usize {
        self.default.len() + self.named.len() + self.more.len()
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    #[must_use]
    #[expect(clippy::missing_panics_doc, reason = "nothing stops it")]
    pub fn finish(self) -> QuadIndex {
        self.finish_unless(&|| false).expect("nothing stops it")
    }

    /// Gives up soon after `stop` says so. It is asked every few milliseconds, with the feature `parallel` by
    /// several threads.
    pub fn finish_unless(self, stop: &(dyn Fn() -> bool + Sync)) -> Option<QuadIndex> {
        let mut index = QuadIndex::default();
        let default_graph = TermId::DEFAULT_GRAPH.as_u32();
        let (mut more, mut more_named): (Vec<_>, Vec<_>) =
            self.more.take().partition(|row| row[3] == default_graph);
        let full = |[a, b, c, d]: [u32; 4]| [a, b, c, d, 0, 0, 0];
        if more.is_empty() {
            let full = |[a, b, c]: [u32; 3]| full([a, b, c, default_graph]);
            fill(&mut index.default, self.default.sorting(), full, stop)?;
        } else {
            more.extend(
                self.default
                    .take()
                    .map(|[a, b, c]| full([a, b, c, default_graph])),
            );
            fill(&mut index.default, Sorting::new(more), |row| row, stop)?;
        }
        if more_named.is_empty() {
            fill(&mut index.named, self.named.sorting(), full, stop)?;
        } else {
            more_named.extend(self.named.take().map(full));
            fill(&mut index.named, Sorting::new(more_named), |row| row, stop)?;
        }
        index.list_graphs();
        Some(index)
    }
}

/// Sorts rows into each order. `full` adds the columns that they leave out because all have the same there.
///
/// If there are rows already, those to add are derived ones. The result has the ones that were new, in the last
/// of the orders.
pub(super) fn fill<const N: usize>(
    orders: &mut [Sorted<WIDTH>],
    mut rows: Sorting<N>,
    full: impl Fn([u32; N]) -> Row<WIDTH> + Sync,
    stop: Stop<'_>,
) -> Option<Vec<[u32; N]>> {
    // Each order comes from the one before it, sorted by one or two columns more.
    let steps = [
        (Order::Spog, N),
        (Order::Ospg, 1),
        (Order::Posg, 1),
        (Order::Gpos, 1),
        (Order::Gspo, 2),
        (Order::Gosp, 2),
    ];
    for (order, new) in steps.into_iter().take(orders.len()) {
        let columns = order.columns().into_iter().chain(4..WIDTH);
        let columns: Vec<_> = columns.filter(|&column| column < N).collect();
        rows.by(&columns, N - new, stop)?;
        if new == N {
            rows.rows.dedup();
            if orders[0].len() != 0 {
                rows.rows = missing(&orders[0], &rows.rows, &full);
            }
        }
        let row = |at: usize| order.row(&full(rows.rows[at]));
        let sorted = &mut orders[order as usize];
        if sorted.len() == 0 {
            *sorted = Sorted::new_unless(rows.rows.len(), row, stop)?;
        } else {
            sorted.change_many(rows.rows.len(), |at| (row(at), true));
        }
    }
    Some(rows.rows)
}

/// Those of sorted rows whose quads are neither held nor derived.
fn missing<const N: usize>(
    known: &Sorted<WIDTH>,
    rows: &[[u32; N]],
    full: impl Fn([u32; N]) -> Row<WIDTH> + Sync,
) -> Vec<[u32; N]> {
    let missing = each(rows.chunks(1 << 13).collect(), |rows: &[[u32; N]]| {
        let mut known = known.finder();
        let rows = rows.iter().filter(|&&row| {
            let first = known.first(&full(row)[..STATE]);
            first.is_none_or(|first| first[STATE] == WITHDRAWN)
        });
        Some(rows.copied().collect::<Vec<_>>())
    });
    missing.expect("nothing stops it").concat()
}
