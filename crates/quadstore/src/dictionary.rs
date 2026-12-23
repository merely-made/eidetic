use std::hash::{BuildHasher, Hash, RandomState};

use super::{HashIndex, TermId};

/// Numbers terms from 1 on, each once.
#[derive(Clone, Debug)]
pub struct Dictionary<T: Hash + Eq> {
    terms: Vec<T>,
    ids: HashIndex,
    hasher: RandomState,
}

impl<T: Hash + Eq> Default for Dictionary<T> {
    fn default() -> Self {
        Self {
            terms: Vec::new(),
            ids: HashIndex::default(),
            hasher: RandomState::new(),
        }
    }
}

impl<T: Hash + Eq> Dictionary<T> {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    pub fn intern(&mut self, term: T) -> TermId {
        let hash = self.hasher.hash_one(&term);
        if let Some(id) = self.find(hash, &term) {
            return id;
        }
        let id = next_id(self.terms.len());
        self.terms.push(term);
        self.ids
            .insert(hash, id, |id| self.hasher.hash_one(&self.terms[at(id)]));
        id
    }

    #[must_use]
    pub fn lookup(&self, term: &T) -> Option<TermId> {
        self.find(self.hasher.hash_one(term), term)
    }

    fn find(&self, hash: u64, term: &T) -> Option<TermId> {
        self.ids.find(hash, |id| self.terms[at(id)] == *term)
    }

    #[must_use]
    pub fn get(&self, id: TermId) -> Option<&T> {
        self.terms.get(at(id))
    }

    /// # Panics
    ///
    /// If the id is not from here.
    #[must_use]
    pub fn resolve(&self, id: TermId) -> &T {
        self.get(id)
            .unwrap_or_else(|| panic!("term id {} was not minted here", id.as_u32()))
    }

    #[must_use]
    pub fn len(&self) -> usize {
        self.terms.len()
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.terms.is_empty()
    }
}

fn at(id: TermId) -> usize {
    id.as_u32() as usize - 1
}

/// The id after the first `count` ones.
///
/// # Panics
///
/// If there are none left, because the last one stands for the default graph.
#[must_use]
pub fn next_id(count: usize) -> TermId {
    u32::try_from(count + 1)
        .ok()
        .and_then(TermId::from_u32)
        .filter(|id| !id.is_default_graph())
        .expect("no more than u32::MAX - 1 terms")
}
