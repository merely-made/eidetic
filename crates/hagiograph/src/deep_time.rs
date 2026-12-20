use std::error::Error;
use std::fmt;

use serde::{Deserialize, Serialize};

pub trait Epochal {
    fn advance(&mut self);
    fn epochs(&self) -> u64;
    fn tick(&self) -> u64;
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct DeepTime {
    pub epochs: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Handover {
    pub span: DeepTime,
    pub from_epoch: u64,
    pub to_epoch: u64,
    pub from_tick: u64,
    pub to_tick: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DeepTimeError {
    Stalled { ticks: u64, epochs_closed: u64 },
}

impl fmt::Display for DeepTimeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            DeepTimeError::Stalled {
                ticks,
                epochs_closed,
            } => write!(
                f,
                "deep time stalled after {ticks} ticks having closed {epochs_closed} epoch(s)"
            ),
        }
    }
}

impl Error for DeepTimeError {}

pub fn run<S: Epochal>(
    world: &mut S,
    span: DeepTime,
    max_ticks: u64,
) -> Result<Handover, DeepTimeError> {
    let from_epoch = world.epochs();
    let from_tick = world.tick();

    if span.epochs == 0 {
        return Ok(Handover {
            span,
            from_epoch,
            to_epoch: from_epoch,
            from_tick,
            to_tick: from_tick,
        });
    }

    let target = from_epoch + u64::from(span.epochs);
    let mut ticks = 0u64;
    while world.epochs() < target {
        if ticks >= max_ticks {
            return Err(DeepTimeError::Stalled {
                ticks,
                epochs_closed: world.epochs() - from_epoch,
            });
        }
        world.advance();
        ticks += 1;
    }

    Ok(Handover {
        span,
        from_epoch,
        to_epoch: world.epochs(),
        from_tick,
        to_tick: world.tick(),
    })
}

#[cfg(test)]
#[path = "deep_time_tests.rs"]
mod tests;
