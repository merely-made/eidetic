//! Up to 256 rows of numbers, in as few bits as they need.

use std::cmp::Ordering;
use std::mem::size_of;

/// The most rows in a block.
pub(crate) const BLOCK: usize = 256;

pub(crate) type Row<const W: usize> = [u32; W];

/// A row to put in if `true`, and else to take out.
pub(crate) type Change<const W: usize> = (Row<W>, bool);

/// Each column holds how far its values are above the lowest one, in as many bits as that takes. A column
/// with one value takes none.
#[derive(Debug)]
pub(crate) struct Block<const W: usize> {
    rows: u16,
    row_bits: u16,
    bits: [u8; W],
    /// Where each column begins in a row.
    offsets: [u8; W],
    lowest: Row<W>,
    /// The rows, and 8 more bytes, so that 8 bytes can be read from everywhere.
    packed: Box<[u8]>,
}

impl<const W: usize> Block<W> {
    pub(crate) fn pack(rows: &[Row<W>]) -> Self {
        let (mut lowest, mut highest) = (rows[0], rows[0]);
        for row in rows {
            for at in 0..W {
                lowest[at] = lowest[at].min(row[at]);
                highest[at] = highest[at].max(row[at]);
            }
        }
        let bits =
            std::array::from_fn(|at| (32 - (highest[at] - lowest[at]).leading_zeros()) as u8);
        let mut row_bits = 0;
        let offsets = bits.map(|bits: u8| {
            let offset = row_bits;
            row_bits += bits;
            offset
        });
        let mut block = Self {
            rows: 0,
            row_bits: row_bits.into(),
            bits,
            offsets,
            lowest,
            packed: Box::default(),
        };
        block.reserve(rows.len());
        rows.iter().for_each(|row| block.push(row));
        block
    }

    fn reserve(&mut self, rows: usize) {
        self.packed = vec![0; (rows * self.row_bits()).div_ceil(8) + 8].into_boxed_slice();
    }

    fn row_bits(&self) -> usize {
        self.row_bits.into()
    }

    /// Adds a row that fits.
    fn push(&mut self, row: &Row<W>) {
        let end = self.len() * self.row_bits();
        for at in (0..W).filter(|&at| self.bits[at] != 0) {
            let value = u64::from(row[at] - self.lowest[at]);
            add(&mut self.packed, end + usize::from(self.offsets[at]), value);
        }
        self.rows += 1;
    }

    pub(crate) fn len(&self) -> usize {
        self.rows.into()
    }

    pub(crate) fn memory_bytes(&self) -> usize {
        size_of::<Self>() + self.packed.len()
    }

    /// The value of a column, if it has only one.
    pub(crate) fn only(&self, column: usize) -> Option<u32> {
        (self.bits[column] == 0).then_some(self.lowest[column])
    }

    /// No less than each value of a column.
    pub(crate) fn at_most(&self, column: usize) -> u32 {
        self.lowest[column].saturating_add(mask(self.bits[column].into()) as u32)
    }

    pub(crate) fn can_have(&self, column: usize, value: u32) -> bool {
        (self.lowest[column]..=self.at_most(column)).contains(&value)
    }

    pub(crate) fn row(&self, at: usize) -> Row<W> {
        self.read(at, std::array::from_fn(|column| column)).next()
    }

