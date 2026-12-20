use crate::Subject;
use crate::cap::{Cap, CapError, ScopePath};
use crate::grant::{AuthorityProvider, Mode};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum WatchError {
    Unauthorized {
        scope: String,
    },
    Malformed {
        line: String,
    },
    BadScope(CapError),
}

impl std::fmt::Display for WatchError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            WatchError::Unauthorized { scope } => {
                write!(f, "no read capability covers the watched scope `{scope}`")
            },
            WatchError::Malformed { line } => write!(f, "malformed watch record `{line}`"),
            WatchError::BadScope(err) => write!(f, "bad watch scope: {err}"),
        }
    }
}

impl std::error::Error for WatchError {}

#[derive(Clone, Copy, Debug)]
pub struct WatchEvent<'a> {
    pub seq: u64,
    pub author: &'a str,
    pub scopes: &'a [ScopePath],
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Watch {
    pub subject: Subject,
    pub scope: ScopePath,
    pub self_author: String,
    pub cursor: u64,
}

impl Watch {
    pub fn matches(&self, event: &WatchEvent<'_>) -> bool {
        event.seq > self.cursor
            && event.author != self.self_author
            && event
                .scopes
                .iter()
                .any(|touched| self.scope.covers_scope(touched))
    }

    pub fn to_wire(&self) -> String {
        format!(
            "{} {} {} {}",
            self.subject.to_hex(),
            self.cursor,
            self.self_author,
            self.scope
        )
    }

