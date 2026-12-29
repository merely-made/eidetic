use super::{ChangedRange, EditError, Proposal, SourceSnapshot, TextEdit};
use std::ops::Range;

/// An owner builds this from the proposal it actually installed, never from
/// guest receipts. The exact snapshots are shared with the owner's history.
#[derive(Clone, Debug)]
pub struct CommittedEdit {
    before: SourceSnapshot,
    after: SourceSnapshot,
    ranges: Vec<ChangedRange>,
    pub(crate) transfers: Vec<crate::parts::Transfer>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RefreshError {
    History(EditError),
    Touched,
}

impl From<EditError> for RefreshError {
    fn from(value: EditError) -> Self {
        Self::History(value)
    }
}

impl Proposal {
    /// Verify the installed version, not merely a planned revision number.
    ///
    /// # Errors
    /// Refuses a different document, instance, version or after image.
    pub fn committed(&self, after: SourceSnapshot) -> Result<CommittedEdit, EditError> {
        let mut expected = self.base().clone();
        // Already checked at proposal creation.
        expected.revision += 1;
        after.check(&expected, self.preview())?;
        Ok(CommittedEdit {
            before: self.base.clone(),
            after,
            ranges: self.ranges.clone(),
            transfers: self.transfers.clone(),
        })
    }

    /// Separate from application: the returned proposal needs fresh review
    /// and owner checks. A gap, even across undo, is not a usable history.
    ///
    /// # Errors
    /// Refuses a gap, conflict, invalid new batch or mismatched endpoint.
    pub fn refresh(
        &self,
        history: &[CommittedEdit],
        current: &SourceSnapshot,
    ) -> Result<Self, RefreshError> {
        let mut base = &self.base;
        let mut edits = self.edits.clone();
        let mut transfers = self.transfers.clone();
        for step in history {
            step.before.check(base.stamp(), base.source())?;
            for transfer in &mut transfers {
                transfer.source = step.map_untouched(transfer.source.clone())?;
                let point = transfer.destination;
                transfer.destination = step.map_untouched(point..point)?.start;
            }
            for TextEdit { start, end, .. } in &mut edits {
                let mapped = step.map_untouched(*start..*end)?;
                *start = mapped.start;
                *end = mapped.end;
            }
            base = &step.after;
        }
        current.check(base.stamp(), base.source())?;
        let mut proposal = current.propose(edits)?;
        proposal.transfers = transfers;
        Ok(proposal)
    }
}

impl CommittedEdit {
    pub(crate) fn inserted_at(&self, destination: usize) -> Option<usize> {
        self.ranges
            .iter()
            .find(|r| r.base_start == destination && r.base_end == destination)
            .map(|r| r.result_start)
    }
    pub fn before(&self) -> &SourceSnapshot {
        &self.before
    }
    pub fn after(&self) -> &SourceSnapshot {
        &self.after
    }

    /// A nonempty interval follows its bytes, excluding insertions at its
    /// edges. An insertion point has no byte to follow, so refuse ties.
    ///
    /// # Errors
    /// Refuses a touched span, ambiguous point or invalid boundary.
    pub fn map_untouched(&self, range: Range<usize>) -> Result<Range<usize>, RefreshError> {
        let old = self
            .before
            .source()
            .get(range.clone())
            .ok_or(EditError::InvalidBoundary)?;
        let mut start = range.start;
        for change in &self.ranges {
            if range.is_empty()
                && change.base_start <= range.start
                && range.start <= change.base_end
            {
                return Err(RefreshError::Touched);
            }
            if change.base_end <= range.start {
                // Coordinates in a receipt already include all prior edits.
                start = change.result_end + (range.start - change.base_end);
            } else if change.base_start >= range.end {
                break;
            } else {
                return Err(RefreshError::Touched);
            }
        }
        let result = start..start + old.len();
        if self.after.source().get(result.clone()) != Some(old) {
            return Err(EditError::SourceChanged.into());
        }
        Ok(result)
    }
}
