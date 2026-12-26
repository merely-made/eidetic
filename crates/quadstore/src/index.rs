mod builder;
mod counts;
#[cfg(test)]
mod counts_tests;
mod derived;
mod estimate;
#[cfg(test)]
mod estimate_tests;
mod found;

use std::collections::BTreeMap;

use crate::block::{Change, Row};
use crate::sorted::{Sorted, Span};
use crate::sorting::each;
use crate::{Graphs, Quad, QuadMeta, TermId, View};

pub use builder::QuadIndexBuilder;
pub use estimate::{Estimate, Terms};
use found::Found;

/// The columns of a row after the four ids: its state, the asserter, and the statement. A missing one is 0. Rows
/// of one quad are therefore in the order of `QuadMeta::rank`.
const STATE: usize = 4;
const WIDTH: usize = 7;

const HELD: u32 = 0;
/// Such a row says no more, and its quad has no held row.
const DERIVED: u32 = 1;
const WITHDRAWN: u32 = 2;

/// So many changes are worth another core.
const MANY: usize = if cfg!(test) { 10 } else { 1_000 };

/// Quads in every order that a pattern can need. The first letter is what they are sorted by first.
#[derive(Clone, Copy, Debug)]
enum Order {
    Spog,
    Posg,
    Ospg,
    Gspo,
    Gpos,
    Gosp,
}

const ORDERS: [Order; 6] = [
    Order::Spog,
    Order::Posg,
    Order::Ospg,
    Order::Gspo,
    Order::Gpos,
    Order::Gosp,
];
/// How many of the orders the default graph needs.
const DEFAULT_ORDERS: usize = 3;

impl Order {
    /// Which of subject, predicate, object and graph each of the first four columns holds.
    const fn columns(self) -> [usize; 4] {
        match self {
            Self::Spog => [0, 1, 2, 3],
            Self::Posg => [1, 2, 0, 3],
            Self::Ospg => [2, 0, 1, 3],
            Self::Gspo => [3, 0, 1, 2],
            Self::Gpos => [3, 1, 2, 0],
            Self::Gosp => [3, 2, 0, 1],
        }
    }

    /// The order in which the rows for these bound positions are together.
    const fn for_bound(subject: bool, predicate: bool, object: bool, graph: bool) -> Self {
        match (subject, predicate, object, graph) {
            (_, false, false, false) | (true, true, _, false) => Self::Spog,
            (false, true, _, false) => Self::Posg,
            (_, false, true, false) => Self::Ospg,
            (_, false, false, true) | (true, true, _, true) => Self::Gspo,
            (false, true, _, true) => Self::Gpos,
            (_, false, true, true) => Self::Gosp,
        }
    }

    /// Which column holds the subject, the predicate, the object and the graph.
    fn places(self) -> [usize; 4] {
        let mut places = [0; 4];
        for (place, column) in self.columns().into_iter().enumerate() {
            places[column] = place;
        }
        places
    }

    fn row(self, row: &Row<WIDTH>) -> Row<WIDTH> {
        let [a, b, c, d] = self.columns();
        [row[a], row[b], row[c], row[d], row[4], row[5], row[6]]
    }
}

impl View {
    const fn shows(self, state: u32) -> bool {
        match self {
            Self::Live => state == HELD,
            Self::History => state != DERIVED,
            Self::Combined => state != WITHDRAWN,
        }
    }
}

impl Graphs {
    /// The graph to look for among the named ones.
    fn one(self) -> Option<TermId> {
        match self {
            Self::One(TermId::DEFAULT_GRAPH) | Self::Named | Self::All => None,
            Self::One(graph) => Some(graph),
        }
    }
}

fn row(quad: &Quad, meta: &QuadMeta) -> Row<WIDTH> {
    [
        quad.subject.as_u32(),
        quad.predicate.as_u32(),
        quad.object.as_u32(),
        quad.graph.as_u32(),
        if meta.held { HELD } else { WITHDRAWN },
        meta.asserter.map_or(0, TermId::as_u32),
        meta.statement.map_or(0, TermId::as_u32),
    ]
}

/// The quads of a dataset, in small packed blocks.
///
/// A copy is cheap and shares the blocks, so a reader can keep one while the original changes.
#[derive(Clone, Debug, Default)]
pub struct QuadIndex {
    default: [Sorted<WIDTH>; DEFAULT_ORDERS],
    named: [Sorted<WIDTH>; ORDERS.len()],
    /// Each named graph, with how many rows of each state it has.
    graphs: Sorted<4>,
    /// How many derived rows there are.
    derived: usize,
}

impl QuadIndex {
    pub fn build(rows: impl IntoIterator<Item = (Quad, QuadMeta)>) -> QuadIndex {
        let mut builder = QuadIndexBuilder::default();
        for (quad, meta) in rows {
            builder.push(&quad, &meta);
        }
        builder.finish()
    }

