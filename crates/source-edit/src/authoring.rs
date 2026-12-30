//! Host-side values. An intent identifies a request, not a capability.
//! Keep the authenticated principal and owner lookup outside guest input.
use crate::{EditError, Proposal, SourceStamp};
use serde::{Deserialize, Serialize};

/// One owner's unit of validation and undo. The payload may itself be a
/// typed batch. Version is the owner's stamp, not a shared revision clock.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Request<Target, Version, Operations> {
    pub request_id: String,
    pub author: String,
    pub owner: String,
    pub target: Target,
    pub expected: Version,
    pub schema: String,
    pub operations: Operations,
}

/// A reviewed, in-memory proposal. Persist inert operations (not this
/// snapshot, and never a live grant) when the owner supports offline review.
pub type TextRequest = Request<String, SourceStamp, Proposal>;

impl TextRequest {
    pub const SCHEMA: &'static str = "mere.authoring.text/1";

    pub fn text(
        request_id: impl Into<String>,
        author: impl Into<String>,
        owner: impl Into<String>,
        proposal: Proposal,
    ) -> Self {
        Self {
            request_id: request_id.into(),
            author: author.into(),
            owner: owner.into(),
            target: proposal.base().document.clone(),
            expected: proposal.base().clone(),
            schema: Self::SCHEMA.into(),
            operations: proposal,
        }
    }

    /// The authenticated caller must additionally be admitted by the host.
    ///
    /// # Errors
    /// Reject inconsistent routing or a stale snapshot, including changed bytes.
    pub fn check_text(
        &self,
        owner: &str,
        current: &SourceStamp,
        source: &str,
    ) -> Result<(), Rejection<String>> {
        if self.request_id.trim().is_empty()
            || self.author.trim().is_empty()
            || self.owner != owner
            || self.schema != Self::SCHEMA
            || self.target != self.expected.document
            || &self.expected != self.operations.base()
        {
            return Err(Rejection::Refused("invalid authoring request".into()));
        }
        self.operations
            .base
            .check(current, source)
            .map_err(|error| match error {
                EditError::WrongDocument | EditError::StaleRevision | EditError::SourceChanged => {
                    Rejection::Stale
                }
                _ => Rejection::Refused(error.to_string()),
            })
    }
}

/// An owner reports only the state it reached. In particular, returning
/// Applied says nothing about the success of a later write to disk.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub enum Outcome<Receipt, Failure> {
    Unattempted,
    Submitted,
    Accepted,
    Applied(Receipt),
    Durable(Receipt),
    Stale,
    Refused(Failure),
}

/// Host-side adapter for independent operation types, targets and receipts.
/// Check is read-only. Submit must still check current authority and state.
pub trait Owner<R> {
    type Receipt;
    type Failure;

    /// # Errors
    /// Reject inadmissible, invalid and stale requests before submission.
    fn check(&self, request: &R) -> Result<(), Rejection<Self::Failure>>;
    fn submit(&mut self, request: &R) -> Outcome<Self::Receipt, Self::Failure>;
}

/// Dispatch ordered targets through a router (use an enum for mixed
/// domains). Return one result per input, including preflight failures.
/// An owner, not the router, defines the unit of atomicity.
/// Submitted and accepted are pending, not completed. Reconcile the
/// receipt before dispatching the still-unattempted suffix; never
/// resubmit the prefix to obtain confirmation.
pub fn dispatch<R, O: Owner<R>>(
    router: &mut O,
    requests: &[R],
) -> Vec<Outcome<O::Receipt, O::Failure>> {
    let mut refused = false;
    let mut results: Vec<_> = requests
        .iter()
        .map(|request| match router.check(request) {
            Ok(()) => Outcome::Unattempted,
            Err(reason) => {
                refused = true;
                reason.into()
            }
        })
        .collect();
    if !refused {
        for (request, slot) in requests.iter().zip(&mut results) {
            *slot = router.submit(request);
            if !matches!(slot, Outcome::Applied(_) | Outcome::Durable(_)) {
                break;
            }
        }
    }
    results
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Rejection<F> {
    Stale,
    Refused(F),
}

impl<R, F> From<Rejection<F>> for Outcome<R, F> {
    fn from(value: Rejection<F>) -> Self {
        match value {
            Rejection::Stale => Self::Stale,
            Rejection::Refused(f) => Self::Refused(f),
        }
    }
}
