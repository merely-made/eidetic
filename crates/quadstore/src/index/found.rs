use super::{DERIVED, HELD, STATE, WIDTH, span, term};
use crate::block::{Block, Reader};
use crate::sorted::{Runs, Sorted};
use crate::{Quad, QuadMeta, TermId, View};

/// What of the rows of a block has to be read, beside their ids, to know which ones a view shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Shown {
    None,
    /// All of them, each the only one of its quad. They are held, or else derived.
    All {
        held: bool,
    },
    /// They are held or derived, each the only one of its quad.
    ByState,
    ByRow,
}

impl Shown {
    pub(super) fn of(block: &Block<WIDTH>, view: View) -> Self {
        let says_more = (STATE + 1..WIDTH).any(|column| block.only(column) != Some(0));
        match block.only(STATE) {
            Some(state) if !view.shows(state) => Self::None,
            Some(DERIVED) => Self::All { held: false },
            Some(HELD) if !says_more => Self::All { held: true },
            None if !says_more && block.at_most(STATE) <= DERIVED => Self::ByState,
            _ => Self::ByRow,
        }
    }
}

pub(super) struct Found<'a> {
    pub(super) runs: Runs<'a, WIDTH>,
    pub(super) after: Option<Runs<'a, WIDTH>>,
    block: Option<InBlock<'a>>,
    last: [u32; 4],
    places: [usize; 4],
    view: View,
}

/// Where the reading is in a block.
struct InBlock<'a> {
    left: usize,
    ids: Reader<'a, 4>,
    rest: Rest<'a>,
}

enum Rest<'a> {
    Same(QuadMeta),
    State(Reader<'a, 1>),
    Row(Reader<'a, 3>),
}

const fn meta(held: bool) -> QuadMeta {
    QuadMeta {
        held,
        ..QuadMeta::HELD
    }
}

impl<'a> Found<'a> {
    pub(super) fn new(orders: &'a [Sorted<WIDTH>], bound: [Option<TermId>; 4], view: View) -> Self {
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
            let rest = match Shown::of(block, self.view) {
                Shown::None => continue,
                Shown::All { held } => Rest::Same(meta(held)),
                Shown::ByState => Rest::State(block.read(rows.start, [STATE])),
                Shown::ByRow => Rest::Row(block.read(rows.start, [STATE, STATE + 1, STATE + 2])),
            };
            let [state] = block.read(rows.end - 1, [STATE]).next();
            if !matches!(rest, Rest::Row(_)) && self.view.shows(state) {
                // More rows of the last quad can follow in the next block.
                self.last = block.read(rows.end - 1, self.places).next();
            }
            self.block = Some(InBlock {
                left: rows.len(),
                ids: block.read(rows.start, self.places),
                rest,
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
            let meta = match &mut block.rest {
                Rest::Same(meta) => *meta,
                Rest::State(states) => {
                    let [state] = states.next();
                    if !self.view.shows(state) {
                        continue;
                    }
                    meta(state == HELD)
                }
                Rest::Row(rest) => {
                    let [state, asserter, statement] = rest.next();
                    if ids == self.last || !self.view.shows(state) {
                        continue;
                    }
                    self.last = ids;
                    QuadMeta {
                        held: state == HELD,
                        asserter: TermId::from_u32(asserter),
                        statement: TermId::from_u32(statement),
                    }
                }
            };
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

    /// Reads one row of a block that shows all of its rows, and only the states where they decide.
    fn count(mut self) -> usize {
        let mut quads = 0;
        while self.next().is_some() {
            quads += 1;
            let Some(InBlock { left, rest, .. }) = &mut self.block else {
                continue;
            };
            quads += match rest {
                Rest::Same(_) => std::mem::take(left),
                Rest::State(states) => {
                    let shows = |_| usize::from(self.view.shows(states.next()[0]));
                    (0..std::mem::take(left)).map(shows).sum()
                }
                Rest::Row(_) => 0,
            };
        }
        quads
    }
}
