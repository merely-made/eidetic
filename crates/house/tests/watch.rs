// Copyright 2026 Mark Alan Boykin
// SPDX-License-Identifier: MPL-2.0

//! `house watch` against real process trees. The stand-in for cargo is this
//! test binary copied to a file named `cargo`: run as `cargo sleeper
//! --exact` with `HOUSE_WATCH_TICK` set, its `sleeper` test ticks a counter
//! file until killed, and with `HOUSE_WATCH_SPAWN` set it first starts a
//! grandchild of itself ticking another.

use std::fs::File;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

const TICK: &str = "HOUSE_WATCH_TICK";
const SPAWN: &str = "HOUSE_WATCH_SPAWN";
const EXIT: &str = "HOUSE_WATCH_EXIT";
const ENV_OUT: &str = "HOUSE_WATCH_ENV_OUT";

/// Does nothing in an ordinary run; the stand-in's body when `TICK` is set.
#[test]
fn sleeper() {
    if let Some(code) = std::env::var_os(EXIT) {
        std::process::exit(code.to_string_lossy().parse().unwrap());
    }
    let Some(tick) = std::env::var_os(TICK) else { return };
    if let Some(out) = std::env::var_os(ENV_OUT) {
        let seen: Vec<String> = ["CARGO_TARGET_DIR", "CARGO_BUILD_BUILD_DIR", "CARGO_BUILD_JOBS", "CARGO_INCREMENTAL"]
            .iter()
            .map(|k| format!("{k}={}", std::env::var(k).unwrap_or_default()))
            .collect();
        std::fs::write(out, seen.join("\n")).unwrap();
    }
    let _grandchild = std::env::var_os(SPAWN).map(|g| {
        Command::new(std::env::current_exe().unwrap())
            .args(["sleeper", "--exact"])
            .env(TICK, g)
            .env_remove(SPAWN)
            .env_remove(ENV_OUT)
            .stdout(Stdio::null())
            .spawn()
            .unwrap()
    });
    for n in 1..=600u32 {
        std::fs::write(&tick, n.to_string()).unwrap();
        std::thread::sleep(Duration::from_millis(100));
    }
}

/// A fresh directory under the system temp dir, removed on drop.
struct Tree(PathBuf);

