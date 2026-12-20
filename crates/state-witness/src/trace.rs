use std::cmp::Ordering;
use std::fmt;

use serde::{Deserialize, Serialize, Serializer};

use crate::{Divergence, FrameError, Witness, first_divergence};

pub(crate) const MAGIC: [u8; 8] = *b"MERETRC\0";
pub(crate) const VERSION: u16 = 1;

#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, Deserialize)]
#[serde(try_from = "Vec<(u64, Witness)>")]
pub struct Trace {
    ticks: Vec<(u64, Witness)>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TraceError {
    TickNotIncreasing { last: u64, tick: u64 },
}

impl fmt::Display for TraceError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            TraceError::TickNotIncreasing { last, tick } => {
                write!(f, "tick {tick} does not follow tick {last}")
            },
        }
    }
}

impl std::error::Error for TraceError {}

impl Trace {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn push(&mut self, tick: u64, witness: Witness) -> Result<(), TraceError> {
        if let Some(&(last, _)) = self.ticks.last()
            && tick <= last
        {
            return Err(TraceError::TickNotIncreasing { last, tick });
        }
        self.ticks.push((tick, witness));
        Ok(())
    }

    pub fn ticks(&self) -> &[(u64, Witness)] {
        &self.ticks
    }

    pub fn get(&self, tick: u64) -> Option<&Witness> {
        self.ticks
            .binary_search_by_key(&tick, |(t, _)| *t)
            .ok()
            .map(|i| &self.ticks[i].1)
    }

    pub fn len(&self) -> usize {
        self.ticks.len()
    }

    pub fn is_empty(&self) -> bool {
        self.ticks.is_empty()
    }

    pub fn to_framed(&self) -> Result<Vec<u8>, FrameError> {
        framing::frame(MAGIC, VERSION, self)
    }

    pub fn from_framed(bytes: &[u8]) -> Result<Self, FrameError> {
        framing::unframe(MAGIC, VERSION, bytes)
    }
}

impl Serialize for Trace {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        self.ticks.serialize(serializer)
    }
}

impl TryFrom<Vec<(u64, Witness)>> for Trace {
    type Error = TraceError;

    fn try_from(ticks: Vec<(u64, Witness)>) -> Result<Self, TraceError> {
        let mut trace = Trace::new();
        for (tick, witness) in ticks {
            trace.push(tick, witness)?;
        }
        Ok(trace)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TraceDivergence {
    pub tick: u64,
    pub divergence: Option<Divergence>,
}

impl fmt::Display for TraceDivergence {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.divergence {
            Some(d) => write!(f, "tick {}: {d}", self.tick),
            None => write!(f, "tick {}: on one side only", self.tick),
        }
    }
}

pub fn first_trace_divergence(left: &Trace, right: &Trace) -> Option<TraceDivergence> {
    let (mut l, mut r) = (left.ticks.iter().peekable(), right.ticks.iter().peekable());
    loop {
        let tick = match (l.peek(), r.peek()) {
            (None, None) => return None,
            (Some((t, _)), None) | (None, Some((t, _))) => *t,
            (Some((a, wa)), Some((b, wb))) => match a.cmp(b) {
                Ordering::Equal => {
                    if let Some(d) = first_divergence(wa, wb) {
                        return Some(TraceDivergence {
                            tick: *a,
                            divergence: Some(d),
                        });
                    }
                    l.next();
                    r.next();
                    continue;
                },
                Ordering::Less => *a,
                Ordering::Greater => *b,
            },
        };
        return Some(TraceDivergence {
            tick,
            divergence: None,
        });
    }
}
