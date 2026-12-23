#![cfg(any(windows, target_os = "linux"))]

use std::fs::{File, FileTimes};
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Output, Stdio};
use std::time::{Duration, SystemTime};

use house::builds::{clear, set_aside};

const HOUR: Duration = Duration::from_secs(3600);
const KB: usize = 1024;
const SMALL: [&str; 4] = ["--cache-gb", "0.0006", "--total-gb", "0.0008"];
const SLEEP: &str = "HOUSE_BUILDS_SLEEP";

struct Tree(PathBuf);

impl Tree {
    fn new(name: &str) -> Tree {
        let dir = std::env::temp_dir().join(format!("house-builds-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("build")).unwrap();
        Tree(dir)
    }

    fn root(&self) -> PathBuf {
        self.0.join("build")
    }

    fn cache(&self, name: &str, kb: usize, hours: u32) -> PathBuf {
        let dir = self.root().join(name);
        let unit = dir.join("debug/build/a/0123456789abcdef/out");
        std::fs::create_dir_all(&unit).unwrap();
        std::fs::write(dir.join(".rustc_info.json"), b"{}").unwrap();
        std::fs::write(dir.join("debug/.cargo-build-lock"), b"").unwrap();
        std::fs::write(unit.join("liba.rlib"), vec![7; kb * KB]).unwrap();
        aged(&dir, SystemTime::now() - HOUR * hours);
        dir
    }

    fn command(&self, args: &[&str]) -> Command {
        let mut cmd = Command::new(env!("CARGO_BIN_EXE_house"));
        cmd.args(args)
            .env("CARGO_HOME", self.0.join("no-cargo-home"))
            .env("CARGO_BUILD_BUILD_DIR", self.root().join("{workspace-path-hash}"))
            .env("GIT_DIR", self.0.join("no-such-git"))
            .current_dir(&self.0);
        cmd
    }

    fn prune(&self, extra: &[&str]) -> Output {
        self.command(&["builds", "prune"]).args(SMALL).args(extra).output().unwrap()
    }
}

impl Drop for Tree {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn aged(path: &Path, when: SystemTime) {
    if path.is_dir() {
        for entry in std::fs::read_dir(path).unwrap() {
            aged(&entry.unwrap().path(), when);
        }
    }
    #[cfg(windows)]
    let file = {
        use std::os::windows::fs::OpenOptionsExt;
        std::fs::OpenOptions::new().access_mode(0x100).custom_flags(0x0200_0000).open(path).unwrap()
    };
    #[cfg(not(windows))]
    let file = File::open(path).unwrap();
    File::set_times(&file, FileTimes::new().set_modified(when).set_accessed(when)).unwrap();
}

fn text(b: &[u8]) -> String {
    String::from_utf8_lossy(b).into_owned()
}

#[test]
fn a_prune_takes_the_large_cache_and_the_oldest_over_the_total() {
    let t = Tree::new("prune");
    let large = t.cache("aa/11111111111111", 700, 12);
    let oldest = t.cache("bb/22222222222222", 500, 90);
    let newer = t.cache("aa/33333333333333", 500, 13);
    let unmarked = t.cache("cc/44444444444444", 900, 500);
    std::fs::remove_file(unmarked.join(".rustc_info.json")).unwrap();
    let not_ours = ["lane", "project/target", "aa/project", ".pruned-by-hand"].map(|n| t.cache(n, 900, 500));
    let leftover = t.cache(".pruned-dd-55555555555555", 1, 500);

    let dry = t.prune(&["--dry-run"]);
    assert!(dry.status.success(), "{}", text(&dry.stderr));
    let listed = text(&dry.stdout);
    let listed: Vec<PathBuf> = listed.lines().map(|l| PathBuf::from(l.split_once("GB  ").unwrap().1)).collect();
    let expected = [leftover.clone(), large.clone(), oldest.clone()];
    assert_eq!(listed, expected, "what a killed prune left, the large cache, then the least recently used");
    assert!(text(&dry.stderr).contains("would delete 3 build caches"), "{}", text(&dry.stderr));
    assert!(large.exists() && oldest.exists() && leftover.exists(), "a dry run deletes nothing");

    let real = t.prune(&[]);
    assert!(real.status.success(), "{}", text(&real.stderr));
    assert!(text(&real.stderr).contains("deleted 3 build caches"), "{}", text(&real.stderr));
    assert!(!large.exists() && !oldest.exists() && !leftover.exists());
    assert!(newer.exists() && unmarked.exists());
    assert!(not_ours.iter().all(|d| d.join("debug/build/a/0123456789abcdef/out/liba.rlib").exists()));
    let left = std::fs::read_dir(t.root()).unwrap().map(|e| e.unwrap().file_name().into_string().unwrap());
    let half: Vec<_> = left.filter(|n| n.starts_with(".pruned-")).collect();
    assert_eq!(half, [".pruned-by-hand"], "nothing half deleted stays");

    assert!(text(&t.prune(&[]).stderr).contains("deleted 0 build caches"));
    assert_eq!(t.command(&["builds"]).status().unwrap().code(), Some(2));
    assert_eq!(t.prune(&["--bogus"]).status.code(), Some(2));
    let unset = t.command(&["builds", "prune"]).env_remove("CARGO_BUILD_BUILD_DIR").output().unwrap();
    assert_eq!(unset.status.code(), Some(2), "{}", text(&unset.stderr));
}

#[test]
fn a_cache_in_use_stays_and_is_tried_again_in_three_hours() {
    let t = Tree::new("busy");
    let cache = t.cache("aa/11111111111111", 700, 12);
    let stamp = t.root().join(".house-builds-pruned");
    std::fs::write(&stamp, b"stamp").unwrap();
    let due = || {
        let age = SystemTime::now().duration_since(std::fs::metadata(&stamp).unwrap().modified().unwrap());
        (20 * HOUR..22 * HOUR).contains(&age.unwrap())
    };

    let lock = File::options().write(true).open(cache.join("debug/.cargo-build-lock")).unwrap();
    lock.lock().unwrap();
    let held = t.prune(&[]);
    assert!(held.status.success() && text(&held.stderr).contains("in use"), "{}", text(&held.stderr));
    assert!(cache.exists(), "a cargo holds the lock");
    assert!(due(), "the stamp is set back to three hours short of a day");
    drop(lock);

    std::fs::write(&stamp, b"stamp").unwrap();
    aged(&cache.join(".rustc_info.json"), SystemTime::now() - 5 * HOUR);
    let recent = t.prune(&[]);
    assert!(text(&recent.stderr).contains("in use"), "{}", text(&recent.stderr));
    assert!(cache.exists() && due(), "five hours ago is recent");

    std::fs::write(&stamp, b"stamp").unwrap();
    let gone = t.prune(&["--idle-mins", "240"]);
    assert!(gone.status.success() && !cache.exists(), "{}", text(&gone.stderr));
    assert!(!due(), "nothing was kept, so the next run is a day away");
}

#[test]
fn two_prunes_of_one_folder_do_not_run_together() {
    let t = Tree::new("turns");
    let cache = t.cache("aa/11111111111111", 700, 12);
    let leftover = t.cache(".pruned-dd-55555555555555", 1, 500);
    let turn = File::create(t.root().join(".house-builds-pruned.running")).unwrap();
    turn.lock().unwrap();
    let second = t.prune(&[]);
    assert_eq!(second.status.code(), Some(1));
    assert!(text(&second.stderr).contains("another prune is at work"), "{}", text(&second.stderr));
    assert!(cache.exists() && leftover.exists(), "the first one has them");
    assert!(t.prune(&["--dry-run"]).status.success(), "a dry run may look");
    drop(turn);
    assert!(t.prune(&[]).status.success());
    assert!(!cache.exists() && !leftover.exists());
}

#[test]
fn sleeper() {
    if std::env::var_os(SLEEP).is_some() {
        std::thread::sleep(Duration::from_secs(60));
    }
}

struct Running(Child);

impl Running {
    fn from(cache: &Path) -> Running {
        let program = cache.join("debug/build/a/0123456789abcdef/out/a.exe");
        std::fs::copy(std::env::current_exe().unwrap(), &program).unwrap();
        let mut sleeper = Command::new(&program);
        sleeper.args(["sleeper", "--exact"]).env(SLEEP, "1").stdout(Stdio::null());
        let child = loop {
            match sleeper.spawn() {
                Err(e) if e.kind() == ErrorKind::ExecutableFileBusy => std::thread::sleep(Duration::from_millis(20)),
                spawned => break spawned.unwrap(),
            }
        };
        aged(cache, SystemTime::now() - 12 * HOUR);
        Running(child)
    }
}

impl Drop for Running {
    fn drop(&mut self) {
        self.0.kill().unwrap();
        self.0.wait().unwrap();
    }
}

#[test]
fn a_cache_with_a_program_running_from_it_stays() {
    let t = Tree::new("running");
    let cache = t.cache("aa/11111111111111", 700, 12);
    let half = t.cache(".pruned-dd-55555555555555", 1, 500);
    let programs = [Running::from(&cache), Running::from(&half)];
    let kept = t.prune(&[]);
    drop(programs);
    assert_eq!(kept.status.code(), Some(1), "{}", text(&kept.stderr));
    assert!(text(&kept.stderr).contains("11111111111111 (0.0 GB): in use"), "{}", text(&kept.stderr));
    assert!(text(&kept.stderr).contains("55555555555555: in use"), "{}", text(&kept.stderr));
    assert!(text(&kept.stderr).contains("deleted 0 build caches"), "{}", text(&kept.stderr));
    assert!([&cache, &half].iter().all(|d| d.join("debug/build/a/0123456789abcdef/out/liba.rlib").exists()));
    let gone = t.prune(&[]);
    assert!(gone.status.success() && !cache.exists() && !half.exists(), "{}", text(&gone.stderr));
}

#[test]
fn a_cache_used_after_it_was_looked_at_goes_back() {
    let t = Tree::new("late");
    let cache = t.cache("aa/11111111111111", 10, 90);
    let out = cache.join("debug/build/a/0123456789abcdef/out");
    let aside = || set_aside(&t.root(), &cache, HOUR);
    let in_use = Err("in use".to_string());

    std::fs::write(out.join("late.rlib"), b"new").unwrap();
    assert_eq!(aside(), in_use, "a build ended in between");
    assert!(out.join("late.rlib").exists());

    aged(&cache, SystemTime::now() - 90 * HOUR);
    let lock = File::options().write(true).open(cache.join("debug/.cargo-build-lock")).unwrap();
    lock.lock().unwrap();
    assert_eq!(aside(), in_use, "a cargo took its lock");
    drop(lock);

    let program = Running::from(&cache);
    assert_eq!(aside(), in_use, "a program started");
    assert!(out.join("liba.rlib").exists());
    drop(program);

    assert_eq!(aside(), Ok(()));
    assert!(!cache.exists() && t.root().join(".pruned-aa-11111111111111").exists());
    assert_eq!(aside(), Ok(()), "someone else took it");
}

#[test]
fn one_that_could_not_go_back_is_not_deleted_while_it_is_new() {
    let t = Tree::new("back");
    let stuck = t.cache(".pruned-aa-11111111111111", 10, 90);
    std::fs::write(stuck.join("debug/build/a/0123456789abcdef/out/late.rlib"), b"new").unwrap();
    assert_eq!(clear(&t.root(), HOUR).unwrap(), [(stuck.clone(), "in use".to_string())]);
    assert!(stuck.exists());
    assert!(clear(&t.root(), Duration::ZERO).unwrap().is_empty() && !stuck.exists());
}

#[test]
fn a_file_dated_far_ahead_does_not_keep_its_cache() {
    let t = Tree::new("ahead");
    let odd = t.cache("aa/11111111111111", 700, 90);
    aged(&odd.join("debug/build/a/0123456789abcdef/out/liba.rlib"), SystemTime::now() + 9000 * HOUR);
    let just_used = t.cache("bb/22222222222222", 700, 0);
    aged(&just_used, SystemTime::now() + 48 * HOUR);
    let pruned = t.prune(&[]);
    assert!(pruned.status.success() && !odd.exists(), "{}", text(&pruned.stderr));
    assert!(just_used.exists(), "the clock fell back two days after this one was used");
}

#[test]
fn record_starts_the_prune_with_the_limits_of_the_machine() {
    let t = Tree::new("daily");
    let cache = t.cache("aa/11111111111111", 700, 12);
    let record = || t.command(&["resolved", "record"]).output().unwrap();
    let first = record();
    assert!(first.status.success(), "{}", text(&first.stderr));
    assert!(text(&first.stderr).contains("daily prune started"), "{}", text(&first.stderr));
    let log = t.root().join(".house-builds-pruned.log");
    let finished = || {
        for _ in 0..300 {
            let report = std::fs::read_to_string(&log).unwrap_or_default();
            if report.ends_with('\n') {
                return report;
            }
            std::thread::sleep(Duration::from_millis(100));
        }
        panic!("the background prune wrote no report in 30 seconds");
    };
    assert!(finished().contains("deleted 0 build caches"), "the built-in limits are far above this");
    assert!(cache.exists());
    assert!(record().stderr.is_empty(), "a second commit the same day starts nothing");

    std::fs::remove_file(&log).unwrap();
    std::fs::write(t.root().join("house-builds.toml"), b"cache_gb = 0.0006\n").unwrap();
    aged(&t.root().join(".house-builds-pruned"), SystemTime::now() - 25 * HOUR);
    assert!(record().status.success());
    assert!(finished().contains("deleted 1 build caches"));
    assert!(!cache.exists());

    std::fs::write(t.root().join("house-builds.toml"), b"cache = 1\n").unwrap();
    let misspelt = t.prune(&[]);
    assert_eq!(misspelt.status.code(), Some(2));
    assert!(text(&misspelt.stderr).contains("house-builds.toml"), "{}", text(&misspelt.stderr));
}
