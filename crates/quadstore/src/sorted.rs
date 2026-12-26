//! Rows of numbers in order, in small packed blocks.

mod many;

use std::cmp::Ordering;
use std::mem::size_of;
use std::ops::Range;
use std::sync::Arc;

use crate::block::{BLOCK, Block, Change, Row};
use crate::sorting::{Stop, each};

/// The most blocks in a group.
const GROUP: usize = 64;

/// Rows in order, each once.
///
/// A copy shares its blocks with the original, and a change writes only the blocks that it falls in.
#[derive(Clone, Debug)]
pub(crate) struct Sorted<const W: usize> {
    /// The first row of each group.
    firsts: Vec<Row<W>>,
    /// How many rows there are up to the end of each group.
    ends: Vec<usize>,
    groups: Vec<Arc<Group<W>>>,
}

#[derive(Clone, Debug)]
struct Group<const W: usize> {
    firsts: Vec<Row<W>>,
    ends: Vec<usize>,
    blocks: Vec<Arc<Block<W>>>,
}

/// Where rows that begin alike are.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Span {
    group: usize,
    block: usize,
    row: usize,
    /// How many there are.
    pub rows: usize,
}

impl<const W: usize> Default for Sorted<W> {
    fn default() -> Self {
        Self {
            firsts: Vec::new(),
            ends: Vec::new(),
            groups: Vec::new(),
        }
    }
}

impl<const W: usize> Sorted<W> {
    /// `row` gives the rows from 0 to `len`, in order and each once.
    pub(crate) fn new(len: usize, row: impl Fn(usize) -> Row<W> + Sync) -> Self {
        Self::new_unless(len, row, &|| false).expect("nothing stops it")
    }

    pub(crate) fn new_unless(
        len: usize,
        row: impl Fn(usize) -> Row<W> + Sync,
        stop: Stop<'_>,
    ) -> Option<Self> {
        let groups = (0..len).step_by(GROUP * BLOCK).collect();
        let groups = each(groups, |start: usize| {
            let end = len.min(start + GROUP * BLOCK);
            let blocks = (start..end).step_by(BLOCK).map(|start| {
                let rows: Vec<Row<W>> = (start..end.min(start + BLOCK)).map(&row).collect();
                (rows[0], Arc::new(Block::pack(&rows)))
            });
            (!stop()).then(|| Arc::new(Group::new(blocks)))
        })?;
        let mut ends: Vec<_> = groups.iter().map(|group| group.len()).collect();
        sizes_to_ends(&mut ends, 0);
        Some(Self {
            firsts: groups.iter().map(|group| group.firsts[0]).collect(),
            ends,
            groups,
        })
    }

    pub(crate) fn len(&self) -> usize {
        self.ends.last().copied().unwrap_or(0)
    }

    pub(crate) fn memory_bytes(&self) -> usize {
        let group = |group: &Arc<Group<W>>| {
            let blocks = group
                .blocks
                .iter()
                .map(|block| 2 * size_of::<usize>() + block.memory_bytes());
            2 * size_of::<usize>()
                + size_of::<Group<W>>()
                + group.firsts.capacity() * size_of::<Row<W>>()
                + group.ends.capacity() * size_of::<usize>()
                + group.blocks.capacity() * size_of::<usize>()
                + blocks.sum::<usize>()
        };
        self.firsts.capacity() * size_of::<Row<W>>()
            + (self.ends.capacity() + self.groups.capacity()) * size_of::<usize>()
            + self.groups.iter().map(group).sum::<usize>()
    }

    /// The rows that begin with `prefix`.
    pub(crate) fn span(&self, prefix: &[u32]) -> Span {
        let (group, block, row, start) = self.place(prefix, false);
        let mut rows = self.len();
        if !prefix.is_empty() && rows != 0 {
            // Most often they end in the block that they begin in.
            let block = &self.groups[group].blocks[block];
            rows = block.around(row, prefix).1;
            if row + rows == block.len() {
                rows = self.place(prefix, true).3 - start;
            }
        }
        Span {
            group,
            block,
            row,
            rows,
        }
    }

