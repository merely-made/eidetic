use std::fs::{File, OpenOptions};
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, SystemTime};

pub const EVERY: Duration = Duration::from_secs(24 * 3600);
const STALE_LOCK: Duration = Duration::from_secs(600);

#[derive(Debug, Clone)]
pub struct Stamp {
    dir: PathBuf,
    name: &'static str,
}

impl Stamp {
    pub fn new(dir: &Path, name: &'static str) -> Stamp {
        Stamp { dir: dir.to_path_buf(), name }
    }

    pub fn path(&self) -> PathBuf {
        self.dir.join(self.name)
    }

    pub fn lock(&self) -> PathBuf {
        self.dir.join(format!("{}.lock", self.name))
    }

    pub fn log(&self) -> PathBuf {
        self.dir.join(format!("{}.log", self.name))
    }

    pub fn claim(&self, now: SystemTime) -> std::io::Result<bool> {
        let stamp = self.path();
        if fresh(&stamp, now, EVERY) {
            return Ok(false);
        }
        let lock = self.lock();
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
        let won = !fresh(&stamp, now, EVERY);
        let wrote = if won { std::fs::write(&stamp, b"house daily prune\n") } else { Ok(()) };
        let _ = std::fs::remove_file(&lock);
        wrote.map(|()| won)
    }

    pub fn due_in(&self, wait: Duration) -> std::io::Result<()> {
        let then = SystemTime::now() - EVERY.saturating_sub(wait);
        File::options().write(true).open(self.path())?.set_modified(then)
    }

    pub fn prune(&self, what: &str, args: &[&str]) {
        match self.claim(SystemTime::now()) {
            Ok(true) => {}
            Ok(false) => return,
            Err(e) => {
                eprintln!("house resolved record: {what} prune skipped: {e}");
                return;
            }
        }
        match self.start(args) {
            Ok(()) => {
                eprintln!("house resolved record: daily prune started, reporting to {}", self.log().display());
            }
            Err(e) => eprintln!("house resolved record: {what} prune did not start: {e}"),
        }
    }

    fn start(&self, args: &[&str]) -> std::io::Result<()> {
        let dir = std::path::absolute(&self.dir)?;
        let log = File::create(self.log())?;
        let mut cmd = Command::new(std::env::current_exe()?);
        cmd.args(args).arg(&dir).current_dir(&dir);
        crate::background::start(&mut cmd, log)
    }
}

fn fresh(path: &Path, now: SystemTime, age: Duration) -> bool {
    let written = std::fs::metadata(path).and_then(|m| m.modified());
    written.is_ok_and(|w| now.duration_since(w).unwrap_or_else(|ahead| ahead.duration()) < age)
}

#[cfg(test)]
mod tests {
    use super::*;

    const HOUR: Duration = Duration::from_secs(3600);

    fn stamp(name: &str) -> Stamp {
        let dir = std::env::temp_dir().join(format!("house-claim-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        Stamp::new(&dir, ".house-pruned")
    }

    #[test]
    fn a_claim_wins_once_a_day() {
        let s = stamp("daily");
        let now = SystemTime::now();
        assert!(s.claim(now).unwrap(), "no stamp: the first claim wins");
        assert!(!s.claim(now).unwrap(), "a fresh stamp skips");
        assert!(!s.claim(now + EVERY - HOUR).unwrap(), "23 hours on it still skips");
        assert!(s.claim(now + EVERY + HOUR).unwrap(), "25 hours on it wins again");
        assert!(!s.lock().exists(), "the lock is released");
        std::fs::remove_dir_all(&s.dir).unwrap();
    }

    #[test]
    fn a_stamp_set_back_is_due_sooner() {
        let s = stamp("sooner");
        assert!(s.due_in(HOUR).is_err(), "there is no stamp to set back yet");
        assert!(s.claim(SystemTime::now()).unwrap());
        s.due_in(HOUR).unwrap();
        let now = SystemTime::now();
        assert!(!s.claim(now + HOUR / 2).unwrap(), "half an hour on it still skips");
        assert!(s.claim(now + 2 * HOUR).unwrap(), "two hours on it wins");
        std::fs::remove_dir_all(&s.dir).unwrap();
    }

    #[test]
    fn a_stamp_dated_more_than_a_day_ahead_is_due() {
        let s = stamp("ahead");
        let now = SystemTime::now();
        let date = |when| {
            std::fs::write(s.path(), b"").unwrap();
            File::options().write(true).open(s.path()).unwrap().set_modified(when).unwrap();
        };
        date(now + HOUR);
        assert!(!s.claim(now).unwrap(), "two clocks may differ a little");
        date(now + 100 * EVERY);
        assert!(s.claim(now).unwrap(), "the clock was wrong when this was written");
        std::fs::remove_dir_all(&s.dir).unwrap();
    }

    #[test]
    fn a_held_lock_skips_and_a_stale_one_is_cleared() {
        let s = stamp("lock");
        let now = SystemTime::now();
        std::fs::write(s.lock(), b"").unwrap();
        assert!(!s.claim(now).unwrap(), "a held lock skips");
        assert!(s.lock().exists(), "a fresh lock is left to its holder");
        assert!(!s.claim(now + STALE_LOCK + HOUR).unwrap(), "a stale lock is cleared, and that caller skips");
        assert!(!s.lock().exists());
        assert!(s.claim(now).unwrap(), "the next caller wins");
        std::fs::remove_dir_all(&s.dir).unwrap();
    }

    #[test]
    fn of_many_concurrent_claims_exactly_one_wins() {
        for round in 0..20 {
            let s = stamp(&format!("race{round}"));
            let now = SystemTime::now();
            let barrier = std::sync::Barrier::new(16);
            let wins = std::thread::scope(|scope| {
                let handles: Vec<_> = (0..16)
                    .map(|_| {
                        scope.spawn(|| {
                            barrier.wait();
                            s.claim(now).unwrap()
                        })
                    })
                    .collect();
                handles.into_iter().map(|h| h.join().unwrap()).filter(|w| *w).count()
            });
            assert_eq!(wins, 1, "round {round}");
            std::fs::remove_dir_all(&s.dir).unwrap();
        }
    }
}
