use crate::Subject;
use crate::cap::{Cap, Capability};
pub use crate::cap::Mode;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Grant {
    pub subject: Subject,
    pub cap: Cap,
    pub mode: Mode,
    pub expires_at_ms: Option<u64>,
}

impl Grant {
    pub fn new(subject: Subject, cap: Cap, mode: Mode) -> Self {
        Self {
            subject,
            cap,
            mode,
            expires_at_ms: None,
        }
    }

    pub fn expiring_at(mut self, expires_at_ms: u64) -> Self {
        self.expires_at_ms = Some(expires_at_ms);
        self
    }

    pub fn expired_at(&self, now_ms: u64) -> bool {
        self.expires_at_ms.is_some_and(|at| now_ms >= at)
    }

    pub fn covers_at(&self, now_ms: u64, subject: Subject, needed: &Cap, mode: Mode) -> bool {
        !self.expired_at(now_ms) && self.covers(subject, needed, mode)
    }

    pub fn covers(&self, subject: Subject, needed: &Cap, mode: Mode) -> bool {
        self.subject == subject && self.mode.covers(mode) && self.cap.covers(needed)
    }
}

pub trait AuthorityProvider {
    fn covers(&self, subject: Subject, needed: &Cap, mode: Mode) -> bool;
}

#[derive(Clone, Debug, Default)]
pub struct GrantTable {
    grants: Vec<Grant>,
    now_ms: u64,
}

impl GrantTable {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn with_grant(mut self, grant: Grant) -> Self {
        self.grants.push(grant);
        self
    }

    pub fn grant(&mut self, grant: Grant) {
        self.grants.push(grant);
    }

    pub fn grants(&self) -> &[Grant] {
        &self.grants
    }

    pub fn set_now(&mut self, now_ms: u64) {
        self.now_ms = now_ms;
    }

    pub fn now(&self) -> u64 {
        self.now_ms
    }
}

impl AuthorityProvider for GrantTable {
    fn covers(&self, subject: Subject, needed: &Cap, mode: Mode) -> bool {
        self.grants
            .iter()
            .any(|grant| grant.covers_at(self.now_ms, subject, needed, mode))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn subject(tag: u8) -> Subject {
        Subject::new([tag; 32])
    }

    #[test]
    fn write_covers_read_but_not_the_reverse() {
        assert!(Mode::Write.covers(Mode::Read));
        assert!(Mode::Delegate.covers(Mode::Write));
        assert!(!Mode::Read.covers(Mode::Write));
    }

    fn scope(raw: &str) -> Cap {
        Cap::scope(raw).unwrap()
    }

    #[test]
    fn a_grant_covers_only_its_subject_capability_and_sufficient_mode() {
        let grant = Grant::new(subject(1), scope("trail"), Mode::Write);
        assert!(grant.covers(subject(1), &scope("trail/step1"), Mode::Write));
        assert!(grant.covers(subject(1), &scope("trail/step1"), Mode::Read));
        assert!(
            !grant.covers(subject(1), &scope("other/x"), Mode::Write),
            "outside the scope"
        );
        assert!(
            !grant.covers(subject(2), &scope("trail/step1"), Mode::Write),
            "wrong subject"
        );
        assert!(
            !grant.covers(subject(1), &scope("trail/step1"), Mode::Delegate),
            "insufficient mode"
        );
    }

    #[test]
    fn the_grant_table_answers_over_its_grants() {
        let authority = GrantTable::new()
            .with_grant(Grant::new(subject(1), scope("trail"), Mode::Write))
            .with_grant(Grant::new(subject(2), scope("notes"), Mode::Read));
        assert!(authority.covers(subject(1), &scope("trail/step1"), Mode::Write));
        assert!(authority.covers(subject(2), &scope("notes/a"), Mode::Read));
        assert!(
            !authority.covers(subject(2), &scope("notes/a"), Mode::Write),
            "read-only"
        );
        assert!(
            !authority.covers(subject(1), &scope("notes/a"), Mode::Read),
            "no grant there"
        );
    }

    #[test]
    fn a_bounded_grant_stops_covering_when_the_host_clock_passes_it() {
        let held = Grant::new(subject(1), scope("trail"), Mode::Write).expiring_at(1_000);
        let mut authority = GrantTable::new().with_grant(held);

        authority.set_now(999);
        assert!(authority.covers(subject(1), &scope("trail/step"), Mode::Write));
        authority.set_now(1_000);
        assert!(!authority.covers(subject(1), &scope("trail/step"), Mode::Write));
        authority.set_now(10_000);
        assert!(!authority.covers(subject(1), &scope("trail/step"), Mode::Write));
    }

    #[test]
    fn an_open_ended_grant_never_expires() {
        let mut authority =
            GrantTable::new().with_grant(Grant::new(subject(1), scope("trail"), Mode::Write));
        authority.set_now(u64::MAX);
        assert!(authority.covers(subject(1), &scope("trail/step"), Mode::Write));
    }

    #[test]
    fn a_power_grant_never_widens_when_a_new_power_appears() {
        let authority = GrantTable::new().with_grant(Grant::new(
            subject(1),
            Cap::power("navigate").unwrap(),
            Mode::Write,
        ));
        assert!(authority.covers(subject(1), &Cap::power("navigate").unwrap(), Mode::Write));
        assert!(!authority.covers(
            subject(1),
            &Cap::power("navigate-admin").unwrap(),
            Mode::Write
        ));
        assert!(
            !authority.covers(subject(1), &scope("navigate"), Mode::Write),
            "a scope spelled like the power is not the power"
        );
    }
}
