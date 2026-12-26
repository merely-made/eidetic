//! What is done with many rows at once, on every core.

use std::ops::Range;
use std::sync::Arc;

use super::{GROUP, Group, Sorted, Span, sizes_to_ends, start};
use crate::block::{BLOCK, Block, Change, Row, first_not};
use crate::sorting::each;

/// So many changes in one group are worth writing it anew.
const MANY: usize = GROUP * BLOCK / 4;

/// What becomes a part of the new rows without a look at the others.
enum Piece<'a, const W: usize> {
    Group(&'a Arc<Group<W>>, Range<usize>),
    Rows(Span, Range<usize>),
}

impl<const W: usize> Sorted<W> {
    /// Does what `change` does, for changes that are given by their number from 0 to `len`.
    pub(crate) fn change_many(&mut self, len: usize, change: impl Fn(usize) -> Change<W> + Sync) {
        if self.groups.is_empty() {
            *self = Self::new(len, |at| change(at).0);
            return;
        }
        let mut pieces = Vec::with_capacity(self.groups.len());
        let mut from = 0;
        for (at, group) in self.groups.iter().enumerate() {
            let to = self.firsts.get(at + 1).map_or(len, |next| {
                first_not(from, len, |nth| change(nth).0 < *next)
            });
            if to - from < MANY {
                pieces.push(Piece::Group(group, from..to));
            } else {
                self.cut(at, from..to, &change, &mut pieces);
            }
            from = to;
        }
        let groups = each(pieces, |piece| {
            Some(match piece {
                Piece::Group(group, changes) if changes.is_empty() => vec![Arc::clone(group)],
                Piece::Group(group, changes) => {
                    let mut group = Group::clone(group);
                    group.change(&changes.map(&change).collect::<Vec<_>>());
                    match group.blocks.len() {
                        0 => Vec::new(),
                        1..=GROUP => vec![Arc::new(group)],
                        _ => group.split().into_iter().map(Arc::new).collect(),
                    }
                }
                Piece::Rows(old, changes) => {
                    let mut rows = Vec::with_capacity(old.rows + changes.len());
                    let mut old = self.rows(old).peekable();
                    for (row, put) in changes.map(&change) {
                        rows.extend(std::iter::from_fn(|| old.next_if(|old| *old < row)));
                        rows.extend(put.then_some(row));
                        let known = old.next_if_eq(&row).is_some();
                        debug_assert_ne!(known, put, "a change that changes nothing");
                    }
                    rows.extend(old);
                    pack(&rows)
                }
            })
        });
        *self = Self::of(groups.expect("nothing stops it"));
    }

    /// Cuts a group where it gets very many rows, since they can all fall between two old ones.
    fn cut<'a>(
        &self,
        group: usize,
        changes: Range<usize>,
        change: impl Fn(usize) -> Change<W>,
        pieces: &mut Vec<Piece<'a, W>>,
    ) {
        let mut place = (group, 0, 0, start(&self.ends, group));
        let mut starts = changes.clone().step_by(MANY).skip(1);
        let mut from = changes.start;
        while from < changes.end {
            let to = starts.next().unwrap_or(changes.end);
            let next = if to == changes.end {
                (0, 0, 0, self.ends[group])
            } else {
                self.place(&change(to).0, false)
            };
            let (group, block, row, before) = place;
            let old = Span {
                group,
                block,
                row,
                rows: next.3 - before,
            };
            pieces.push(Piece::Rows(old, from..to));
            (from, place) = (to, next);
        }
    }

    /// Takes out the rows that have `value` in a column.
    pub(crate) fn take_out(&mut self, column: usize, value: u32) {
        let groups = each(self.groups.iter().collect(), |group: &Arc<Group<W>>| {
            if !group
                .blocks
                .iter()
                .any(|block| block.can_have(column, value))
            {
                return Some(vec![Arc::clone(group)]);
            }
            let rows = group.blocks.iter().flat_map(|block| block.rows());
            let rows: Vec<_> = rows.filter(|row| row[column] != value).collect();
            Some(pack(&rows))
        });
        *self = Self::of(groups.expect("nothing stops it"));
    }

    /// Joins small groups that are next to each other.
    fn of(groups: Vec<Vec<Arc<Group<W>>>>) -> Self {
        let mut sorted = Self::default();
        for group in groups.into_iter().flatten() {
            if let Some(last) = sorted.groups.last_mut()
                && last.blocks.len() + group.blocks.len() <= GROUP / 2
            {
                Arc::make_mut(last).append(&group);
            } else {
                sorted.firsts.push(group.firsts[0]);
                sorted.groups.push(group);
            }
        }
        sorted.ends = sorted.groups.iter().map(|group| group.len()).collect();
        sizes_to_ends(&mut sorted.ends, 0);
        sorted
    }

    pub(crate) fn finder(&self) -> Finder<'_, W> {
        Finder {
            sorted: self,
            group: 0,
            block: 0,
        }
    }
}

/// Groups of these rows.
fn pack<const W: usize>(rows: &[Row<W>]) -> Vec<Arc<Group<W>>> {
    let even = |length: usize, most: usize| length.div_ceil(length.div_ceil(most).max(1)).max(1);
    let block = |rows: &[Row<W>]| (rows[0], Arc::new(Block::pack(rows)));
    let blocks: Vec<_> = rows.chunks(even(rows.len(), BLOCK)).map(block).collect();
    let groups = blocks.chunks(even(blocks.len(), GROUP));
    groups
        .map(|blocks| Arc::new(Group::new(blocks.iter().cloned())))
        .collect()
}

/// Looks rows up, faster if each is near the one before it.
pub(crate) struct Finder<'a, const W: usize> {
    sorted: &'a Sorted<W>,
    /// Where the last one was looked for.
    group: usize,
    block: usize,
}

impl<const W: usize> Finder<'_, W> {
    /// The first row that begins with `prefix`.
    pub(crate) fn first(&mut self, prefix: &[u32]) -> Option<Row<W>> {
        let before = |row: &Row<W>| row[..prefix.len()] < *prefix;
        let is_here = |finder: &Self| {
            let group = finder.sorted.groups.get(finder.group)?;
            let here = before(group.firsts.get(finder.block)?);
            Some(here && finder.next().is_none_or(|next| !before(next)))
        };
        if !is_here(self)? {
            (self.group, self.block, ..) = self.sorted.place(prefix, false);
        }
        let block = &self.sorted.groups[self.group].blocks[self.block];
        let at = block.place(prefix, false);
        let row = if at < block.len() {
            block.row(at)
        } else {
            *self.next()?
        };
        row.starts_with(prefix).then_some(row)
    }

    /// The first row of the next block.
    fn next(&self) -> Option<&Row<W>> {
        let here = &self.sorted.groups[self.group].firsts;
        let next = here.get(self.block + 1);
        next.or_else(|| self.sorted.firsts.get(self.group + 1))
    }
}