    pub fn parse(line: &str) -> Result<Self, WatchError> {
        let malformed = || WatchError::Malformed {
            line: line.to_string(),
        };
        let mut parts = line.splitn(4, ' ');
        let hex = parts.next().ok_or_else(malformed)?;
        let cursor = parts.next().ok_or_else(malformed)?;
        let self_author = parts.next().ok_or_else(malformed)?;
        let scope = parts.next().ok_or_else(malformed)?;
        Ok(Self {
            subject: Subject::from_hex(hex).ok_or_else(malformed)?,
            cursor: cursor.parse().map_err(|_| malformed())?,
            self_author: self_author.to_string(),
            scope: ScopePath::parse(scope).map_err(WatchError::BadScope)?,
        })
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Wake {
    pub subject: Subject,
    pub matched: Vec<u64>,
}

#[derive(Clone, Debug, Default)]
pub struct WatchTable {
    watches: Vec<Watch>,
}

impl WatchTable {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn register(
        &mut self,
        provider: &impl AuthorityProvider,
        subject: Subject,
        scope: ScopePath,
        self_author: impl Into<String>,
    ) -> Result<&Watch, WatchError> {
        if !provider.covers(subject, &Cap::Scope(scope.clone()), Mode::Read) {
            return Err(WatchError::Unauthorized {
                scope: scope.to_string(),
            });
        }
        self.watches.push(Watch {
            subject,
            scope,
            self_author: self_author.into(),
            cursor: 0,
        });
        Ok(self.watches.last().expect("just pushed"))
    }

    pub fn adopt(&mut self, watch: Watch) {
        self.watches.push(watch);
    }

    pub fn remove_subject(&mut self, subject: Subject) {
        self.watches.retain(|watch| watch.subject != subject);
    }

    pub fn watches(&self) -> &[Watch] {
        &self.watches
    }

    pub fn is_empty(&self) -> bool {
        self.watches.is_empty()
    }

    pub fn wake(&mut self, events: &[WatchEvent<'_>]) -> Vec<Wake> {
        let highest = events.iter().map(|event| event.seq).max();
        let mut wakes: Vec<Wake> = Vec::new();
        for watch in &mut self.watches {
            let matched: Vec<u64> = events
                .iter()
                .filter(|event| watch.matches(event))
                .map(|event| event.seq)
                .collect();
            if let Some(highest) = highest {
                watch.cursor = watch.cursor.max(highest);
            }
            if !matched.is_empty() {
                wakes.push(Wake {
                    subject: watch.subject,
                    matched,
                });
            }
        }
        wakes.sort_by_key(|wake| wake.subject.0);
        for wake in &mut wakes {
            wake.matched.sort_unstable();
        }
        wakes
    }

    pub fn would_wake(&self, events: &[WatchEvent<'_>]) -> Vec<Subject> {
        let mut subjects: Vec<Subject> = self
            .watches
            .iter()
            .filter(|watch| events.iter().any(|event| watch.matches(event)))
            .map(|watch| watch.subject)
            .collect();
        subjects.sort_by_key(|subject| subject.0);
        subjects.dedup();
        subjects
    }

    pub fn to_wire_lines(&self) -> Vec<String> {
        self.watches.iter().map(Watch::to_wire).collect()
    }

    pub fn from_wire_lines<'a>(
        lines: impl IntoIterator<Item = &'a str>,
    ) -> Result<Self, WatchError> {
        let mut table = Self::new();
        for line in lines {
            if line.trim().is_empty() {
                continue;
            }
            table.watches.push(Watch::parse(line)?);
        }
        Ok(table)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::grant::{Grant, GrantTable};

    fn subject(seed: u8) -> Subject {
        Subject::new([seed; 32])
    }

    fn scope(raw: &str) -> ScopePath {
        ScopePath::parse(raw).expect("valid scope")
    }

    fn reader(subject: Subject, held: &str) -> GrantTable {
        GrantTable::new().with_grant(Grant::new(subject, Cap::scope(held).unwrap(), Mode::Read))
    }

    fn event<'a>(seq: u64, author: &'a str, scopes: &'a [ScopePath]) -> WatchEvent<'a> {
        WatchEvent {
            seq,
            author,
            scopes,
        }
    }

    #[test]
    fn a_watch_must_sit_inside_what_its_subject_may_read() {
        let alice = subject(1);
        let authority = reader(alice, "trail");
        let mut table = WatchTable::new();

        assert!(
            table
                .register(&authority, alice, scope("trail/today"), "denizen:aa")
                .is_ok(),
            "narrower than the grant is inside it"
        );
        assert!(
            table
                .register(&authority, alice, scope("trail"), "denizen:aa")
                .is_ok(),
            "the grant's own scope is inside itself"
        );
        assert_eq!(
            table.register(&authority, alice, scope("vault"), "denizen:aa"),
            Err(WatchError::Unauthorized {
                scope: "vault".into()
            }),
            "you cannot be woken by what you cannot read"
        );
        assert_eq!(
            table.register(&authority, alice, ScopePath::root(), "denizen:aa"),
            Err(WatchError::Unauthorized { scope: "".into() }),
            "and the root scope is not a loophole"
        );
    }

    #[test]
    fn a_write_grant_covers_the_read_a_watch_needs() {
        let alice = subject(1);
        let authority = GrantTable::new().with_grant(Grant::new(
            alice,
            Cap::scope("trail").unwrap(),
            Mode::Write,
        ));
        let mut table = WatchTable::new();
        assert!(
            table
                .register(&authority, alice, scope("trail"), "denizen:aa")
                .is_ok()
        );
    }

    #[test]
    fn matching_is_by_segment_so_a_prefix_is_not_a_neighbour() {
        let alice = subject(1);
        let mut table = WatchTable::new();
        table
            .register(&reader(alice, "trail"), alice, scope("trail"), "denizen:aa")
            .unwrap();

        let inside = [scope("trail/today")];
        let neighbour = [scope("trailer/today")];
        assert_eq!(table.wake(&[event(1, "user", &inside)]).len(), 1);
        assert!(
            table.wake(&[event(2, "user", &neighbour)]).is_empty(),
            "`trail` does not cover `trailer`"
        );
    }

    #[test]
    fn a_denizen_never_wakes_itself() {
        let alice = subject(1);
        let bob = subject(2);
        let mut table = WatchTable::new();
        table
            .register(&reader(alice, "trail"), alice, scope("trail"), "denizen:aa")
            .unwrap();
        table
            .register(&reader(bob, "trail"), bob, scope("trail"), "denizen:bb")
            .unwrap();

        let touched = [scope("trail/today")];
        let wakes = table.wake(&[event(1, "denizen:aa", &touched)]);
        assert_eq!(
            wakes,
            vec![Wake {
                subject: bob,
                matched: vec![1]
            }],
            "alice's own commit wakes bob and not alice"
        );
    }

    #[test]
    fn the_self_author_label_is_whatever_the_journal_uses() {
        let alice = subject(1);
        let mut table = WatchTable::new();
        table
            .register(
                &reader(alice, "trail"),
                alice,
                scope("trail"),
                alice.to_hex(),
            )
            .unwrap();

        let touched = [scope("trail/today")];
        assert!(
            table
                .wake(&[event(1, &alice.to_hex(), &touched)])
                .is_empty(),
            "the full-hex convention refuses self-wake"
        );
        assert_eq!(
            table.wake(&[event(2, "user", &touched)]).len(),
            1,
            "and still wakes on somebody else's commit"
        );
    }

    #[test]
    fn a_cursor_advances_past_everything_considered() {
        let alice = subject(1);
        let mut table = WatchTable::new();
        table
            .register(&reader(alice, "trail"), alice, scope("trail"), "denizen:aa")
            .unwrap();

        let elsewhere = [scope("vault/key")];
        let inside = [scope("trail/today")];
        assert!(
            table.wake(&[event(7, "user", &elsewhere)]).is_empty(),
            "nothing matched"
        );
        assert_eq!(
            table.watches()[0].cursor,
            7,
            "but the unmatched entry is not a candidate again"
        );
        assert!(
            table.wake(&[event(7, "user", &inside)]).is_empty(),
            "an entry at or before the cursor cannot wake"
        );
        assert_eq!(table.wake(&[event(8, "user", &inside)]).len(), 1);
    }

    #[test]
    fn wakes_come_back_in_stable_subject_order() {
        let mut table = WatchTable::new();
        for seed in [9u8, 2, 5] {
            let who = subject(seed);
            table
                .register(
                    &reader(who, "trail"),
                    who,
                    scope("trail"),
                    format!("denizen:{seed:02x}"),
                )
                .unwrap();
        }
        let touched = [scope("trail/today")];
        let woken: Vec<u8> = table
            .wake(&[event(1, "user", &touched)])
            .iter()
            .map(|wake| wake.subject.0[0])
            .collect();
        assert_eq!(woken, vec![2, 5, 9]);
    }

    #[test]
    fn watches_and_their_cursors_survive_a_round_trip() {
        let alice = subject(1);
        let mut table = WatchTable::new();
        table
            .register(
                &reader(alice, "trail"),
                alice,
                scope("trail/today"),
                "denizen:aa",
            )
            .unwrap();
        let inside = [scope("trail/today/one")];
        table.wake(&[event(42, "user", &inside)]);

        let lines = table.to_wire_lines();
        let reloaded =
            WatchTable::from_wire_lines(lines.iter().map(String::as_str)).expect("round trip");
        assert_eq!(reloaded.watches(), table.watches());
        assert_eq!(reloaded.watches()[0].cursor, 42);
    }

    #[test]
    fn a_scope_holding_a_colon_survives_the_wire_form() {
        let alice = subject(1);
        let awkward = scope("trail/urn:chart:rel:cites");
        let mut table = WatchTable::new();
        table
            .register(
                &reader(alice, "trail"),
                alice,
                awkward.clone(),
                "denizen:aa",
            )
            .unwrap();
        let line = table.watches()[0].to_wire();
        assert_eq!(Watch::parse(&line).unwrap().scope, awkward);
    }

    #[test]
    fn a_malformed_record_fails_the_load_rather_than_vanishing() {
        assert!(matches!(
            WatchTable::from_wire_lines(["not a watch"]),
            Err(WatchError::Malformed { .. })
        ));
        assert!(
            WatchTable::from_wire_lines(["", "   "])
                .expect("blank lines are skipped")
                .is_empty()
        );
    }

    #[test]
    fn uninstalling_a_denizen_takes_its_watches_with_it() {
        let alice = subject(1);
        let bob = subject(2);
        let mut table = WatchTable::new();
        table
            .register(&reader(alice, "trail"), alice, scope("trail"), "denizen:aa")
            .unwrap();
        table
            .register(&reader(bob, "trail"), bob, scope("trail"), "denizen:bb")
            .unwrap();

        table.remove_subject(alice);
        assert_eq!(table.watches().len(), 1);
        assert_eq!(table.watches()[0].subject, bob);
    }
}
