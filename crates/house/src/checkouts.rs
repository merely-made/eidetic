use std::fs::OpenOptions;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};
use std::time::{Duration, SystemTime};

use crate::args::Options;

const USAGE: &str = "usage: house checkouts prune [--cargo-home DIR] [--dry-run]";

pub const KEEP: usize = 3;
pub const MAX_AGE: Duration = Duration::from_secs(48 * 3600);
pub const DAILY: Duration = Duration::from_secs(24 * 3600);
pub const STAMP: &str = ".house-checkouts-pruned";
pub const LOCK: &str = ".house-checkouts-pruned.lock";
pub const LOG: &str = ".house-checkouts-pruned.log";
const STALE_LOCK: Duration = Duration::from_secs(600);
const READY: &str = ".cargo-ok";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Checkout {
    pub path: PathBuf,
    pub written: SystemTime,
}

#[derive(Debug, Default)]
pub struct Report {
    pub repos: usize,
    pub copies: usize,
    pub removed: Vec<PathBuf>,
    pub failed: Vec<(PathBuf, String)>,
}

pub fn run(args: &[String]) -> ExitCode {
    if args.first().map(String::as_str) != Some("prune") {
        eprintln!("{USAGE}");
        return ExitCode::from(2);
    }
    let o = match Options::parse(&args[1..], &["dry-run"], &["cargo-home"]) {
        Ok(o) => o,
        Err(e) => {
            eprintln!("house checkouts: {e}\n{USAGE}");
            return ExitCode::from(2);
        }
    };
    let Some(home) = o.value("cargo-home").map(PathBuf::from).or_else(cargo_home) else {
        eprintln!("house checkouts: no cargo home: set CARGO_HOME or pass --cargo-home");
        return ExitCode::FAILURE;
    };
    let dry = o.flag("dry-run");
    match prune(&home, SystemTime::now(), dry) {
        Ok(report) => {
            if dry {
                for path in &report.removed {
                    println!("{}", path.display());
                }
            }
            eprintln!("house checkouts: {}", summary(&home, &report, dry));
            for (path, why) in &report.failed {
                eprintln!("house checkouts: could not delete {}: {why}", path.display());
            }
            if report.failed.is_empty() { ExitCode::SUCCESS } else { ExitCode::FAILURE }
        }
        Err(e) => {
            eprintln!("house checkouts: {e}");
            ExitCode::FAILURE
        }
    }
}

pub fn summary(home: &Path, report: &Report, dry: bool) -> String {
    let verb = if dry { "would delete" } else { "deleted" };
    let mut line = format!(
        "{verb} {} of {} git checkouts in {} repositories under {}",
        report.removed.len(),
        report.copies,
        report.repos,
        home.display()
    );
    if !report.failed.is_empty() {
        line.push_str(&format!("; {} could not be deleted", report.failed.len()));
    }
    line
}

pub fn cargo_home() -> Option<PathBuf> {
    if let Some(home) = std::env::var_os("CARGO_HOME").filter(|h| !h.is_empty()) {
        return Some(PathBuf::from(home));
    }
    let user = if cfg!(windows) { "USERPROFILE" } else { "HOME" };
    std::env::var_os(user).filter(|h| !h.is_empty()).map(|h| PathBuf::from(h).join(".cargo"))
}

pub fn victims(mut copies: Vec<Checkout>, cutoff: SystemTime) -> Vec<Checkout> {
    copies.sort_by(|a, b| b.written.cmp(&a.written).then_with(|| a.path.cmp(&b.path)));
    copies.into_iter().skip(KEEP).filter(|c| c.written < cutoff).collect()
}

pub fn scan(home: &Path) -> std::io::Result<Vec<Vec<Checkout>>> {
    let root = home.join("git").join("checkouts");
    let mut repos = Vec::new();
    let entries = match std::fs::read_dir(&root) {
        Ok(entries) => entries,
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(repos),
        Err(e) => return Err(e),
    };
    for repo in dirs(entries) {
        let Ok(revs) = std::fs::read_dir(&repo) else { continue };
        let mut copies: Vec<Checkout> = dirs(revs)
            .filter_map(|path| {
                let written = std::fs::metadata(&path).and_then(|m| m.modified()).ok()?;
                Some(Checkout { path, written })
            })
            .collect();
        copies.sort_by(|a, b| a.path.cmp(&b.path));
        repos.push(copies);
    }
    repos.sort_by(|a, b| a.first().map(|c| &c.path).cmp(&b.first().map(|c| &c.path)));
    Ok(repos)
}

fn dirs(entries: std::fs::ReadDir) -> impl Iterator<Item = PathBuf> {
    entries.filter_map(Result::ok).filter(|e| e.file_type().is_ok_and(|t| t.is_dir())).map(|e| e.path())
}

pub fn prune(home: &Path, now: SystemTime, dry: bool) -> std::io::Result<Report> {
    let cutoff = now.checked_sub(MAX_AGE).unwrap_or(SystemTime::UNIX_EPOCH);
    let repos = scan(home)?;
    let mut report = Report { repos: repos.len(), ..Report::default() };
    for copies in repos {
        report.copies += copies.len();
        for copy in victims(copies, cutoff) {
            if dry {
                report.removed.push(copy.path);
                continue;
            }
            match remove(&copy.path) {
                Ok(()) => report.removed.push(copy.path),
                Err(e) => report.failed.push((copy.path, e.to_string())),
            }
        }
    }
    Ok(report)
}

