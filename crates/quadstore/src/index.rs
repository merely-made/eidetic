mod counts;
#[cfg(test)]
mod counts_tests;
mod estimate;
#[cfg(test)]
mod estimate_tests;

use std::collections::{BTreeMap, HashMap};

use crate::block::{Block, Change, Reader, Row};
use crate::sorted::{Runs, Sorted, Span};
use crate::sorting::{Sorting, Stop};
use crate::{Graphs, Quad, QuadMeta, TermId, View};

pub use estimate::{Estimate, Terms};

/// The columns of a row after the four ids: 1 if the row is withdrawn, the asserter, and the statement. A
/// missing one is 0. Rows of one quad are therefore in the order of `QuadMeta::rank`.
const WITHDRAWN: usize = 4;
const WIDTH: usize = 7;
/// How many rows a builder keeps in one piece.
const CHUNK: usize = 1 << 16;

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
        u32::from(!meta.held),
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
    /// Each named graph, with how many held rows it has, and how many rows.
    graphs: Sorted<3>,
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
        // Whether each row that is named was there, and whether it is in the end.
        let mut touched: HashMap<Row<WIDTH>, (bool, bool)> = HashMap::new();
        let mut set = |quad: Quad, meta: QuadMeta, there: bool| {
            touched
                .entry(row(&quad, &meta))
                .and_modify(|known| known.1 = there)
                .or_insert_with(|| (self.contains(&quad, &meta), there));
        };
        for (quad, meta) in removed {
            set(quad, meta, false);
        }
        for (quad, meta) in asserted {
            set(quad, meta, true);
        }
        for (quad, meta) in withdrawn {
            set(quad, QuadMeta { held: true, ..meta }, false);
            set(
                quad,
                QuadMeta {
                    held: false,
                    ..meta
                },
                true,
            );
        }
        let changes = touched.into_iter().filter(|(_, (was, is))| was != is);
        let (default, named): (Vec<_>, Vec<_>) = changes
            .map(|(row, (_, is))| (row, is))
            .partition(|(row, _)| row[3] == TermId::DEFAULT_GRAPH.as_u32());
        self.count_graphs(&named);
        change(&mut self.default, &default);
        change(&mut self.named, &named);
    }

    fn count_graphs(&mut self, changes: &[Change<WIDTH>]) {
        let mut counts: BTreeMap<u32, (i64, i64)> = BTreeMap::new();
        for (row, there) in changes {
            let by = if *there { 1 } else { -1 };
            let (held, rows) = counts.entry(row[3]).or_default();
            *held += by * i64::from(row[WITHDRAWN] == 0);
            *rows += by;
        }
        let mut changes = Vec::with_capacity(2 * counts.len());
        for (graph, (held, rows)) in counts {
            let old = self.graphs.rows(self.graphs.span(&[graph])).next();
            let count = |old: u32, by: i64| {
                u32::try_from(i64::from(old) + by).expect("a graph has 0 to u32::MAX rows")
            };
            let [_, old_held, old_rows] = old.unwrap_or([graph, 0, 0]);
            let new = [graph, count(old_held, held), count(old_rows, rows)];
            if old == Some(new) {
                continue;
            }
            changes.extend(old.map(|old| (old, false)));
            changes.extend((new[2] != 0).then_some((new, true)));
        }
        changes.sort_unstable();
        self.graphs.change(&changes);
    }

    fn list_graphs(&mut self) {
        let mut graphs: Vec<[u32; 3]> = Vec::new();
        let mut add = |graph: u32, withdrawn: u32, count: u32| {
            if graphs.last().is_none_or(|last| last[0] != graph) {
                graphs.push([graph, 0, 0]);
            }
            let [_, held, rows] = graphs.last_mut().expect("there is one");
            *held += if withdrawn == 0 { count } else { 0 };
            *rows += count;
        };
        let rows = &self.named[Order::Gspo as usize];
        for (block, rows) in rows.runs(rows.span(&[])) {
            if let (Some(graph), Some(withdrawn)) = (block.only(0), block.only(WITHDRAWN)) {
                add(graph, withdrawn, rows.len() as u32);
            } else {
                block.rows().for_each(|row| add(row[0], row[WITHDRAWN], 1));
            }
        }
        self.graphs = Sorted::new(graphs.len(), |at| graphs[at]);
    }

    /// The quads that fit, each once, with the first of its rows that the view admits. Those in the default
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

    /// How many rows `pattern` goes through. It counts a quad once for each of its rows, and withdrawn ones too.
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
            .filter(move |[_, held, _]| view == View::History || *held != 0)
            .map(|[graph, ..]| term(graph))
    }

    #[must_use]
    pub fn contains_graph(&self, graph: TermId, view: View) -> bool {
        let mut found = self.graphs.rows(self.graphs.span(&[graph.as_u32()]));
        found.any(|[_, held, _]| view == View::History || held != 0)
    }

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

