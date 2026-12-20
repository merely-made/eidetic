mod trace;
mod witness;

pub use framing::FrameError;
pub use trace::{Trace, TraceDivergence, TraceError, first_trace_divergence};
pub use witness::{Divergence, Entry, Witness, divergences, first_divergence};

use std::fmt;

use serde::Serialize;

const OFFSET: u64 = 0xcbf2_9ce4_8422_2325;
const PRIME: u64 = 0x0000_0100_0000_01B3;

pub fn hash_bytes(bytes: &[u8]) -> u64 {
    let mut fnv = Fnv(OFFSET);
    fnv.write(bytes);
    fnv.0
}

pub fn hash_value<T: Serialize + ?Sized>(value: &T) -> Result<u64, Error> {
    postcard::serialize_with_flavor(value, Fnv(OFFSET)).map_err(|_| Error::Encode)
}

pub fn label<I, P>(kind: &str, parts: I) -> String
where
    I: IntoIterator<Item = P>,
    P: fmt::Display,
{
    let mut out = String::from(kind);
    for (i, part) in parts.into_iter().enumerate() {
        out.push(if i == 0 { ':' } else { '/' });
        out.push_str(&part.to_string());
    }
    out
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Error {
    Encode,
    DuplicateLabel(String),
    NulInLabel(String),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::Encode => f.write_str("value did not encode as postcard"),
            Error::DuplicateLabel(l) => write!(f, "duplicate label {l:?}"),
            Error::NulInLabel(l) => write!(f, "label {l:?} contains a NUL"),
        }
    }
}

impl std::error::Error for Error {}

struct Fnv(u64);

impl Fnv {
    fn write(&mut self, bytes: &[u8]) {
        for byte in bytes {
            self.0 ^= u64::from(*byte);
            self.0 = self.0.wrapping_mul(PRIME);
        }
    }
}

impl postcard::ser_flavors::Flavor for Fnv {
    type Output = u64;

    fn try_push(&mut self, data: u8) -> postcard::Result<()> {
        self.write(&[data]);
        Ok(())
    }

    fn try_extend(&mut self, data: &[u8]) -> postcard::Result<()> {
        self.write(data);
        Ok(())
    }

    fn finalize(self) -> postcard::Result<u64> {
        Ok(self.0)
    }
}

fn fold<'a>(entries: impl IntoIterator<Item = (&'a str, u64)>) -> u64 {
    let mut fnv = Fnv(OFFSET);
    for (label, digest) in entries {
        fnv.write(label.as_bytes());
        fnv.write(&[0]);
        fnv.write(&digest.to_le_bytes());
    }
    fnv.0
}
