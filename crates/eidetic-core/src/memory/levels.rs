use std::collections::HashMap;

pub trait MemoryRecord {
    fn record_id(&self) -> String;
    fn promoted(&self) -> bool;
    fn last_session_visited(&self) -> u64;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MemoryLevel {
    ShortTerm,
    LongTerm,
}

pub fn level_of<R: MemoryRecord + ?Sized>(record: &R) -> MemoryLevel {
    if record.promoted() {
        MemoryLevel::LongTerm
    } else {
        MemoryLevel::ShortTerm
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum EvictionPolicy {
    KeepForever,
    KeepDays(u32),
    KeepSessions(u32),
}

impl Default for EvictionPolicy {
    fn default() -> Self {
        EvictionPolicy::KeepDays(30)
    }
}

impl EvictionPolicy {
    pub fn describe(&self) -> String {
        match self {
            EvictionPolicy::KeepForever => "keeping all recent memory".to_string(),
            EvictionPolicy::KeepDays(d) => format!("evicting recent memory after {d} day(s)"),
            EvictionPolicy::KeepSessions(n) => {
                format!("evicting recent memory after {n} session(s)")
            },
        }
    }

    pub fn cycled(self) -> EvictionPolicy {
        match self {
            EvictionPolicy::KeepDays(d) if d < 30 => EvictionPolicy::KeepDays(30),
            EvictionPolicy::KeepDays(d) if d < 90 => EvictionPolicy::KeepDays(90),
            EvictionPolicy::KeepDays(_) => EvictionPolicy::KeepForever,
            EvictionPolicy::KeepForever => EvictionPolicy::KeepDays(7),
            EvictionPolicy::KeepSessions(_) => EvictionPolicy::KeepDays(7),
        }
    }

    pub fn is_stale<R: MemoryRecord + ?Sized>(
        &self,
        record: &R,
        last_visit_ms: &HashMap<String, u64>,
        now_ms: u64,
        current_session: u64,
    ) -> bool {
        match self {
            EvictionPolicy::KeepForever => false,
            EvictionPolicy::KeepDays(days) => {
                let cutoff = now_ms.saturating_sub(u64::from(*days) * 86_400_000);
                last_visit_ms
                    .get(&record.record_id())
                    .is_some_and(|&visited| visited < cutoff)
            },
            EvictionPolicy::KeepSessions(sessions) => {
                let last = record.last_session_visited();
                last != 0 && current_session.saturating_sub(last) >= u64::from(*sessions)
            },
        }
    }
}

pub fn evictable_short_term<R: MemoryRecord>(
    records: impl IntoIterator<Item = R>,
    last_visit_ms: &HashMap<String, u64>,
    policy: EvictionPolicy,
    now_ms: u64,
    current_session: u64,
) -> Vec<String> {
    records
        .into_iter()
        .filter(|record| level_of(record) == MemoryLevel::ShortTerm)
        .filter(|record| policy.is_stale(record, last_visit_ms, now_ms, current_session))
        .map(|record| record.record_id())
        .collect()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct MemoryCensus {
    pub short_term: usize,
    pub long_term: usize,
    pub evictable: usize,
}

pub fn census<R: MemoryRecord>(
    records: impl IntoIterator<Item = R>,
    last_visit_ms: &HashMap<String, u64>,
    policy: EvictionPolicy,
    now_ms: u64,
    current_session: u64,
) -> MemoryCensus {
    let mut census = MemoryCensus::default();
    for record in records {
        match level_of(&record) {
            MemoryLevel::LongTerm => census.long_term += 1,
            MemoryLevel::ShortTerm => {
                census.short_term += 1;
                if policy.is_stale(&record, last_visit_ms, now_ms, current_session) {
                    census.evictable += 1;
                }
            },
        }
    }
    census
}

#[cfg(test)]
mod tests {
    use super::*;

    const DAY_MS: u64 = 86_400_000;

    struct Node {
        id: &'static str,
        promoted: bool,
        session: u64,
    }

    impl MemoryRecord for Node {
        fn record_id(&self) -> String {
            self.id.to_owned()
        }
        fn promoted(&self) -> bool {
            self.promoted
        }
        fn last_session_visited(&self) -> u64 {
            self.session
        }
    }

    fn node(id: &'static str, promoted: bool, session: u64) -> Node {
        Node {
            id,
            promoted,
            session,
        }
    }

    #[test]
    fn keep_days_evicts_only_dated_stale_short_term_records() {
        let now = 100 * DAY_MS;
        let times = HashMap::from([
            ("stale".to_string(), now - 40 * DAY_MS),
            ("fresh".to_string(), now - 5 * DAY_MS),
            ("kept".to_string(), now - 90 * DAY_MS),
        ]);
        let records = [
            node("stale", false, 0),
            node("fresh", false, 0),
            node("undated", false, 0),
            node("kept", true, 0),
        ];
        let out = evictable_short_term(records, &times, EvictionPolicy::KeepDays(30), now, 0);
        assert_eq!(out, ["stale"]);
    }

    #[test]
    fn keep_sessions_reads_the_launch_stamp_and_leaves_unstamped_records() {
        let records = [
            node("stale", false, 2),
            node("fresh", false, 9),
            node("unstamped", false, 0),
            node("kept", true, 1),
        ];
        let policy = EvictionPolicy::KeepSessions(3);
        assert_eq!(
            evictable_short_term(records, &HashMap::new(), policy, 0, 10),
            ["stale"]
        );
    }

    #[test]
    fn census_counts_each_level_once() {
        let now = 100 * DAY_MS;
        let times = HashMap::from([
            ("s1".to_string(), now - 60 * DAY_MS),
            ("s2".to_string(), now - 2 * DAY_MS),
        ]);
        let records = [node("s1", false, 0), node("s2", false, 0), node("k", true, 0)];
        let census = census(records, &times, EvictionPolicy::KeepDays(30), now, 0);
        assert_eq!(
            census,
            MemoryCensus {
                short_term: 2,
                long_term: 1,
                evictable: 1
            }
        );
    }

    #[test]
    fn default_policy_is_a_visible_thirty_days() {
        assert_eq!(EvictionPolicy::default(), EvictionPolicy::KeepDays(30));
        assert!(EvictionPolicy::default().describe().contains("30"));
    }

    #[test]
    fn eviction_policy_cycles_through_the_ladder() {
        use EvictionPolicy::*;
        assert_eq!(KeepDays(7).cycled(), KeepDays(30));
        assert_eq!(KeepDays(30).cycled(), KeepDays(90));
        assert_eq!(KeepDays(90).cycled(), KeepForever);
        assert_eq!(KeepForever.cycled(), KeepDays(7));
        assert_eq!(EvictionPolicy::default().cycled(), KeepDays(90));
    }
}