    pub(crate) fn rows(&self) -> impl Iterator<Item = Row<W>> + '_ {
        let mut reader = self.read(0, std::array::from_fn(|column| column));
        (0..self.len()).map(move |_| reader.next())
    }

    /// Reads these columns of the rows from `at` on.
    pub(crate) fn read<const N: usize>(&self, at: usize, columns: [usize; N]) -> Reader<'_, N> {
        Reader {
            packed: &self.packed,
            bit: at * self.row_bits(),
            row_bits: self.row_bits(),
            columns: columns.map(|column| Column {
                offset: self.offsets[column].into(),
                mask: mask(self.bits[column].into()) as u32,
                lowest: self.lowest[column],
            }),
        }
    }

    fn value(&self, bit: usize, column: usize) -> u32 {
        let word = load(&self.packed, bit + usize::from(self.offsets[column]));
        self.lowest[column] + (word & mask(self.bits[column].into())) as u32
    }

    /// How the row at `at` compares with `prefix`, as far as that goes.
    pub(crate) fn compare(&self, at: usize, prefix: &[u32]) -> Ordering {
        let bit = at * self.row_bits();
        let values = prefix.iter().enumerate();
        values
            .map(|(column, wanted)| self.value(bit, column).cmp(wanted))
            .find(|order| order.is_ne())
            .unwrap_or(Ordering::Equal)
    }

    /// How many rows are before `prefix`, or begin with it too if `after`.
    pub(crate) fn place(&self, prefix: &[u32], after: bool) -> usize {
        first_not(0, self.len(), |at| {
            let order = self.compare(at, prefix);
            order.is_lt() || (after && order.is_eq())
        })
    }

    /// How many rows begin with `prefix` before `at`, and how many from there on. All of them are next to it.
    pub(crate) fn around(&self, at: usize, prefix: &[u32]) -> (usize, usize) {
        let alike = |at: usize| self.compare(at, prefix).is_eq();
        (
            near_first_not(at, |back| alike(at - 1 - back)),
            near_first_not(self.len() - at, |on| alike(at + on)),
        )
    }

    /// The block with rows put in and taken out, if it stays a good size and the new rows fit in its columns.
    pub(crate) fn changed(&self, changes: &[Change<W>]) -> Option<Self> {
        let fits = |row: &Row<W>| {
            (0..W).all(|at| {
                let above = row[at].checked_sub(self.lowest[at]);
                above.is_some_and(|above| u64::from(above) <= mask(self.bits[at].into()))
            })
        };
        let put = changes.iter().filter(|change| change.1).count();
        let rows = self.len() + put - (changes.len() - put);
        if !(BLOCK / 4..=BLOCK).contains(&rows)
            || !changes.iter().all(|(row, put)| !put || fits(row))
        {
            return None;
        }
        let mut new = Self {
            rows: 0,
            packed: Box::default(),
            ..*self
        };
        new.reserve(rows);
        let mut from = 0;
        for (row, put) in changes {
            let at = self.place(row, false);
            new.extend(self, from..at);
            from = at;
            if *put {
                new.push(row);
            } else {
                from += 1;
            }
        }
        new.extend(self, from..self.len());
        Some(new)
    }

    /// Adds rows of a block with the same columns.
    fn extend(&mut self, other: &Self, rows: std::ops::Range<usize>) {
        let (start, end) = (rows.start * self.row_bits(), self.len() * self.row_bits());
        let count = rows.len() * self.row_bits();
        for done in (0..count).step_by(56) {
            let value = load(&other.packed, start + done) & mask((count - done).min(56));
            add(&mut self.packed, end + done, value);
        }
        self.rows += rows.len() as u16;
    }
}

/// Reads some columns of a block, row after row. The caller knows where the rows end.
#[derive(Clone, Debug)]
pub(crate) struct Reader<'a, const N: usize> {
    packed: &'a [u8],
    bit: usize,
    row_bits: usize,
    columns: [Column; N],
}

#[derive(Clone, Copy, Debug)]
struct Column {
    offset: u32,
    mask: u32,
    lowest: u32,
}

impl<const N: usize> Reader<'_, N> {
    #[inline]
    pub(crate) fn next(&mut self) -> Row<N> {
        let bit = self.bit;
        self.bit += self.row_bits;
        if self.row_bits <= 57 {
            let word = load(self.packed, bit);
            return self
                .columns
                .map(|column| column.value(word >> column.offset));
        }
        self.columns
            .map(|column| column.value(load(self.packed, bit + column.offset as usize)))
    }
}

impl Column {
    #[inline]
    fn value(self, word: u64) -> u32 {
        self.lowest + (word as u32 & self.mask)
    }
}

/// The first number from `low` up to `high` that is not `before` what is looked for.
pub(crate) fn first_not(mut low: usize, mut high: usize, before: impl Fn(usize) -> bool) -> usize {
    while low < high {
        let middle = low.midpoint(high);
        if before(middle) {
            low = middle + 1;
        } else {
            high = middle;
        }
    }
    low
}

/// The same from 0 on, for one that is probably low.
fn near_first_not(end: usize, before: impl Fn(usize) -> bool) -> usize {
    let (mut low, mut high, mut step) = (0, end, 1);
    while low + step <= end {
        if !before(low + step - 1) {
            high = low + step - 1;
            break;
        }
        low += step;
        step *= 2;
    }
    first_not(low, high, before)
}

const fn mask(bits: usize) -> u64 {
    (1 << bits) - 1
}

/// At least 57 bits, from this one on.
#[inline]
fn load(bytes: &[u8], bit: usize) -> u64 {
    let bytes = bytes[bit / 8..]
        .first_chunk()
        .expect("8 bytes follow the last row");
    u64::from_le_bytes(*bytes) >> (bit % 8)
}

/// Writes up to 57 bits where there are only zeros.
fn add(bytes: &mut [u8], bit: usize, value: u64) {
    let bytes = bytes[bit / 8..]
        .first_chunk_mut()
        .expect("8 bytes follow the last row");
    *bytes = (u64::from_le_bytes(*bytes) | value << (bit % 8)).to_le_bytes();
}