    pub(crate) fn contains(&self, row: &Row<W>) -> bool {
        self.span(row).rows != 0
    }

    /// Where the first row is that is not before `prefix`, or that is `after` all rows that begin with it. The
    /// last number counts the rows before it.
    fn place(&self, prefix: &[u32], after: bool) -> (usize, usize, usize, usize) {
        let before = |row: &Row<W>| match row[..prefix.len()].cmp(prefix) {
            Ordering::Less => true,
            Ordering::Equal => after,
            Ordering::Greater => false,
        };
        let Some(at) = self.firsts.partition_point(before).checked_sub(1) else {
            return (0, 0, 0, 0);
        };
        let group = &self.groups[at];
        let block = group.firsts.partition_point(before) - 1;
        let row = group.blocks[block].place(prefix, after);
        let earlier = start(&self.ends, at) + start(&group.ends, block);
        (at, block, row, earlier + row)
    }

    /// One of the rows of a span, by how many of them are before it, and how many rows begin with the same
    /// `width` numbers.
    pub(crate) fn row(&self, span: Span, nth: usize, width: usize) -> (Row<W>, usize) {
        let before = |ends: &[usize], at: usize| ends.partition_point(|&end| end <= at);
        let at = start(&self.ends, span.group)
            + start(&self.groups[span.group].ends, span.block)
            + span.row
            + nth;
        let group = before(&self.ends, at);
        let at = at - start(&self.ends, group);
        let group = &self.groups[group];
        let block = before(&group.ends, at);
        let at = at - start(&group.ends, block);
        let block = &group.blocks[block];
        let row = block.row(at);
        let prefix = &row[..width];
        let (earlier, later) = block.around(at, prefix);
        let rows = if earlier == at || at + later == block.len() {
            self.span(prefix).rows
        } else {
            earlier + later
        };
        (row, rows)
    }

