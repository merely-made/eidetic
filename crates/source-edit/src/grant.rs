//! One-shot text capability. The host retains source coordinates and stamps.
//! Only the invocation number and the borrowed windows cross to the guest.
use crate::{EditError, Proposal, SourceSnapshot, TextEdit, parts::Transfer};
use std::{
    ops::Range,
    sync::atomic::{AtomicU64, Ordering},
};

static NEXT: AtomicU64 = AtomicU64::new(1);

#[derive(Debug)]
pub enum Access {
    Selected(Vec<Range<usize>>),
    WholeDocument,
}

#[derive(Clone, Copy, Debug)]
pub struct Limits {
    pub windows: usize,
    pub read_bytes: usize,
    pub operations: usize,
    pub write_bytes: usize,
}

#[derive(Clone, Copy, Debug)]
pub struct Span {
    pub window: u32,
    pub start: u64,
    pub end: u64,
}

#[derive(Debug)]
pub enum Operation {
    Replace(Span, String),
    Move(Span, u32, u64),
    Copy(Span, u32, u64),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Denied {
    Outside,
    Budget,
    Expired,
    Edit(EditError),
}

pub struct Grant {
    id: u64,
    snapshot: SourceSnapshot,
    windows: Vec<Range<usize>>,
    limits: Limits,
}

impl Grant {
    /// Only call after admitting this tool to the specified view.
    ///
    /// # Errors
    /// Refuses invalid, overlapping or over-budget windows.
    pub fn open(snapshot: SourceSnapshot, access: Access, limits: Limits) -> Result<Self, Denied> {
        let windows = match access {
            Access::WholeDocument => std::iter::once(0..snapshot.source().len()).collect(),
            Access::Selected(windows) => windows,
        };
        if windows.is_empty()
            || windows.len() > limits.windows
            || u32::try_from(windows.len()).is_err()
        {
            return Err(Denied::Budget);
        }
        let mut left = limits.read_bytes;
        let mut previous = None;
        for window in &windows {
            let slice = snapshot
                .source()
                .get(window.clone())
                .ok_or(Denied::Outside)?;
            if previous.is_some_and(|end| window.start < end) {
                return Err(Denied::Outside);
            }
            previous = Some(window.end);
            left = left.checked_sub(slice.len()).ok_or(Denied::Budget)?;
        }
        let id = NEXT
            .try_update(Ordering::Relaxed, Ordering::Relaxed, |n| n.checked_add(1))
            .map_err(|_| Denied::Expired)?;
        Ok(Self {
            id,
            snapshot,
            windows,
            limits,
        })
    }

    pub fn invocation(&self) -> u64 {
        self.id
    }

    pub fn windows(&self) -> impl ExactSizeIterator<Item = &str> {
        self.windows
            .iter()
            .map(|w| &self.snapshot.source()[w.clone()])
    }

    fn resolve(&self, span: Span) -> Result<Range<usize>, Denied> {
        let window = self
            .windows
            .get(span.window as usize)
            .ok_or(Denied::Outside)?;
        let start = usize::try_from(span.start).map_err(|_| Denied::Outside)?;
        let end = usize::try_from(span.end).map_err(|_| Denied::Outside)?;
        self.snapshot.source()[window.clone()]
            .get(start..end)
            .ok_or(Denied::Outside)?;
        Ok(window.start + start..window.start + end)
    }

    /// Consume the grant. The proposal stays on the host: its preview can
    /// contain material outside the grant. Owners recheck admission on submit.
    ///
    /// # Errors
    /// Refuses stale, unauthorized, over-budget or ambiguous edits.
    pub fn propose(self, invocation: u64, ops: Vec<Operation>) -> Result<Proposal, Denied> {
        if invocation != self.id {
            return Err(Denied::Expired);
        }
        if ops.len() > self.limits.operations {
            return Err(Denied::Budget);
        }
        let mut left = self.limits.write_bytes;
        let mut edits = Vec::new();
        let mut transfers = Vec::new();
        for op in ops {
            let moving = matches!(op, Operation::Move(..));
            match op {
                Operation::Replace(span, text) => {
                    let Range { start, end } = self.resolve(span)?;
                    left = left.checked_sub(text.len()).ok_or(Denied::Budget)?;
                    edits.push(TextEdit { start, end, text });
                }
                Operation::Move(span, window, offset) | Operation::Copy(span, window, offset) => {
                    let source = self.resolve(span)?;
                    let destination = self
                        .resolve(Span {
                            window,
                            start: offset,
                            end: offset,
                        })?
                        .start;
                    if source.is_empty()
                        || (moving && (source.start..=source.end).contains(&destination))
                    {
                        return Err(Denied::Outside);
                    }
                    left = left.checked_sub(source.len()).ok_or(Denied::Budget)?;
                    let text = self.snapshot.source()[source.clone()].to_owned();
                    edits.push(TextEdit {
                        start: destination,
                        end: destination,
                        text,
                    });
                    if moving {
                        edits.push(TextEdit {
                            start: source.start,
                            end: source.end,
                            text: String::new(),
                        });
                    }
                    transfers.push(Transfer {
                        source,
                        destination,
                        moving,
                    });
                }
            }
        }
        let mut proposal = self.snapshot.propose(edits).map_err(Denied::Edit)?;
        proposal.transfers = transfers;
        Ok(proposal)
    }
}