    pub fn apply(
        &mut self,
        asserted: impl IntoIterator<Item = (Quad, QuadMeta)>,
        withdrawn: impl IntoIterator<Item = (Quad, QuadMeta)>,
        removed: impl IntoIterator<Item = (Quad, QuadMeta)>,
    ) {
        let mut named = Vec::new();
        for (quad, meta) in removed {
            named.push((row(&quad, &meta), false));
        }
        for (quad, meta) in asserted {
            if meta.held && self.derived != 0 {
                named.push((derived::row(&quad), false));
            }
            named.push((row(&quad, &meta), true));
        }
        for (quad, meta) in withdrawn {
            named.push((row(&quad, &QuadMeta { held: true, ..meta }), false));
            let held = false;
            named.push((row(&quad, &QuadMeta { held, ..meta }), true));
        }
        self.set(named);
    }

    /// Puts each row in or takes it out. The last word on a row counts.
    fn set(&mut self, mut named: Vec<Change<WIDTH>>) {
        #[cfg(feature = "parallel")]
        if named.len() > MANY {
            use rayon::prelude::*;
            named.par_sort_by_key(|(row, _)| *row);
        }
        named.sort_by_key(|(row, _)| *row);
        named.dedup_by(|later, kept| {
            let same = later.0 == kept.0;
            kept.1 = if same { later.1 } else { kept.1 };
            same
        });
        let is_default = |row: &Row<WIDTH>| row[3] == TermId::DEFAULT_GRAPH.as_u32();
        let changes = each(named.chunks(MANY).collect(), |named: &[Change<WIDTH>]| {
            let mut default = self.default[0].finder();
            let mut others = self.named[0].finder();
            let changes = named.iter().filter(|(row, there)| {
                let finder = if is_default(row) {
                    &mut default
                } else {
                    &mut others
                };
                finder.first(row).is_some() != *there
            });
            Some(changes.copied().collect::<Vec<_>>())
        });
        let changes = changes.expect("nothing stops it").into_iter().flatten();
        let (default, named): (Vec<_>, Vec<_>) = changes.partition(|(row, _)| is_default(row));
        let by = |there: bool| if there { 1 } else { -1 };
        let states = named
            .iter()
            .map(|(row, there)| (row[3], row[STATE], by(*there)));
        self.count_graphs(states);
        for (row, there) in default.iter().chain(&named) {
            if row[STATE] == DERIVED {
                self.derived = self.derived.wrapping_add_signed(by(*there) as isize);
            }
        }
        change(&mut self.default, &default);
        change(&mut self.named, &named);
    }

    /// Adds to how many rows of a state a graph has.
    fn count_graphs(&mut self, changes: impl Iterator<Item = (u32, u32, i64)>) {
        let mut counts: BTreeMap<u32, [i64; 3]> = BTreeMap::new();
        for (graph, state, by) in changes {
            counts.entry(graph).or_default()[state as usize] += by;
        }
        let mut changes = Vec::with_capacity(2 * counts.len());
        for (graph, counts) in counts {
            let old = self.graphs.rows(self.graphs.span(&[graph])).next();
            let mut new = old.unwrap_or([graph, 0, 0, 0]);
            for (count, by) in new[1..].iter_mut().zip(counts) {
                let sum = u32::try_from(i64::from(*count) + by);
                *count = sum.expect("a graph has 0 to u32::MAX rows");
            }
            if old == Some(new) {
                continue;
            }
            changes.extend(old.map(|old| (old, false)));
            changes.extend((new[1..] != [0; 3]).then_some((new, true)));
        }
        changes.sort_unstable();
        self.graphs.change(&changes);
    }

    fn list_graphs(&mut self) {
        let mut graphs: Vec<Row<4>> = Vec::new();
        let mut add = |graph: u32, state: u32, count: u32| {
            if graphs.last().is_none_or(|last| last[0] != graph) {
                graphs.push([graph, 0, 0, 0]);
            }
            let last = graphs.last_mut().expect("there is one");
            last[1 + state as usize] += count;
        };
        let rows = &self.named[Order::Gspo as usize];
        for (block, rows) in rows.runs(rows.span(&[])) {
            if let (Some(graph), Some(state)) = (block.only(0), block.only(STATE)) {
                add(graph, state, rows.len() as u32);
            } else {
                block.rows().for_each(|row| add(row[0], row[STATE], 1));
            }
        }
        self.graphs = Sorted::new(graphs.len(), |at| graphs[at]);
    }

