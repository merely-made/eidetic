use std::cmp::Ordering;
use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Mark<H: Ord> {
    pub high: i64,
    pub holders: BTreeSet<H>,
}

impl<H: Ord> Mark<H> {
    fn new(high: i64, by: H) -> Self {
        Self {
            high,
            holders: BTreeSet::from([by]),
        }
    }
}

impl<H: Ord + Clone> Mark<H> {
    fn join(&mut self, other: &Mark<H>) {
        match other.high.cmp(&self.high) {
            Ordering::Greater => *self = other.clone(),
            Ordering::Equal => self.holders.extend(other.holders.iter().cloned()),
            Ordering::Less => {},
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Record<A: Ord, H: Ord> {
    marks: BTreeMap<A, Mark<H>>,
}

impl<A: Ord, H: Ord> Default for Record<A, H> {
    fn default() -> Self {
        Self {
            marks: BTreeMap::new(),
        }
    }
}

impl<A: Ord, H: Ord> Record<A, H> {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn standing(&self, axis: &A) -> Option<&Mark<H>> {
        self.marks.get(axis)
    }

    pub fn is_unprecedented(&self, axis: &A, value: i64) -> bool {
        self.standing(axis).is_none_or(|mark| value > mark.high)
    }

    pub fn untouched(&self, axis: &A) -> bool {
        self.standing(axis).is_none()
    }

    pub fn note(&mut self, axis: A, value: i64, holder: H) -> bool {
        let took = self.is_unprecedented(&axis, value);
        match self.marks.get_mut(&axis) {
            Some(mark) => match value.cmp(&mark.high) {
                Ordering::Greater => {
                    mark.high = value;
                    mark.holders.clear();
                    mark.holders.insert(holder);
                },
                Ordering::Equal => {
                    mark.holders.insert(holder);
                },
                Ordering::Less => {},
            },
            None => {
                self.marks.insert(axis, Mark::new(value, holder));
            },
        }
        took
    }

    pub fn axes(&self) -> impl Iterator<Item = &A> {
        self.marks.keys()
    }

    pub fn filled(&self) -> usize {
        self.marks.len()
    }
}

impl<A: Ord + Clone, H: Ord + Clone> Record<A, H> {
    pub fn merge(&mut self, other: &Record<A, H>) {
        for (axis, mark) in &other.marks {
            match self.marks.get_mut(axis) {
                Some(mine) => mine.join(mark),
                None => {
                    self.marks.insert(axis.clone(), mark.clone());
                },
            }
        }
    }
}

#[cfg(test)]
#[path = "record_tests.rs"]
mod tests;
