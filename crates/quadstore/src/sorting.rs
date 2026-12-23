//! Sorts many rows of numbers by their columns, on every core.

/// Fewer rows are sorted by comparing them.
const FEW: usize = if cfg!(test) { 50 } else { 1 << 12 };
/// The fewest rows that a core takes at once.
const CHUNK: usize = if cfg!(test) { 20 } else { 1 << 15 };
/// The most bits of a number that one pass sorts by.
const DIGIT: u32 = 11;

/// Asks whether to give up. It is asked every few milliseconds, by every core.
pub(crate) type Stop<'a> = &'a (dyn Fn() -> bool + Sync);

/// Rows, and room for as many again.
#[derive(Debug, Default)]
pub(crate) struct Sorting<const N: usize> {
    pub(crate) rows: Vec<[u32; N]>,
    room: Vec<[u32; N]>,
}

impl<const N: usize> Sorting<N> {
    pub(crate) fn new(rows: Vec<[u32; N]>) -> Self {
        Self {
            rows,
            room: Vec::new(),
        }
    }

    /// Sorts by these columns, the first one first. `sorted` tells how many of the last ones the rows are in the
    /// order of already.
    pub(crate) fn by(&mut self, columns: &[usize], sorted: usize, stop: Stop<'_>) -> Option<()> {
        if self.rows.len() < FEW {
            self.rows.sort_unstable_by(|a, b| {
                let column = |&column: &usize| a[column].cmp(&b[column]);
                columns
                    .iter()
                    .map(column)
                    .find(|order| order.is_ne())
                    .unwrap_or(std::cmp::Ordering::Equal)
            });
            return Some(());
        }
        let columns = &columns[..columns.len() - sorted];
        columns
            .iter()
            .rev()
            .try_for_each(|&column| self.by_one(column, stop))
    }

    /// Rows with the same number stay in the order in which they are.
    fn by_one(&mut self, column: usize, stop: Stop<'_>) -> Option<()> {
        let size = CHUNK.max(self.rows.len().div_ceil(4 * cores()));
        let ends = each(self.rows.chunks(size).collect(), |rows: &[[u32; N]]| {
            let numbers = rows.iter().map(|row| row[column]);
            (!stop())
                .then(|| numbers.fold((u32::MAX, 0), |(low, high), at| (low.min(at), high.max(at))))
        })?;
        let lowest = ends.iter().map(|ends| ends.0).min()?;
        let bits = 32 - (ends.iter().map(|ends| ends.1).max()? - lowest).leading_zeros();
        let passes = bits.div_ceil(DIGIT);
        for pass in 0..passes {
            let width = bits.div_ceil(passes);
            let digit = |row: &[u32; N]| {
                ((row[column] - lowest) >> (pass * width)) as usize & ((1 << width) - 1)
            };
            let counts = each(self.rows.chunks(size).collect(), |rows: &[[u32; N]]| {
                let mut counts = vec![0_usize; 1 << width];
                rows.iter().for_each(|row| counts[digit(row)] += 1);
                (!stop()).then_some(counts)
            })?;
            self.room.resize(self.rows.len(), [0; N]);
            // For each chunk of rows, where those with each digit go.
            let mut places: Vec<_> = counts
                .iter()
                .map(|_| Vec::with_capacity(1 << width))
                .collect();
            let mut room = self.room.as_mut_slice();
            for digit in 0..1 << width {
                for (places, counts) in places.iter_mut().zip(&counts) {
                    let (place, rest) = room.split_at_mut(counts[digit]);
                    places.push(place.iter_mut());
                    room = rest;
                }
            }
            each(
                self.rows.chunks(size).zip(places).collect(),
                |(rows, mut places)| {
                    for row in rows {
                        *places[digit(row)].next().expect("they were counted") = *row;
                    }
                    (!stop()).then_some(())
                },
            )?;
            std::mem::swap(&mut self.rows, &mut self.room);
        }
        Some(())
    }
}

#[cfg(feature = "parallel")]
fn cores() -> usize {
    rayon::current_num_threads()
}

#[cfg(not(feature = "parallel"))]
const fn cores() -> usize {
    1
}

/// Does something with each item, on every core, and gives the results in order.
pub(crate) fn each<T: Send, R: Send>(
    items: Vec<T>,
    work: impl Fn(T) -> Option<R> + Sync + Send,
) -> Option<Vec<R>> {
    #[cfg(feature = "parallel")]
    {
        use rayon::prelude::*;
        items.into_par_iter().map(work).collect()
    }
    #[cfg(not(feature = "parallel"))]
    items.into_iter().map(work).collect()
}
