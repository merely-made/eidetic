use std::fmt;
use std::sync::{Arc, OnceLock};

use serde::ser::SerializeSeq;
use serde::{Deserialize, Deserializer, Serialize, Serializer};

type Join<T> = fn(&[T], &[T]) -> Vec<T>;

/// Entries whose clones share what they had in common and own only what each
/// appended afterwards.
pub(super) struct Held<T> {
    shared: Arc<Vec<T>>,
    own: Vec<T>,
    whole: OnceLock<Vec<T>>,
    join: OnceLock<Join<T>>,
}

impl<T> Default for Held<T> {
    fn default() -> Self {
        Self::from(Vec::new())
    }
}

impl<T> From<Vec<T>> for Held<T> {
    fn from(entries: Vec<T>) -> Self {
        Self {
            shared: Arc::new(entries),
            own: Vec::new(),
            whole: OnceLock::new(),
            join: OnceLock::new(),
        }
    }
}

impl<T: Clone> Clone for Held<T> {
    fn clone(&self) -> Self {
        let join: &Join<T> = self
            .join
            .get_or_init(|| |shared, own| [shared, own].concat());
        Self {
            shared: self.shared.clone(),
            own: self.own.clone(),
            whole: OnceLock::new(),
            join: OnceLock::from(*join),
        }
    }
}

impl<T: PartialEq> PartialEq for Held<T> {
    fn eq(&self, other: &Self) -> bool {
        self.len() == other.len() && self.iter().eq(other.iter())
    }
}

impl<T: Eq> Eq for Held<T> {}

impl<T: fmt::Debug> fmt::Debug for Held<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_list().entries(self.iter()).finish()
    }
}

impl<T: Serialize> Serialize for Held<T> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut entries = serializer.serialize_seq(Some(self.len()))?;
        for entry in self.iter() {
            entries.serialize_element(entry)?;
        }
        entries.end()
    }
}

impl<'de, T: Deserialize<'de>> Deserialize<'de> for Held<T> {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        Vec::deserialize(deserializer).map(Self::from)
    }
}

impl<T> Held<T> {
    pub fn len(&self) -> usize {
        self.shared.len() + self.own.len()
    }

    pub fn push(&mut self, entry: T) {
        self.settle();
        match Arc::get_mut(&mut self.shared) {
            Some(shared) => shared.push(entry),
            None => self.own.push(entry),
        }
        self.whole.take();
    }

    pub fn settle(&mut self) {
        if self.own.is_empty() {
            return;
        }
        if let Some(shared) = Arc::get_mut(&mut self.shared) {
            shared.append(&mut self.own);
            self.whole.take();
        }
    }

    pub fn get(&self, index: usize) -> Option<&T> {
        match index.checked_sub(self.shared.len()) {
            Some(index) => self.own.get(index),
            None => self.shared.get(index),
        }
    }

    pub fn iter(&self) -> impl Iterator<Item = &T> {
        self.shared.iter().chain(&self.own)
    }

    pub fn iter_from(&self, start: usize) -> impl Iterator<Item = &T> {
        self.runs(start, self.len()).into_iter().flatten()
    }

    pub fn runs(&self, start: usize, end: usize) -> [&[T]; 2] {
        let end = end.min(self.len());
        let start = start.min(end);
        let shared = self.shared.len();
        [
            &self.shared[start.min(shared)..end.min(shared)],
            &self.own[start.max(shared) - shared..end.max(shared) - shared],
        ]
    }

    pub fn range(&self, start: usize, end: usize) -> &[T] {
        let end = end.min(self.len());
        let start = start.min(end);
        let shared = self.shared.len();
        if end <= shared {
            &self.shared[start..end]
        } else if start >= shared {
            &self.own[start - shared..end - shared]
        } else {
            &self.whole()[start..end]
        }
    }

    pub fn whole(&self) -> &[T] {
        if self.own.is_empty() {
            return &self.shared;
        }
        self.whole.get_or_init(|| {
            let join = self.join.get().expect("only cloned entries are shared");
            join(&self.shared, &self.own)
        })
    }
}

#[cfg(test)]
#[path = "held_tests.rs"]
mod tests;
