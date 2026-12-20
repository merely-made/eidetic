use crate::Subject;
use crate::cap::ScopePath;
use crate::watch::{Wake, WatchEvent, WatchTable};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CommittedEntry {
    pub seq: u64,
    pub author: String,
    pub scopes: Vec<ScopePath>,
}

impl CommittedEntry {
    pub fn new(seq: u64, author: impl Into<String>, scopes: Vec<ScopePath>) -> Self {
        Self {
            seq,
            author: author.into(),
            scopes,
        }
    }

    pub fn as_event(&self) -> WatchEvent<'_> {
        WatchEvent {
            seq: self.seq,
            author: &self.author,
            scopes: &self.scopes,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CascadeBudget(u32);

impl CascadeBudget {
    pub const DEFAULT: Self = Self(4);

    pub fn new(rounds: u32) -> Self {
        Self(rounds.max(1))
    }

    pub fn rounds(self) -> u32 {
        self.0
    }
}

impl Default for CascadeBudget {
    fn default() -> Self {
        Self::DEFAULT
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CascadeOutcome {
    Settled,
    BudgetExhausted {
        still_waking: Vec<Subject>,
    },
}

impl CascadeOutcome {
    pub fn exhausted(&self) -> bool {
        matches!(self, CascadeOutcome::BudgetExhausted { .. })
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Round {
    pub wakes: Vec<Wake>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Cascade {
    pub rounds: Vec<Round>,
    pub outcome: CascadeOutcome,
}

impl Cascade {
    pub fn participants(&self) -> Vec<Subject> {
        let mut seen: Vec<Subject> = Vec::new();
        for round in &self.rounds {
            for wake in &round.wakes {
                if !seen.contains(&wake.subject) {
                    seen.push(wake.subject);
                }
            }
        }
        seen
    }
}

pub fn run_cascade<R>(
    table: &mut WatchTable,
    budget: CascadeBudget,
    entries: Vec<CommittedEntry>,
    mut run: R,
) -> Cascade
where
    R: FnMut(&[Wake]) -> Vec<CommittedEntry>,
{
    let mut rounds: Vec<Round> = Vec::new();
    let mut pending = entries;

    for _ in 0..budget.rounds() {
        let events: Vec<WatchEvent<'_>> = pending.iter().map(CommittedEntry::as_event).collect();
        let wakes = table.wake(&events);
        if wakes.is_empty() {
            return Cascade {
                rounds,
                outcome: CascadeOutcome::Settled,
            };
        }
        let produced = run(&wakes);
        rounds.push(Round { wakes });
        pending = produced;
    }

    let events: Vec<WatchEvent<'_>> = pending.iter().map(CommittedEntry::as_event).collect();
    let still_waking = table.would_wake(&events);
    let outcome = if still_waking.is_empty() {
        CascadeOutcome::Settled
    } else {
        CascadeOutcome::BudgetExhausted { still_waking }
    };
    Cascade { rounds, outcome }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cap::Cap;
    use crate::grant::{Grant, GrantTable, Mode};

    fn subject(seed: u8) -> Subject {
        Subject::new([seed; 32])
    }

    fn scope(raw: &str) -> ScopePath {
        ScopePath::parse(raw).expect("valid scope")
    }

    fn author(seed: u8) -> String {
        format!("denizen:{seed:02x}")
    }

    fn watchers(seeds: &[u8]) -> WatchTable {
        let mut table = WatchTable::new();
        for &seed in seeds {
            watch_on(&mut table, seed, "trail");
        }
        table
    }

    fn watch_on(table: &mut WatchTable, seed: u8, watched: &str) {
        let who = subject(seed);
        let authority =
            GrantTable::new().with_grant(Grant::new(who, Cap::scope(watched).unwrap(), Mode::Read));
        table
            .register(&authority, who, scope(watched), author(seed))
            .expect("granted");
    }

    fn commit(seq: u64, by: &str) -> CommittedEntry {
        CommittedEntry::new(seq, by, vec![scope("trail/today")])
    }

    #[test]
    fn a_chain_settles_when_nobody_answers() {
        let mut table = watchers(&[1]);
        let mut seq = 100;
        let cascade = run_cascade(
            &mut table,
            CascadeBudget::DEFAULT,
            vec![commit(1, "user")],
            |wakes| {
                assert_eq!(wakes.len(), 1);
                seq += 1;
                vec![commit(seq, &author(1))]
            },
        );
        assert_eq!(cascade.outcome, CascadeOutcome::Settled);
        assert_eq!(cascade.rounds.len(), 1, "the answer woke nobody");
        assert_eq!(cascade.participants(), vec![subject(1)]);
    }

    #[test]
    fn a_relay_settles_when_the_last_link_writes_where_nobody_watches() {
        let mut table = WatchTable::new();
        watch_on(&mut table, 1, "trail");
        watch_on(&mut table, 2, "notes");

        let mut round = 0;
        let cascade = run_cascade(
            &mut table,
            CascadeBudget::DEFAULT,
            vec![commit(1, "user")],
            |wakes| {
                round += 1;
                match round {
                    1 => {
                        assert_eq!(wakes[0].subject, subject(1), "A answers the user");
                        vec![CommittedEntry::new(
                            100,
                            author(1),
                            vec![scope("notes/summary")],
                        )]
                    },
                    _ => {
                        assert_eq!(wakes[0].subject, subject(2), "B answers A");
                        vec![CommittedEntry::new(
                            200,
                            author(2),
                            vec![scope("vault/key")],
                        )]
                    },
                }
            },
        );
        assert_eq!(cascade.outcome, CascadeOutcome::Settled);
        assert_eq!(cascade.rounds.len(), 2);
        assert_eq!(cascade.participants(), vec![subject(1), subject(2)]);
    }

    #[test]
    fn two_behaviors_answering_each_other_stop_at_the_budget_and_are_named() {
        let mut table = watchers(&[1, 2]);
        let mut seq = 100;
        let budget = CascadeBudget::new(3);
        let cascade = run_cascade(&mut table, budget, vec![commit(1, "user")], |wakes| {
            wakes
                .iter()
                .map(|wake| {
                    seq += 1;
                    commit(seq, &author(wake.subject.0[0]))
                })
                .collect()
        });
        assert_eq!(cascade.rounds.len(), 3, "it ran exactly its budget");
        assert_eq!(
            cascade.outcome,
            CascadeOutcome::BudgetExhausted {
                still_waking: vec![subject(1), subject(2)]
            },
            "and says who is fighting rather than stopping quietly"
        );
    }

    #[test]
    fn exhaustion_defers_the_work_rather_than_consuming_it() {
        let mut table = watchers(&[1, 2]);
        let mut seq = 100;
        let cascade = run_cascade(
            &mut table,
            CascadeBudget::new(1),
            vec![commit(1, "user")],
            |wakes| {
                wakes
                    .iter()
                    .map(|wake| {
                        seq += 1;
                        commit(seq, &author(wake.subject.0[0]))
                    })
                    .collect()
            },
        );
        assert!(cascade.outcome.exhausted());

        let deferred = vec![commit(101, &author(1)), commit(102, &author(2))];
        let next = run_cascade(&mut table, CascadeBudget::new(1), deferred, |_| Vec::new());
        assert_eq!(next.rounds.len(), 1, "the deferred work still ran");
    }

    #[test]
    fn a_budget_of_one_stops_after_a_single_round() {
        let mut table = watchers(&[1, 2]);
        let cascade = run_cascade(
            &mut table,
            CascadeBudget::new(1),
            vec![commit(1, "user")],
            |_| vec![commit(2, "user")],
        );
        assert_eq!(cascade.rounds.len(), 1);
    }

    #[test]
    fn the_budget_floors_at_one_round() {
        assert_eq!(CascadeBudget::new(0).rounds(), 1);
        assert_eq!(CascadeBudget::DEFAULT.rounds(), 4);
    }

    #[test]
    fn nothing_to_wake_runs_no_bodies_at_all() {
        let mut table = watchers(&[1]);
        let mut called = false;
        let cascade = run_cascade(
            &mut table,
            CascadeBudget::DEFAULT,
            vec![CommittedEntry::new(1, "user", vec![scope("vault/key")])],
            |_| {
                called = true;
                Vec::new()
            },
        );
        assert!(!called, "the runner is not called for an empty wake set");
        assert_eq!(cascade.outcome, CascadeOutcome::Settled);
        assert!(cascade.rounds.is_empty());
    }

    #[test]
    fn a_cascade_runs_the_same_way_twice() {
        fn once() -> Cascade {
            let mut table = watchers(&[9, 2, 5]);
            let mut seq = 100;
            run_cascade(
                &mut table,
                CascadeBudget::new(2),
                vec![commit(1, "user")],
                |wakes| {
                    seq += 1;
                    vec![commit(seq, &author(wakes[0].subject.0[0]))]
                },
            )
        }
        let first = once();
        assert_eq!(first, once());
        assert_eq!(
            first.rounds[0]
                .wakes
                .iter()
                .map(|wake| wake.subject.0[0])
                .collect::<Vec<_>>(),
            vec![2, 5, 9],
            "and in key order, not registration order"
        );
    }
}