    /// The quads that fit, each once, with the first of its rows that the view shows. Those in the default
    /// graph come last. Its `count` is fast, because it doesn't read each quad.
    pub fn pattern(
        &self,
        subject: Option<TermId>,
        predicate: Option<TermId>,
        object: Option<TermId>,
        graphs: Graphs,
        view: View,
    ) -> impl Iterator<Item = (Quad, QuadMeta)> + '_ {
        let bound = [subject, predicate, object, graphs.one()];
        let mut found = Found::new(self.part(graphs), bound, view);
        if graphs == Graphs::All {
            // Both parts are read in the same order, because it depends on what is bound.
            let default = Found::new(&self.default, bound, view);
            found.after = Some(default.runs);
        }
        found
    }

    /// How many rows `pattern` goes through. It counts a quad once for each of its rows, and withdrawn and derived
    /// ones too.
    #[must_use]
    pub fn count(
        &self,
        subject: Option<TermId>,
        predicate: Option<TermId>,
        object: Option<TermId>,
        graphs: Graphs,
    ) -> usize {
        let bound = [subject, predicate, object, graphs.one()];
        let more = match graphs {
            Graphs::All => span(&self.default, bound).2.rows,
            Graphs::Named | Graphs::One(_) => 0,
        };
        span(self.part(graphs), bound).2.rows + more
    }

    /// The default graph if it is the only one, and else the named graphs.
    fn part(&self, graphs: Graphs) -> &[Sorted<WIDTH>] {
        match graphs {
            Graphs::One(TermId::DEFAULT_GRAPH) => &self.default,
            Graphs::One(_) | Graphs::Named | Graphs::All => &self.named,
        }
    }

    pub fn graph_names(&self, view: View) -> impl Iterator<Item = TermId> {
        self.graphs
            .rows(self.graphs.span(&[]))
            .filter(move |counts| shows_some(view, counts))
            .map(|[graph, ..]| term(graph))
    }

    #[must_use]
    pub fn contains_graph(&self, graph: TermId, view: View) -> bool {
        let mut found = self.graphs.rows(self.graphs.span(&[graph.as_u32()]));
        found.any(|counts| shows_some(view, &counts))
    }

    /// How many rows there are, whatever a view shows.
    #[must_use]
    pub fn len(&self) -> usize {
        self.default[0].len() + self.named[0].len()
    }

    #[must_use]
    pub fn contains(&self, quad: &Quad, meta: &QuadMeta) -> bool {
        self.part(Graphs::One(quad.graph))[0].contains(&row(quad, meta))
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    #[must_use]
    pub fn memory_bytes(&self) -> usize {
        let quads = self.default.iter().chain(&self.named);
        size_of::<Self>()
            + quads.map(Sorted::memory_bytes).sum::<usize>()
            + self.graphs.memory_bytes()
    }
}

/// Whether a view shows a row of a graph with so many rows of each state.
fn shows_some(view: View, counts: &Row<4>) -> bool {
    let mut states = (HELD..).zip(&counts[1..]);
    states.any(|(state, count)| *count != 0 && view.shows(state))
}

fn change(orders: &mut [Sorted<WIDTH>], changes: &[Change<WIDTH>]) {
    if changes.is_empty() {
        return;
    }
    let in_order = |order: Order| {
        let changes = changes.iter().map(|(row, there)| (order.row(row), *there));
        changes.collect::<Vec<_>>()
    };
    #[cfg(feature = "parallel")]
    if changes.len() > MANY {
        use rayon::prelude::*;
        ORDERS.par_iter().zip(orders).for_each(|(order, sorted)| {
            let mut changes = in_order(*order);
            changes.par_sort_unstable();
            sorted.change_many(changes.len(), |at| changes[at]);
        });
        return;
    }
    for (order, sorted) in ORDERS.into_iter().zip(orders) {
        let mut changes = in_order(order);
        changes.sort_unstable();
        sorted.change(&changes);
    }
}

fn term(id: u32) -> TermId {
    TermId::from_u32(id).expect("a row holds ids")
}

/// The order that has the rows of a pattern together, and where they are.
fn span(orders: &[Sorted<WIDTH>], bound: [Option<TermId>; 4]) -> (Order, &Sorted<WIDTH>, Span) {
    let [subject, predicate, object, graph] = bound.map(|id| id.is_some());
    let order = Order::for_bound(subject, predicate, object, graph);
    span_in(orders, order, bound)
}

/// Where the rows of a pattern are in an order that has them together.
fn span_in(
    orders: &[Sorted<WIDTH>],
    order: Order,
    bound: [Option<TermId>; 4],
) -> (Order, &Sorted<WIDTH>, Span) {
    let mut prefix = [0; 4];
    let mut length = 0;
    for id in order.columns().iter().map_while(|&column| bound[column]) {
        prefix[length] = id.as_u32();
        length += 1;
    }
    let sorted = &orders[order as usize];
    (order, sorted, sorted.span(&prefix[..length]))
}
