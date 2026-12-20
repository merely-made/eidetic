use crate::RunTicket;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct RunId(pub u64);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Correlation {
    pub run_id: RunId,
    pub step: u64,
    pub attempt: u64,
    pub generation: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RunLimits {
    pub decisions: u64,
    pub tool_calls: u64,
    pub tokens: u64,
    pub elapsed_ms: u64,
    pub consecutive_failures: u64,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Usage {
    pub decisions: u64,
    pub tool_calls: u64,
    pub tokens: u64,
    pub elapsed_ms: u64,
    pub consecutive_failures: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RunHeader {
    pub id: RunId,
    pub ticket: RunTicket,
    pub started_at_ms: u64,
    pub limits: RunLimits,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EffectKind {
    ReadOnly,
    NeedsReconciliation,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Effect {
    pub kind: EffectKind,
    pub operation: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ResultKind {
    Progress,
    Completed,
    Refused,
    Failed,
    RetryableFailure,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RunEvent {
    IntentRecorded {
        correlation: Correlation,
        effect: Effect,
        usage: Usage,
        at_ms: u64,
    },
    ResultRecorded {
        correlation: Correlation,
        result: ResultKind,
        usage: Usage,
        at_ms: u64,
    },
    CancellationRequested {
        at_ms: u64,
    },
    Paused {
        at_ms: u64,
    },
    Resumed {
        at_ms: u64,
    },
    Interrupted {
        at_ms: u64,
    },
    BudgetExhausted {
        at_ms: u64,
    },
    ReconciliationResolved {
        correlation: Correlation,
        result: ResultKind,
        usage: Usage,
        at_ms: u64,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RunPhase {
    Ready {
        correlation: Correlation,
    },
    Awaiting {
        correlation: Correlation,
        effect: Effect,
    },
    Paused {
        correlation: Correlation,
    },
    Reconciling {
        correlation: Correlation,
        effect: Effect,
    },
    Terminal(TerminalOutcome),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TerminalOutcome {
    Completed,
    Refused,
    Cancelled,
    Failed,
    BudgetExhausted,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RunError {
    ArithmeticOverflow,
    TimeWentBackwards,
    WrongRun,
    WrongGeneration,
    DuplicateOrStale,
    NotAwaiting,
    NotReconciling,
    NotPaused,
    BudgetExceeded,
    InvalidIntentUsage,
    InvalidResultUsage,
    Cancelled,
    Terminal,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RunReducer {
    header: RunHeader,
    phase: RunPhase,
    usage: Usage,
    event_sequence: u64,
    last_at_ms: u64,
    cancellation_requested: bool,
}

fn event_at(event: RunEvent) -> u64 {
    match event {
        RunEvent::IntentRecorded { at_ms, .. }
        | RunEvent::ResultRecorded { at_ms, .. }
        | RunEvent::CancellationRequested { at_ms }
        | RunEvent::Paused { at_ms }
        | RunEvent::Resumed { at_ms }
        | RunEvent::Interrupted { at_ms }
        | RunEvent::BudgetExhausted { at_ms }
        | RunEvent::ReconciliationResolved { at_ms, .. } => at_ms,
    }
}

fn next_step(mut correlation: Correlation) -> Result<Correlation, RunError> {
    correlation.step = correlation
        .step
        .checked_add(1)
        .ok_or(RunError::ArithmeticOverflow)?;
    correlation.attempt = 0;
    Ok(correlation)
}

fn next_attempt(mut correlation: Correlation) -> Result<Correlation, RunError> {
    correlation.attempt = correlation
        .attempt
        .checked_add(1)
        .ok_or(RunError::ArithmeticOverflow)?;
    Ok(correlation)
}

#[cfg(test)]
mod tests;

mod reducer;
