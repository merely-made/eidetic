use std::cmp::Ordering;
use std::fmt;

use serde::{Deserialize, Serialize, Serializer};

use crate::{Error, FrameError, fold, hash_bytes, hash_value};

pub(crate) const MAGIC: [u8; 8] = *b"MEREWTN\0";
pub(crate) const VERSION: u16 = 1;

#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Entry {
    pub label: String,
    pub digest: u64,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, Deserialize)]
#[serde(try_from = "Vec<Entry>")]
pub struct Witness {
    entries: Vec<Entry>,
}

impl Witness {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn insert<T: Serialize + ?Sized>(
        &mut self,
        label: impl Into<String>,
        value: &T,
    ) -> Result<(), Error> {
        let label = label.into();
        let at = self.slot(&label)?;
        let digest = hash_value(value)?;
        self.entries.insert(at, Entry { label, digest });
        Ok(())
    }

    pub fn insert_bytes(&mut self, label: impl Into<String>, bytes: &[u8]) -> Result<(), Error> {
        let label = label.into();
        let at = self.slot(&label)?;
        self.entries.insert(
            at,
            Entry {
                label,
                digest: hash_bytes(bytes),
            },
        );
        Ok(())
    }

    pub fn entries(&self) -> &[Entry] {
        &self.entries
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn get(&self, label: &str) -> Option<u64> {
        self.find(label).ok().map(|i| self.entries[i].digest)
    }

    pub fn digest(&self) -> u64 {
        fold(self.entries.iter().map(|e| (e.label.as_str(), e.digest)))
    }

    pub fn to_framed(&self) -> Result<Vec<u8>, FrameError> {
        framing::frame(MAGIC, VERSION, self)
    }

    pub fn from_framed(bytes: &[u8]) -> Result<Self, FrameError> {
        framing::unframe(MAGIC, VERSION, bytes)
    }

    fn find(&self, label: &str) -> Result<usize, usize> {
        self.entries
            .binary_search_by(|e| natural_cmp(&e.label, label))
    }

    fn slot(&self, label: &str) -> Result<usize, Error> {
        if label.contains('\0') {
            return Err(Error::NulInLabel(label.to_owned()));
        }
        self.find(label)
            .err()
            .ok_or_else(|| Error::DuplicateLabel(label.to_owned()))
    }
}

impl Serialize for Witness {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        self.entries.serialize(serializer)
    }
}

impl TryFrom<Vec<Entry>> for Witness {
    type Error = Error;

    fn try_from(entries: Vec<Entry>) -> Result<Self, Error> {
        for (i, entry) in entries.iter().enumerate() {
            if entry.label.contains('\0') {
                return Err(Error::NulInLabel(entry.label.clone()));
            }
            if i > 0 && natural_cmp(&entries[i - 1].label, &entry.label) != Ordering::Less {
                return Err(Error::DuplicateLabel(entry.label.clone()));
            }
        }
        Ok(Self { entries })
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Divergence {
    pub label: String,
    pub left: Option<u64>,
    pub right: Option<u64>,
}

impl fmt::Display for Divergence {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let side = |d: Option<u64>| d.map_or_else(|| "absent".to_owned(), |d| format!("{d:016x}"));
        write!(
            f,
            "{}: {} vs {}",
            self.label,
            side(self.left),
            side(self.right)
        )
    }
}

pub fn first_divergence(left: &Witness, right: &Witness) -> Option<Divergence> {
    divergences(left, right).next()
}

pub fn divergences<'a>(
    left: &'a Witness,
    right: &'a Witness,
) -> impl Iterator<Item = Divergence> + 'a {
    let (mut l, mut r) = (
        left.entries.iter().peekable(),
        right.entries.iter().peekable(),
    );
    std::iter::from_fn(move || {
        loop {
            let found = match (l.peek(), r.peek()) {
                (None, None) => return None,
                (Some(a), None) => (a.label.clone(), Some(a.digest), None),
                (None, Some(b)) => (b.label.clone(), None, Some(b.digest)),
                (Some(a), Some(b)) => match natural_cmp(&a.label, &b.label) {
                    Ordering::Less => (a.label.clone(), Some(a.digest), None),
                    Ordering::Greater => (b.label.clone(), None, Some(b.digest)),
                    Ordering::Equal => {
                        let (a, b) = (l.next().unwrap(), r.next().unwrap());
                        if a.digest == b.digest {
                            continue;
                        }
                        return Some(Divergence {
                            label: a.label.clone(),
                            left: Some(a.digest),
                            right: Some(b.digest),
                        });
                    },
                },
            };
            match (found.1, found.2) {
                (Some(_), None) => drop(l.next()),
                _ => drop(r.next()),
            }
            return Some(Divergence {
                label: found.0,
                left: found.1,
                right: found.2,
            });
        }
    })
}

pub(crate) fn natural_cmp(a: &str, b: &str) -> Ordering {
    let (x, y) = (a.as_bytes(), b.as_bytes());
    let (mut i, mut j) = (0, 0);
    while i < x.len() && j < y.len() {
        let order = if x[i].is_ascii_digit() && y[j].is_ascii_digit() {
            let (si, sj) = (i, j);
            while i < x.len() && x[i].is_ascii_digit() {
                i += 1;
            }
            while j < y.len() && y[j].is_ascii_digit() {
                j += 1;
            }
            let (n, m) = (trim_zeros(&x[si..i]), trim_zeros(&y[sj..j]));
            n.len().cmp(&m.len()).then_with(|| n.cmp(m))
        } else {
            let order = x[i].cmp(&y[j]);
            i += 1;
            j += 1;
            order
        };
        if order != Ordering::Equal {
            return order;
        }
    }
    (x.len() - i).cmp(&(y.len() - j)).then_with(|| x.cmp(y))
}

fn trim_zeros(digits: &[u8]) -> &[u8] {
    let zeros = digits.iter().take_while(|&&c| c == b'0').count();
    &digits[zeros..]
}
