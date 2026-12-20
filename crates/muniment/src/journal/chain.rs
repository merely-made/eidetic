use serde::Serialize;

use crate::blob::Hash;
use crate::error::StoreError;

use super::digest::canonical_into;
use super::log::Journal;
use super::seq::Seq;

const DOMAIN: &str = "muniment journal prefix digest v2";

fn empty() -> Hash {
    Hash::from_bytes(*blake3::Hasher::new_derive_key(DOMAIN).finalize().as_bytes())
}

fn step(previous: &Hash, encoded: &[u8]) -> Hash {
    let mut hasher = blake3::Hasher::new_derive_key(DOMAIN);
    hasher.update(previous.as_bytes());
    hasher.update(&(encoded.len() as u64).to_le_bytes());
    hasher.update(encoded);
    Hash::from_bytes(*hasher.finalize().as_bytes())
}

impl<T: Serialize> Journal<T> {
    pub fn chain_digest(&self, len: usize) -> Result<Option<Hash>, StoreError> {
        let Some(prefix) = self.entries().get(..len) else {
            return Ok(None);
        };
        let mut digest = empty();
        let mut encoded = Vec::new();
        for entry in prefix {
            canonical_into(entry, &mut encoded)?;
            digest = step(&digest, &encoded);
        }
        Ok(Some(digest))
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DigestChain {
    digests: Vec<Hash>,
}

impl Default for DigestChain {
    fn default() -> Self {
        Self::new()
    }
}

impl DigestChain {
    pub fn new() -> Self {
        Self {
            digests: vec![empty()],
        }
    }

    pub fn of<T: Serialize>(journal: &Journal<T>) -> Result<Self, StoreError> {
        let mut chain = Self::new();
        chain.digests.reserve(journal.len());
        chain.catch_up(journal)?;
        Ok(chain)
    }

    pub fn push<T: ?Sized + Serialize>(&mut self, entry: &T) -> Result<Hash, StoreError> {
        let mut encoded = Vec::new();
        canonical_into(entry, &mut encoded)?;
        let next = step(&self.newest(), &encoded);
        self.digests.push(next);
        Ok(next)
    }

    pub fn catch_up<T: Serialize>(&mut self, journal: &Journal<T>) -> Result<Hash, StoreError> {
        if self.len() > journal.len() {
            return Err(StoreError::Corruption(format!(
                "a digest chain over {} entries cannot follow a journal of {}",
                self.len(),
                journal.len()
            )));
        }
        let mut encoded = Vec::new();
        for entry in journal.from(Seq(self.len() as u64)) {
            canonical_into(entry, &mut encoded)?;
            let next = step(&self.newest(), &encoded);
            self.digests.push(next);
        }
        Ok(self.newest())
    }

    pub fn at(&self, len: usize) -> Option<Hash> {
        self.digests.get(len).copied()
    }

    pub fn newest(&self) -> Hash {
        self.digests.last().copied().unwrap_or_else(empty)
    }

    pub fn len(&self) -> usize {
        self.digests.len() - 1
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

#[cfg(test)]
#[path = "chain_tests.rs"]
mod tests;
