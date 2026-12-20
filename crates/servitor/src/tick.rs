use crate::Subject;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Period {
    Minute,
    Hour,
    Day,
}

impl Period {
    pub const ALL: [Self; 3] = [Self::Minute, Self::Hour, Self::Day];

    pub fn as_str(self) -> &'static str {
        match self {
            Period::Minute => "minute",
            Period::Hour => "hour",
            Period::Day => "day",
        }
    }

    pub fn parse(raw: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|p| p.as_str() == raw)
    }

    pub fn millis(self) -> u64 {
        match self {
            Period::Minute => 60_000,
            Period::Hour => 3_600_000,
            Period::Day => 86_400_000,
        }
    }
}

impl std::fmt::Display for Period {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.as_str())
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TimeWatch {
    pub subject: Subject,
    pub period: Period,
    pub last_fired_ms: u64,
}

impl TimeWatch {
    pub fn to_wire(&self) -> String {
        format!(
            "{} {} {}",
            self.subject.to_hex(),
            self.last_fired_ms,
            self.period
        )
    }

    pub fn parse(line: &str) -> Option<Self> {
        let mut parts = line.split(' ');
        let subject = Subject::from_hex(parts.next()?)?;
        let last_fired_ms = parts.next()?.parse().ok()?;
        let period = Period::parse(parts.next()?)?;
        Some(Self {
            subject,
            period,
            last_fired_ms,
        })
    }
}

#[derive(Clone, Debug, Default)]
pub struct TimeWatchTable {
    watches: Vec<TimeWatch>,
}

impl TimeWatchTable {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn register(&mut self, subject: Subject, period: Period, now_ms: u64) -> &TimeWatch {
        self.watches.push(TimeWatch {
            subject,
            period,
            last_fired_ms: now_ms,
        });
        self.watches.last().expect("just pushed")
    }

    pub fn adopt(&mut self, watch: TimeWatch) {
        self.watches.push(watch);
    }

    pub fn remove_subject(&mut self, subject: Subject) {
        self.watches.retain(|watch| watch.subject != subject);
    }

    pub fn watches(&self) -> &[TimeWatch] {
        &self.watches
    }

    pub fn is_empty(&self) -> bool {
        self.watches.is_empty()
    }

    pub fn due(&mut self, now_ms: u64) -> Vec<Subject> {
        let mut due: Vec<Subject> = Vec::new();
        for watch in &mut self.watches {
            let elapsed = now_ms.saturating_sub(watch.last_fired_ms);
            if elapsed >= watch.period.millis() {
                watch.last_fired_ms = now_ms;
                due.push(watch.subject);
            }
        }
        due.sort_by_key(|subject| subject.0);
        due.dedup();
        due
    }

    pub fn to_wire_lines(&self) -> Vec<String> {
        self.watches.iter().map(TimeWatch::to_wire).collect()
    }

    pub fn from_wire_lines<'a>(lines: impl IntoIterator<Item = &'a str>) -> Option<Self> {
        let mut table = Self::new();
        for line in lines {
            if line.trim().is_empty() {
                continue;
            }
            table.watches.push(TimeWatch::parse(line)?);
        }
        Some(table)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn subject(seed: u8) -> Subject {
        Subject::new([seed; 32])
    }

    const HOUR: u64 = 3_600_000;

    #[test]
    fn a_fresh_schedule_waits_out_its_first_period() {
        let mut table = TimeWatchTable::new();
        table.register(subject(1), Period::Hour, 1_000);
        assert!(table.due(1_000).is_empty());
        assert!(table.due(1_000 + HOUR - 1).is_empty());
        assert_eq!(table.due(1_000 + HOUR), vec![subject(1)]);
    }

    #[test]
    fn firing_starts_the_next_period_from_the_moment_it_fired() {
        let mut table = TimeWatchTable::new();
        table.register(subject(1), Period::Hour, 0);
        assert_eq!(table.due(HOUR).len(), 1);
        assert!(table.due(HOUR + 1).is_empty(), "not twice for one period");
        assert_eq!(table.due(2 * HOUR).len(), 1);
    }

    #[test]
    fn a_long_absence_fires_once_rather_than_catching_up() {
        let mut table = TimeWatchTable::new();
        table.register(subject(1), Period::Day, 0);
        assert_eq!(table.due(7 * 86_400_000).len(), 1);
        assert!(
            table.due(7 * 86_400_000).is_empty(),
            "and the backlog is gone, not queued"
        );
    }

    #[test]
    fn a_clock_that_jumps_backwards_fires_nothing() {
        let mut table = TimeWatchTable::new();
        table.register(subject(1), Period::Hour, 10 * HOUR);
        assert!(table.due(0).is_empty());
        assert!(table.due(HOUR).is_empty());
    }

    #[test]
    fn the_same_instants_fire_the_same_behaviors_in_the_same_order() {
        fn run() -> Vec<Vec<u8>> {
            let mut table = TimeWatchTable::new();
            for seed in [9u8, 2, 5] {
                table.register(subject(seed), Period::Hour, 0);
            }
            [HOUR / 2, HOUR, HOUR + 1, 2 * HOUR]
                .into_iter()
                .map(|now| table.due(now).iter().map(|s| s.0[0]).collect())
                .collect()
        }
        let first = run();
        assert_eq!(first, run());
        assert_eq!(first, vec![vec![], vec![2, 5, 9], vec![], vec![2, 5, 9]]);
    }

    #[test]
    fn periods_round_trip_through_their_declaration_names() {
        for period in Period::ALL {
            assert_eq!(Period::parse(period.as_str()), Some(period));
        }
        assert_eq!(Period::parse("fortnight"), None);
    }

    #[test]
    fn a_schedule_and_its_phase_survive_a_round_trip() {
        let mut table = TimeWatchTable::new();
        table.register(subject(1), Period::Day, 12_345);
        let lines = table.to_wire_lines();
        let back = TimeWatchTable::from_wire_lines(lines.iter().map(String::as_str)).unwrap();
        assert_eq!(back.watches(), table.watches());
        assert_eq!(back.watches()[0].last_fired_ms, 12_345);
    }

    #[test]
    fn uninstalling_a_denizen_takes_its_schedule_with_it() {
        let mut table = TimeWatchTable::new();
        table.register(subject(1), Period::Hour, 0);
        table.register(subject(2), Period::Hour, 0);
        table.remove_subject(subject(1));
        assert_eq!(table.watches().len(), 1);
        assert_eq!(table.watches()[0].subject, subject(2));
    }
}