fn change(orders: &mut [Sorted<WIDTH>], changes: &[Change<WIDTH>]) {
    if changes.is_empty() {
        return;
    }
    let one = |(order, sorted): (&Order, &mut Sorted<WIDTH>)| {
        let mut changes: Vec<_> = changes
            .iter()
            .map(|(row, there)| (order.row(row), *there))
            .collect();
        changes.sort_unstable();
        sorted.change(&changes);
    };
    #[cfg(feature = "parallel")]
    if changes.len() > 1_000 {
        use rayon::prelude::*;
        ORDERS.par_iter().zip(orders).for_each(one);
        return;
    }
    ORDERS.iter().zip(orders).for_each(one);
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

struct Found<'a> {
    runs: Runs<'a, WIDTH>,
    after: Option<Runs<'a, WIDTH>>,
    block: Option<InBlock<'a>>,
    last: [u32; 4],
    places: [usize; 4],
    view: View,
}

/// Whether every row of a block is held and says no more. Each is then the first of its quad.
fn is_plain(block: &Block<WIDTH>) -> bool {
    (WITHDRAWN..WIDTH).all(|column| block.only(column) == Some(0))
}

/// Where the reading is in a block.
struct InBlock<'a> {
    left: usize,
    ids: Reader<'a, 4>,
    /// Nothing if the block is plain.
    more: Option<Reader<'a, 3>>,
}

impl<'a> Found<'a> {
    fn new(orders: &'a [Sorted<WIDTH>], bound: [Option<TermId>; 4], view: View) -> Self {
        let (order, sorted, span) = span(orders, bound);
        Self {
            runs: sorted.runs(span),
            after: None,
            block: None,
            last: [0; 4],
            places: order.places(),
            view,
        }
    }

    /// Goes to the next block that has something for the view.
    fn advance(&mut self) -> Option<()> {
        loop {
            let Some((block, rows)) = self.runs.next() else {
                self.runs = self.after.take()?;
                continue;
            };
            if self.view == View::Live && block.only(WITHDRAWN) == Some(1) {
                continue;
            }
            let plain = is_plain(block);
            if plain {
                // More rows of the last quad can follow in the next block.
                self.last = block.read(rows.end - 1, self.places).next();
            }
            self.block = Some(InBlock {
                left: rows.len(),
                ids: block.read(rows.start, self.places),
                more: (!plain)
                    .then(|| block.read(rows.start, [WITHDRAWN, WITHDRAWN + 1, WITHDRAWN + 2])),
            });
            return Some(());
        }
    }
}

impl Iterator for Found<'_> {
    type Item = (Quad, QuadMeta);

    #[inline]
    fn next(&mut self) -> Option<(Quad, QuadMeta)> {
        loop {
            let Some(block) = self.block.as_mut().filter(|block| block.left != 0) else {
                self.advance()?;
                continue;
            };
            block.left -= 1;
            let ids = block.ids.next();
            let mut meta = QuadMeta::HELD;
            if let Some(more) = &mut block.more {
                let [withdrawn, asserter, statement] = more.next();
                if ids == self.last || (withdrawn != 0 && self.view == View::Live) {
                    continue;
                }
                self.last = ids;
                meta = QuadMeta {
                    held: withdrawn == 0,
                    asserter: TermId::from_u32(asserter),
                    statement: TermId::from_u32(statement),
                };
            }
            let [subject, predicate, object, graph] = ids.map(term);
            let quad = Quad {
                subject,
                predicate,
                object,
                graph,
            };
            return Some((quad, meta));
        }
    }

    /// Reads one row of a plain block, and every row of the others.
    fn count(mut self) -> usize {
        let mut quads = 0;
        while self.next().is_some() {
            quads += 1;
            if let Some(InBlock {
                left, more: None, ..
            }) = &mut self.block
            {
                quads += std::mem::take(left);
            }
        }
        quads
    }
}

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
struct Chunks<const N: usize>(Vec<Vec<[u32; N]>>);

impl<const N: usize> Chunks<N> {
    fn push(&mut self, row: [u32; N]) {
        match self.0.last_mut() {
            Some(last) if last.len() < CHUNK => last.push(row),
            _ => self.0.push(vec![row]),
        }
    }

    fn len(&self) -> usize {
        self.0.iter().map(Vec::len).sum()
    }

    fn take(self) -> impl Iterator<Item = [u32; N]> {
        self.0.into_iter().flatten()
    }

    fn sorting(self) -> Sorting<N> {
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
fn fill<const N: usize>(
    orders: &mut [Sorted<WIDTH>],
    mut rows: Sorting<N>,
    full: impl Fn([u32; N]) -> Row<WIDTH> + Sync,
    stop: Stop<'_>,
) -> Option<()> {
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
        }
        let row = |at: usize| order.row(&full(rows.rows[at]));
        orders[order as usize] = Sorted::new_unless(rows.rows.len(), row, stop)?;
    }
    Some(())
}