impl Tree {
    fn new(name: &str) -> Tree {
        let dir = std::env::temp_dir().join(format!("house-watch-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        Tree(dir)
    }

    /// This test binary copied to `<dir>/bin/cargo`.
    fn cargo(&self) -> PathBuf {
        let bin = self.0.join("bin");
        std::fs::create_dir_all(&bin).unwrap();
        let cargo = bin.join(format!("cargo{}", std::env::consts::EXE_SUFFIX));
        std::fs::copy(std::env::current_exe().unwrap(), &cargo).unwrap();
        cargo
    }
}

impl Drop for Tree {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// The counter in a tick file; 0 before the first tick.
fn count(path: &Path) -> u32 {
    for _ in 0..20 {
        match std::fs::read_to_string(path) {
            Ok(text) => {
                if let Ok(n) = text.trim().parse() {
                    return n;
                }
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return 0,
            Err(_) => {}
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    panic!("{} never read as a number", path.display());
}

fn ticking(path: &Path) -> bool {
    let before = count(path);
    std::thread::sleep(Duration::from_millis(1000));
    count(path) > before
}

fn wait_for_tick(path: &Path) {
    let start = Instant::now();
    while count(path) == 0 {
        assert!(start.elapsed() < Duration::from_secs(20), "{} never ticked", path.display());
        std::thread::sleep(Duration::from_millis(50));
    }
}

/// A stand-in cargo started outside `house watch`, in another directory,
/// already ticking.
fn outside(t: &Tree, cargo: &Path) -> (Child, PathBuf) {
    let dir = t.0.join("elsewhere");
    std::fs::create_dir_all(&dir).unwrap();
    let tick = t.0.join("outside.tick");
    let child = Command::new(cargo)
        .args(["sleeper", "--exact"])
        .current_dir(&dir)
        .env(TICK, &tick)
        .stdout(Stdio::null())
        .spawn()
        .unwrap();
    wait_for_tick(&tick);
    (child, tick)
}

fn house(args: &[&str], cargo: &Path) -> Command {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_house"));
    cmd.arg("watch").args(args).arg("--").arg(cargo).args(["sleeper", "--exact"]);
    cmd
}

/// The control D22 asks for: a cargo started outside `house watch`, in
/// another directory, survives a triggered stop, and the watched tree goes.
#[test]
fn a_crossed_floor_stops_the_watched_tree_and_nothing_else() {
    let t = Tree::new("floor");
    let cargo = t.cargo();
    let (child_tick, grandchild_tick) = (t.0.join("child.tick"), t.0.join("grandchild.tick"));
    let (mut outside, outside_tick) = outside(&t, &cargo);

    let build = t.0.join("build");
    let env_out = t.0.join("env.txt");
    // A file, not a pipe: a surviving grandchild holding a pipe would keep
    // the run from returning until it ended by itself.
    let log = t.0.join("house.log");
    // A floor far above any disk's free space is crossed at the first read.
    let status = house(&["--floor-gb", "1000000000", "--build-dir", build.to_str().unwrap(), "--interval", "3"], &cargo)
        .current_dir(&t.0)
        .env(TICK, &child_tick)
        .env(SPAWN, &grandchild_tick)
        .env(ENV_OUT, &env_out)
        .env("CARGO_BUILD_JOBS", "2")
        .env_remove("CARGO_INCREMENTAL")
        .stdout(Stdio::null())
        .stderr(File::create(&log).unwrap())
        .status()
        .unwrap();
    let err = std::fs::read_to_string(&log).unwrap();
    assert_eq!(status.code(), Some(3), "{err}");
    assert!(err.contains("stopped the command's process tree"), "{err}");

    assert!(count(&child_tick) > 0 && count(&grandchild_tick) > 0, "the watched tree had started");
    assert!(!ticking(&child_tick), "the watched child is gone");
    assert!(!ticking(&grandchild_tick), "the watched grandchild is gone");
    assert!(ticking(&outside_tick), "the outside cargo still runs");
    assert!(outside.try_wait().unwrap().is_none(), "the outside cargo has not exited");
    outside.kill().unwrap();
    outside.wait().unwrap();

    // The build directory is set; a frugal setting the caller made is kept.
    let seen = std::fs::read_to_string(&env_out).unwrap();
    let dir = build.display().to_string();
    assert!(seen.contains(&format!("CARGO_TARGET_DIR={dir}\n")), "{seen}");
    assert!(seen.contains(&format!("CARGO_BUILD_BUILD_DIR={dir}\n")), "{seen}");
    assert!(seen.contains("CARGO_BUILD_JOBS=2\n") && seen.contains("CARGO_INCREMENTAL=0"), "{seen}");
}

/// D25: on Windows the job ends with its handle, so `house watch` killed
/// alone (no tree kill) takes its tree with it, and nothing else.
#[cfg(windows)]
#[test]
fn killing_house_watch_alone_ends_its_tree() {
    let t = Tree::new("orphan");
    let cargo = t.cargo();
    let (child_tick, grandchild_tick) = (t.0.join("child.tick"), t.0.join("grandchild.tick"));
    let (mut outside, outside_tick) = outside(&t, &cargo);
    let build = t.0.join("build");
    let mut watch = house(&["--floor-gb", "0", "--build-dir", build.to_str().unwrap(), "--interval", "60"], &cargo)
        .env(TICK, &child_tick)
        .env(SPAWN, &grandchild_tick)
        .stdout(Stdio::null())
        .stderr(File::create(t.0.join("house.log")).unwrap())
        .spawn()
        .unwrap();
    wait_for_tick(&child_tick);
    wait_for_tick(&grandchild_tick);
    let pid = watch.id().to_string();
    let killed = Command::new("taskkill").args(["/F", "/PID", &pid]).output().unwrap();
    assert!(killed.status.success(), "{}", String::from_utf8_lossy(&killed.stderr));
    watch.wait().unwrap();

    assert!(!ticking(&child_tick), "the watched child is gone");
    assert!(!ticking(&grandchild_tick), "the watched grandchild is gone");
    assert!(ticking(&outside_tick), "the outside cargo still runs");
    assert!(outside.try_wait().unwrap().is_none(), "the outside cargo has not exited");
    outside.kill().unwrap();
    outside.wait().unwrap();
}

#[test]
fn a_command_under_the_floor_keeps_its_exit_code() {
    let t = Tree::new("exit");
    let cargo = t.cargo();
    let build = t.0.join("build");
    let out = house(&["--floor-gb", "0", "--build-dir", build.to_str().unwrap(), "--interval", "0.2"], &cargo)
        .env(EXIT, "7")
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(7), "{}", String::from_utf8_lossy(&out.stderr));
    let bad = Command::new(env!("CARGO_BIN_EXE_house")).args(["watch", "--floor-gb", "1", "--", "x"]).output().unwrap();
    assert_eq!(bad.status.code(), Some(2));
}