    pub(crate) fn rows(&self, span: Span) -> impl Iterator<Item = Row<W>> + '_ {
        self.runs(span).flat_map(|(block, rows)| {
            let mut reader = block.read(rows.start, std::array::from_fn(|column| column));
            rows.map(move |_| reader.next())
        })
    }

    pub(crate) fn runs(&self, span: Span) -> Runs<'_, W> {
        let mut runs = Runs {
            groups: self.groups.get(span.group..).unwrap_or_default(),
            blocks: &[],
            row: span.row,
            left: span.rows,
        };
        if let Some((group, groups)) = runs.groups.split_first() {
            (runs.blocks, runs.groups) = (&group.blocks[span.block..], groups);
        }
        runs
    }

    /// Puts rows in and takes rows out. `changes` is in order and names a row once; `true` puts it in. Rows to
    /// put in must be missing, and rows to take out must be there.
    pub(crate) fn change(&mut self, changes: &[Change<W>]) {
        if self.groups.is_empty() {
            let rows: Vec<Row<W>> = changes
                .iter()
                .filter(|change| change.1)
                .map(|c| c.0)
                .collect();
            *self = Self::new(rows.len(), |at| rows[at]);
            return;
        }
        let Some((first, _)) = changes.first() else {
            return;
        };
        let changed = part_of(&self.firsts, first);
        ends_to_sizes(&mut self.ends, changed);
        let mut left = changes;
        while let Some((last, _)) = left.last() {
            let at = part_of(&self.firsts, last);
            let mine;
            (left, mine) = split_before(left, (at > 0).then(|| &self.firsts[at]));
            let group = Arc::make_mut(&mut self.groups[at]);
            group.change(mine);
            if group.blocks.is_empty() {
                self.groups.remove(at);
                self.firsts.remove(at);
                self.ends.remove(at);
                continue;
            }
            self.firsts[at] = group.firsts[0];
            self.ends[at] = group.len();
            let next = self
                .groups
                .get(at + 1)
                .map_or(GROUP, |next| next.blocks.len());
            let blocks = self.groups[at].blocks.len();
            if blocks > GROUP {
                let parts = self.groups[at].split();
                self.firsts
                    .splice(at..=at, parts.iter().map(|part| part.firsts[0]));
                self.ends.splice(at..=at, parts.iter().map(Group::len));
                self.groups.splice(at..=at, parts.into_iter().map(Arc::new));
            } else if blocks + next <= GROUP / 2 {
                let next = self.groups.remove(at + 1);
                self.firsts.remove(at + 1);
                self.ends[at] += self.ends.remove(at + 1);
                Arc::make_mut(&mut self.groups[at]).append(&next);
            }
        }
        sizes_to_ends(&mut self.ends, changed);
    }

    /// Everything that has to be so whatever the rows are.
    #[cfg(test)]
    pub(crate) fn check(&self) {
        let mut end = 0;
        assert_eq!(self.groups.len(), self.firsts.len());
        assert_eq!(self.groups.len(), self.ends.len());
        for (at, group) in self.groups.iter().enumerate() {
            assert!(
                (1..=GROUP).contains(&group.blocks.len()),
                "{} blocks",
                group.blocks.len()
            );
            assert_eq!(group.blocks.len(), group.firsts.len());
            assert_eq!(group.blocks.len(), group.ends.len());
            assert_eq!(self.firsts[at], group.firsts[0]);
            let mut rows = 0;
            for (at, block) in group.blocks.iter().enumerate() {
                assert!((1..=BLOCK).contains(&block.len()), "{} rows", block.len());
                assert_eq!(block.row(0), group.firsts[at]);
                rows += block.len();
                assert_eq!(group.ends[at], rows);
            }
            end += rows;
            assert_eq!(self.ends[at], end);
        }
        let blocks: usize = self.groups.iter().map(|group| group.blocks.len()).sum();
        assert!(
            blocks <= 1 + self.groups.len() + self.len() / (BLOCK / 8),
            "{blocks} blocks"
        );
        assert!(
            self.groups.len() <= 1 + blocks / (GROUP / 4),
            "{} groups",
            self.groups.len()
        );
    }
}

/// The last part whose first row is not after `row`, or the first part.
fn part_of<const W: usize>(firsts: &[Row<W>], row: &Row<W>) -> usize {
    firsts.partition_point(|first| first <= row).max(1) - 1
}

/// From one part on, how many rows each has and no longer how many there are up to its end.
fn ends_to_sizes(ends: &mut [usize], from: usize) {
    for at in (from.max(1)..ends.len()).rev() {
        ends[at] -= ends[at - 1];
    }
}

fn sizes_to_ends(ends: &mut [usize], from: usize) {
    for at in from.max(1)..ends.len() {
        ends[at] += ends[at - 1];
    }
}

fn start(ends: &[usize], at: usize) -> usize {
    at.checked_sub(1).map_or(0, |at| ends[at])
}

/// Splits changes into those before a row and the others.
fn split_before<'a, const W: usize>(
    changes: &'a [Change<W>],
    row: Option<&Row<W>>,
) -> (&'a [Change<W>], &'a [Change<W>]) {
    changes.split_at(row.map_or(0, |row| changes.partition_point(|change| change.0 < *row)))
}

impl<const W: usize> Group<W> {
    fn new(blocks: impl Iterator<Item = (Row<W>, Arc<Block<W>>)>) -> Self {
        let (firsts, blocks): (_, Vec<Arc<Block<W>>>) = blocks.unzip();
        let mut ends: Vec<_> = blocks.iter().map(|block| block.len()).collect();
        sizes_to_ends(&mut ends, 0);
        Self {
            firsts,
            ends,
            blocks,
        }
    }

    fn len(&self) -> usize {
        self.ends.last().copied().unwrap_or(0)
    }