fn remove(copy: &Path) -> std::io::Result<()> {
    match std::fs::remove_file(copy.join(READY)) {
        Err(e) if e.kind() != ErrorKind::NotFound => return Err(e),
        _ => {}
    }
    std::fs::remove_dir_all(copy)
}

pub fn claim(home: &Path, now: SystemTime) -> std::io::Result<bool> {
    let stamp = home.join(STAMP);
    if fresh(&stamp, now, DAILY) {
        return Ok(false);
    }
    let lock = home.join(LOCK);
    match OpenOptions::new().write(true).create_new(true).open(&lock) {
        Ok(_) => {}
        Err(e) if matches!(e.kind(), ErrorKind::AlreadyExists | ErrorKind::PermissionDenied) => {
            if !fresh(&lock, now, STALE_LOCK) {
                let _ = std::fs::remove_file(&lock);
            }
            return Ok(false);
        }
        Err(e) => return Err(e),
    }
    let won = !fresh(&stamp, now, DAILY);
    let wrote = if won { std::fs::write(&stamp, b"house checkouts prune\n") } else { Ok(()) };
    let _ = std::fs::remove_file(&lock);
    wrote.map(|()| won)
}

fn fresh(path: &Path, now: SystemTime, age: Duration) -> bool {
    std::fs::metadata(path).and_then(|m| m.modified()).is_ok_and(|w| now.duration_since(w).map_or(true, |d| d < age))
}

pub fn daily() {
    let Some(home) = cargo_home() else { return };
    if !home.join("git").join("checkouts").is_dir() {
        return;
    }
    match claim(&home, SystemTime::now()) {
        Ok(true) => {}
        Ok(false) => return,
        Err(e) => {
            eprintln!("house resolved record: checkout prune skipped: {e}");
            return;
        }
    }
    match start_prune(&home) {
        Ok(()) => {
            eprintln!("house resolved record: daily prune started, reporting to {}", home.join(LOG).display());
        }
        Err(e) => eprintln!("house resolved record: checkout prune did not start: {e}"),
    }
}

fn start_prune(home: &Path) -> std::io::Result<()> {
    let home = std::path::absolute(home)?;
    let log = std::fs::File::create(home.join(LOG))?;
    let mut cmd = Command::new(std::env::current_exe()?);
    cmd.args(["checkouts", "prune", "--cargo-home"]).arg(&home).current_dir(&home);
    crate::background::start(&mut cmd, log)
}

#[cfg(test)]
mod tests {
    use super::*;

    const HOUR: Duration = Duration::from_secs(3600);

    fn at(hours_ago: u64, now: SystemTime) -> SystemTime {
        now - HOUR * u32::try_from(hours_ago).unwrap()
    }

    fn copies(ages: &[u64], now: SystemTime) -> Vec<Checkout> {
        ages.iter().map(|h| Checkout { path: PathBuf::from(format!("r/{h:03}")), written: at(*h, now) }).collect()
    }

    fn names(v: &[Checkout]) -> Vec<String> {
        v.iter().map(|c| c.path.file_name().unwrap().to_string_lossy().into_owned()).collect()
    }

    #[test]
    fn the_three_newest_stay_and_only_older_than_48_hours_go() {
        let now = SystemTime::now();
        let cutoff = now - MAX_AGE;
        assert_eq!(names(&victims(copies(&[100, 90, 80, 70, 60], now), cutoff)), ["090", "100"]);
        assert_eq!(names(&victims(copies(&[1, 2, 3, 47, 49, 200], now), cutoff)), ["049", "200"]);
        assert!(victims(copies(&[300, 400, 500], now), cutoff).is_empty());
        assert!(victims(copies(&[1, 5, 10, 20, 30, 40], now), cutoff).is_empty());
    }

    fn home(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("house-claim-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn a_claim_wins_once_a_day() {
        let dir = home("daily");
        let now = SystemTime::now();
        assert!(claim(&dir, now).unwrap(), "no stamp: the first claim wins");
        assert!(!claim(&dir, now).unwrap(), "a fresh stamp skips");
        assert!(!claim(&dir, now + DAILY - HOUR).unwrap(), "23 hours on it still skips");
        assert!(claim(&dir, now + DAILY + HOUR).unwrap(), "25 hours on it wins again");
        assert!(!dir.join(LOCK).exists(), "the lock is released");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_held_lock_skips_and_a_stale_one_is_cleared() {
        let dir = home("lock");
        let now = SystemTime::now();
        std::fs::write(dir.join(LOCK), b"").unwrap();
        assert!(!claim(&dir, now).unwrap(), "a held lock skips");
        assert!(dir.join(LOCK).exists(), "a fresh lock is left to its holder");
        assert!(!claim(&dir, now + STALE_LOCK + HOUR).unwrap(), "a stale lock is cleared, and that caller skips");
        assert!(!dir.join(LOCK).exists());
        assert!(claim(&dir, now).unwrap(), "the next caller wins");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn of_many_concurrent_claims_exactly_one_wins() {
        for round in 0..20 {
            let dir = home(&format!("race{round}"));
            let now = SystemTime::now();
            let barrier = std::sync::Barrier::new(16);
            let wins = std::thread::scope(|s| {
                let handles: Vec<_> = (0..16)
                    .map(|_| {
                        s.spawn(|| {
                            barrier.wait();
                            claim(&dir, now).unwrap()
                        })
                    })
                    .collect();
                handles.into_iter().map(|h| h.join().unwrap()).filter(|w| *w).count()
            });
            assert_eq!(wins, 1, "round {round}");
            std::fs::remove_dir_all(&dir).unwrap();
        }
    }
}
