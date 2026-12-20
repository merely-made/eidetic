use std::cell::Cell;
use std::rc::Rc;

use crate::StoreError;

pub(crate) const CLOSED_FOR_UPGRADE: &str = "database closed for a newer version; reopen";

pub(crate) const OPEN_BLOCKED: &str = "database open blocked: another connection is holding an older version open; close it (or reload that tab) and retry";

#[derive(Clone, Default, Debug)]
pub(crate) struct ClosedFlag(Rc<Cell<bool>>);

impl ClosedFlag {
    pub(crate) fn mark_closed(&self) {
        self.0.set(true);
    }

    pub(crate) fn is_closed(&self) -> bool {
        self.0.get()
    }

    pub(crate) fn check(&self) -> Result<(), StoreError> {
        if self.is_closed() {
            Err(StoreError::Backend(CLOSED_FOR_UPGRADE.to_string()))
        } else {
            Ok(())
        }
    }
}

pub(crate) fn blocked_error() -> StoreError {
    StoreError::Backend(OPEN_BLOCKED.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn flag_starts_open_and_checks_ok() {
        let flag = ClosedFlag::default();
        assert!(!flag.is_closed());
        assert!(flag.check().is_ok());
    }

    #[test]
    fn marking_closed_fails_fast_with_clear_error() {
        let flag = ClosedFlag::default();
        flag.mark_closed();
        assert!(flag.is_closed());
        match flag.check() {
            Err(StoreError::Backend(message)) => assert_eq!(message, CLOSED_FOR_UPGRADE),
            other => panic!("expected backend error, got {other:?}"),
        }
    }

    #[test]
    fn clones_share_state() {
        let a = ClosedFlag::default();
        let b = a.clone();
        a.mark_closed();
        assert!(b.is_closed());
    }

    #[test]
    fn blocked_error_names_the_cause() {
        match blocked_error() {
            StoreError::Backend(message) => assert!(message.contains("older version")),
            other => panic!("expected backend error, got {other:?}"),
        }
    }
}
