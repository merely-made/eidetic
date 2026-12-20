use std::collections::HashMap;
use std::hash::Hash;

use super::TermId;

#[derive(Clone, Debug)]
pub struct Dictionary<T: Hash + Eq + Clone> {
    terms: Vec<T>,
    ids: HashMap<T, TermId>,
}

impl<T: Hash + Eq + Clone> Default for Dictionary<T> {
    fn default() -> Self {
        Self::new()
    }
}

impl<T: Hash + Eq + Clone> Dictionary<T> {
    #[must_use]
    pub fn new() -> Self {
        Dictionary {
            terms: Vec::new(),
            ids: HashMap::new(),
        }
    }

    #[must_use]
    pub fn with_capacity(capacity: usize) -> Self {
        Dictionary {
            terms: Vec::with_capacity(capacity),
            ids: HashMap::with_capacity(capacity),
        }
    }

    pub fn intern(&mut self, term: T) -> TermId {
        if let Some(&id) = self.ids.get(&term) {
            return id;
        }
        let raw = u32::try_from(self.terms.len() + 1)
            .ok()
            .filter(|&raw| raw < u32::MAX)
            .expect("dictionary full: u32::MAX - 1 terms");
        let id = TermId::from_u32(raw).expect("raw id is at least 1");
        self.terms.push(term.clone());
        self.ids.insert(term, id);
        id
    }

    #[must_use]
    pub fn lookup(&self, term: &T) -> Option<TermId> {
        self.ids.get(term).copied()
    }

    #[must_use]
    pub fn get(&self, id: TermId) -> Option<&T> {
        self.terms.get(id.as_u32() as usize - 1)
    }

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
