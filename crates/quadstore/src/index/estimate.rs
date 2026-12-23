use super::{ORDERS, Order, QuadIndex, WIDTH, span, span_in};
use crate::sorted::Sorted;
use crate::{Graphs, TermId};

/// How many rows are looked at for each place that is not bound.
const SAMPLE: usize = 16;

/// What [`QuadIndex::estimate`] expects.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Estimate {
    /// Not a guess: what [`QuadIndex::count`] gives.
    pub rows: usize,
    pub subjects: Terms,
    pub predicates: Terms,
    pub objects: Terms,
    pub graphs: Terms,
}

/// About the terms that some rows have in one place.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Terms {
    /// How many different ones there are.
    pub different: usize,
    /// How many of the rows have the same term as one of them, on average over the rows. This is `rows / different`
    /// if each term has as many rows as the others, and more if a few terms have most of the rows.
    pub alike: usize,
}

impl QuadIndex {
    /// How many rows `pattern` goes through, and about how many different terms they have in each place.
    ///
    /// It looks at a few rows only, so it takes microseconds however many there are, and gives the same for the
    /// same rows each time. It is exact if there are few rows. For a query planner.
    #[must_use]
    pub fn estimate(
        &self,
        subject: Option<TermId>,
        predicate: Option<TermId>,
        object: Option<TermId>,
        graphs: Graphs,
    ) -> Estimate {
        let bound = [subject, predicate, object, graphs.one()];
        let parts = [self.part(graphs), &self.default];
        let parts = &parts[..if graphs == Graphs::All { 2 } else { 1 }];
        let rows = count(parts, bound);
        let one = Terms {
            different: rows.min(1),
            alike: rows,
        };
        let terms = |place: usize| match rows {
            0 | 1 => one,
            _ if bound[place].is_some() => one,
            _ => Sums::of(parts, bound, place).terms(rows),
        };
        let graphs = if let Graphs::One(_) = graphs {
            one
        } else {
            let mut sums = Sums::of(&parts[..1], bound, 3);
            let default = count(&parts[1..], bound) as f64;
            sums.different += default.min(1.0);
            sums.squares += default * default;
            sums.terms(rows)
        };
        Estimate {
            rows,
            subjects: terms(0),
            predicates: terms(1),
            objects: terms(2),
            graphs,
        }
    }
}

fn count(parts: &[&[Sorted<WIDTH>]], bound: [Option<TermId>; 4]) -> usize {
    parts.iter().map(|orders| span(orders, bound).2.rows).sum()
}

/// Sums over the terms in a place.
#[derive(Default)]
struct Sums {
    different: f64,
    /// Of how many rows each has, times itself.
    squares: f64,
}

impl Sums {
    /// Guesses them from some of the rows. Of the rows with the same term each counts for its share, so that
    /// together they count for one.
    fn of(parts: &[&[Sorted<WIDTH>]], bound: [Option<TermId>; 4], place: usize) -> Self {
        let mut sums = Self::default();
        for orders in parts {
            let together = with_next(orders, bound, place);
            let (order, sorted, found) = together.map_or_else(
                || span(orders, bound),
                |order| span_in(orders, order, bound),
            );
            let column = order.places()[place];
            let alike = |nth: usize| {
                if let (Some(_), [_]) = (together, parts) {
                    return sorted.row(found, nth, column + 1).1;
                }
                let mut bound = bound;
                bound[place] = TermId::from_u32(sorted.row(found, nth, 0).0[column]);
                count(parts, bound)
            };

            let looked_at = found.rows.min(SAMPLE);
            let step = found.rows / looked_at.max(1);
            let weight = found.rows as f64 / looked_at.max(1) as f64;
            for nth in 0..looked_at {
                let alike = alike(nth * step + step / 2) as f64;
                sums.different += weight / alike;
                sums.squares += weight * alike;
            }

            if parts.len() == 1 && together.is_some() && sums.different < 2.0 * SAMPLE as f64 {
                // So few that they can be counted, each time going on after the last row with the same term.
                let (mut counted, mut nth) = (Self::default(), 0);
                for _ in 0..4 * SAMPLE {
                    if nth == found.rows {
                        return counted;
                    }
                    let alike = alike(nth);
                    counted.different += 1.0;
                    counted.squares += (alike * alike) as f64;
                    nth += alike;
                }
            }
        }
        sums
    }

    fn terms(&self, rows: usize) -> Terms {
        let limited = |number: f64| (number.round() as usize).clamp(rows.min(1), rows);
        Terms {
            different: limited(self.different),
            alike: limited(self.squares / rows.max(1) as f64),
        }
    }
}

/// The order that has the rows of a pattern together, and among them those with the same term in a place.
fn with_next(orders: &[Sorted<WIDTH>], bound: [Option<TermId>; 4], place: usize) -> Option<Order> {
    let given = bound.iter().flatten().count();
    ORDERS.into_iter().take(orders.len()).find(|order| {
        let columns = order.columns();
        columns[..given]
            .iter()
            .all(|&column| bound[column].is_some())
            && columns[given] == place
    })
}