    fn append(&mut self, next: &Self) {
        let rows = self.len();
        self.firsts.extend_from_slice(&next.firsts);
        self.ends.extend(next.ends.iter().map(|end| rows + end));
        self.blocks.extend_from_slice(&next.blocks);
    }

    fn split(&self) -> Vec<Self> {
        let size = self
            .blocks
            .len()
            .div_ceil(self.blocks.len().div_ceil(GROUP));
        let blocks = self.firsts.iter().copied().zip(self.blocks.iter().cloned());
        let blocks: Vec<_> = blocks.collect();
        blocks
            .chunks(size)
            .map(|blocks| Self::new(blocks.iter().cloned()))
            .collect()
    }

    fn change(&mut self, changes: &[Change<W>]) {
        // A block can join the one before it.
        let changed = part_of(&self.firsts, &changes[0].0).saturating_sub(1);
        ends_to_sizes(&mut self.ends, changed);
        let mut left = changes;
        while let Some((last, _)) = left.last() {
            let at = part_of(&self.firsts, last);
            let mine;
            (left, mine) = split_before(left, (at > 0).then(|| &self.firsts[at]));
            if let Some(block) = self.blocks[at].changed(mine) {
                self.ends[at] = block.len();
                (self.firsts[at], self.blocks[at]) = (block.row(0), Arc::new(block));
                continue;
            }
            let mut rows = merged(&self.blocks[at], mine);
            let mut replaced = at..at + 1;
            // A small block joins the one after it, or the one before it.
            if (1..BLOCK / 4).contains(&rows.len()) {
                if let Some(next) = self.blocks.get(at + 1) {
                    rows.extend(next.rows());
                    replaced.end += 1;
                } else if at > 0
                    && left
                        .last()
                        .is_none_or(|(row, _)| *row < self.firsts[at - 1])
                {
                    rows.splice(0..0, self.blocks[at - 1].rows());
                    replaced.start -= 1;
                }
            }
            let count = rows.len().div_ceil(BLOCK).max(1);
            let parts = rows.chunks(rows.len().div_ceil(count).max(1));
            self.firsts
                .splice(replaced.clone(), parts.clone().map(|rows| rows[0]));
            self.ends
                .splice(replaced.clone(), parts.clone().map(<[_]>::len));
            self.blocks
                .splice(replaced, parts.map(|rows| Arc::new(Block::pack(rows))));
        }
        sizes_to_ends(&mut self.ends, changed);
    }
}

fn merged<const W: usize>(block: &Block<W>, changes: &[Change<W>]) -> Vec<Row<W>> {
    let mut rows = Vec::with_capacity(block.len() + changes.len());
    let mut old = block.rows().peekable();
    for (row, put) in changes {
        rows.extend(std::iter::from_fn(|| old.next_if(|old| old < row)));
        if *put {
            rows.push(*row);
        }
        let known = old.next_if_eq(row).is_some();
        debug_assert_ne!(known, *put, "a change that changes nothing");
    }
    rows.extend(old);
    rows
}

/// The blocks of a span one after another, each with those of its rows that belong to it.
#[derive(Clone, Debug)]
pub(crate) struct Runs<'a, const W: usize> {
    groups: &'a [Arc<Group<W>>],
    blocks: &'a [Arc<Block<W>>],
    /// Where it begins in the next block.
    row: usize,
    left: usize,
}

impl<'a, const W: usize> Iterator for Runs<'a, W> {
    type Item = (&'a Block<W>, Range<usize>);

    fn next(&mut self) -> Option<Self::Item> {
        while self.left != 0 {
            let Some((block, blocks)) = self.blocks.split_first() else {
                let (group, groups) = self.groups.split_first()?;
                (self.blocks, self.groups) = (&group.blocks, groups);
                continue;
            };
            self.blocks = blocks;
            let start = std::mem::take(&mut self.row);
            let rows = start..block.len().min(start + self.left);
            self.left -= rows.len();
            if !rows.is_empty() {
                return Some((block, rows));
            }
        }
        None
    }
}
