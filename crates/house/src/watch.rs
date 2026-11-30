// Copyright 2026 Mark Alan Boykin
// SPDX-License-Identifier: MPL-2.0

//! `house watch`: runs a command in one build directory under a free-space
//! floor, and stops only that command's process tree when the floor is
//! crossed (long-runs D22). The command gets `CARGO_TARGET_DIR` and
//! `CARGO_BUILD_BUILD_DIR` set to the directory, so a hooked commit builds
//! there and not in a second one, and the frugal build settings unless the
//! caller already set them.

pub mod sys;

use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode, ExitStatus};
use std::time::{Duration, Instant};

use crate::args::Options;

const USAGE: &str = "usage: house watch --floor-gb GB --build-dir DIR [--interval SECS] -- COMMAND [ARGS]...";

/// Exit code when the floor stopped the command.
pub const FLOOR_EXIT: u8 = 3;

/// Set unless the caller's environment already sets them.
pub const FRUGAL: [(&str, &str); 4] = [
    ("CARGO_INCREMENTAL", "0"),
    ("CARGO_BUILD_JOBS", "4"),
    ("CARGO_PROFILE_DEV_DEBUG", "0"),
    ("CARGO_PROFILE_TEST_DEBUG", "0"),
];

/// A GB as `Get-PSDrive` and `df -h` count it: 2^30 bytes.
const GB: f64 = 1_073_741_824.0;
const DEFAULT_INTERVAL: Duration = Duration::from_secs(10);
/// How often the child is polled for exit between free-space reads.
const TICK: Duration = Duration::from_millis(100);

/// A parsed `house watch` command line.
#[derive(Debug, Clone, PartialEq)]
pub struct Plan {
    /// Free bytes at or below which the command is stopped.
    pub floor: u64,
    /// The one build directory, absolute.
    pub build_dir: PathBuf,
    /// Time between free-space reads.
    pub interval: Duration,
    /// The program and its arguments.
    pub command: Vec<String>,
}

/// How a watched command ended.
#[derive(Debug)]
pub enum Outcome {
    /// It exited by itself.
    Exited(ExitStatus),
    /// Free space read `free` bytes, at or below the floor, and its tree was stopped.
    Stopped {
        /// The reading that crossed the floor.
        free: u64,
    },
}

/// The `watch` command line, without `watch` itself.
pub fn run(args: &[String]) -> ExitCode {
    let plan = match parse(args) {
        Ok(plan) => plan,
        Err(e) => {
            eprintln!("house watch: {e}\n{USAGE}");
            return ExitCode::from(2);
        }
    };
    let probe = existing(&plan.build_dir);
    let read = || sys::free_bytes(&probe);
    eprintln!(
        "house watch: free {}, floor {}, build dir {}, read every {:?}",
        shown(read()),
        gb(plan.floor),
        plan.build_dir.display(),
        plan.interval
    );
    let mut cmd = Command::new(&plan.command[0]);
    cmd.args(&plan.command[1..]);
    for (key, value) in env(&plan.build_dir, |k| std::env::var_os(k).is_some()) {
        cmd.env(key, value);
    }
    let mut warned = false;
    let reader = || {
        let r = read();
        if r.is_none() && !warned {
            warned = true;
            eprintln!("house watch: could not read free space at {}; the command runs on", probe.display());
        }
        r
    };
    let outcome = supervise(&mut cmd, plan.floor, plan.interval, reader);
    let after = shown(read());
    match outcome {
        Ok(Outcome::Exited(status)) => {
            eprintln!("house watch: {status}, free {after}");
            ExitCode::from(status.code().and_then(|c| u8::try_from(c).ok()).unwrap_or(1))
        }
        Ok(Outcome::Stopped { free }) => {
            eprintln!(
                "house watch: free {} at or below the {} floor; stopped the command's process tree, free {after}",
                gb(free),
                gb(plan.floor)
            );
            ExitCode::from(FLOOR_EXIT)
        }
        Err(e) => {
            eprintln!("house watch: {}: {e}", plan.command[0]);
            ExitCode::FAILURE
        }
    }
}

/// Parses the options before `--` and takes the command after it.
///
/// # Errors
/// A missing `--`, floor, build directory or command, or a value that is
/// not a non-negative number.
pub fn parse(args: &[String]) -> Result<Plan, String> {
    let split = args.iter().position(|a| a == "--").ok_or("the command follows `--`")?;
    let o = Options::parse(&args[..split], &[], &["floor-gb", "build-dir", "interval"])?;
    let command = args[split + 1..].to_vec();
    if command.is_empty() {
        return Err("no command after `--`".into());
    }
    let floor = number(o.value("floor-gb").ok_or("--floor-gb is required")?, "--floor-gb")?;
    let build_dir = o.value("build-dir").ok_or("--build-dir is required")?;
    let build_dir = std::path::absolute(build_dir).map_err(|e| format!("--build-dir {build_dir}: {e}"))?;
    let interval = match o.value("interval") {
        Some(v) => match number(v, "--interval")? {
            s if s > 0.0 => Duration::from_secs_f64(s),
            _ => return Err("--interval must be above zero".into()),
        },
        None => DEFAULT_INTERVAL,
    };
    // Rounded down to the byte; a floor in GB never needs more.
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let floor = (floor * GB) as u64;
    Ok(Plan { floor, build_dir, interval, command })
}

fn number(text: &str, name: &str) -> Result<f64, String> {
    match text.parse::<f64>() {
        Ok(v) if v.is_finite() && v >= 0.0 => Ok(v),
        _ => Err(format!("{name} expects a non-negative number, not {text}")),
    }
}

/// What `watch` sets in the command's environment: the build directory
/// always, each frugal setting only where `present` says the caller has not.
pub fn env(build_dir: &Path, present: impl Fn(&str) -> bool) -> Vec<(&'static str, OsString)> {
    let mut out = vec![("CARGO_TARGET_DIR", build_dir.into()), ("CARGO_BUILD_BUILD_DIR", build_dir.into())];
    out.extend(FRUGAL.iter().filter(|(k, _)| !present(k)).map(|(k, v)| (*k, OsString::from(v))));
    out
}

/// `dir`, or its nearest ancestor that exists: where free space is read
/// before cargo has created the build directory.
pub fn existing(dir: &Path) -> PathBuf {
    dir.ancestors().find(|p| p.exists()).unwrap_or(dir).to_path_buf()
}

/// Runs `cmd` as its own process tree, reading free bytes with `free` once
/// every `interval`, the first one interval after the start. A reading at
/// or below `floor` stops the whole tree, which is then waited for. A
/// reading of `None` never stops it.
///
/// # Errors
/// The command could not be started, placed in its tree, stopped or waited on.
pub fn supervise(
    cmd: &mut Command,
    floor: u64,
    interval: Duration,
    mut free: impl FnMut() -> Option<u64>,
) -> std::io::Result<Outcome> {
    let mut tree = sys::Tree::spawn(cmd)?;
    let mut next = Instant::now() + interval;
    loop {
        if let Some(status) = tree.try_wait()? {
            return Ok(Outcome::Exited(status));
        }
        if Instant::now() >= next {
            next = Instant::now() + interval;
            if let Some(f) = free().filter(|f| *f <= floor) {
                tree.stop()?;
                tree.wait()?;
                return Ok(Outcome::Stopped { free: f });
            }
        }
        std::thread::sleep(TICK.min(interval));
    }
}

fn gb(bytes: u64) -> String {
    // Display only; f64 holds any disk size to the tenth of a GB.
    #[allow(clippy::cast_precision_loss)]
    let v = bytes as f64 / GB;
    format!("{v:.1} GB")
}

fn shown(bytes: Option<u64>) -> String {
    bytes.map_or_else(|| "unknown".into(), gb)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn strings(a: &[&str]) -> Vec<String> {
        a.iter().map(|s| (*s).to_string()).collect()
    }

    #[test]
    fn the_floor_and_build_dir_are_required_and_the_command_follows_the_separator() {
        let p = parse(&strings(&["--floor-gb", "500", "--build-dir", "b", "--", "cargo", "test"])).unwrap();
        assert_eq!(p.floor, 500 * 1_073_741_824);
        assert!(p.build_dir.is_absolute() && p.build_dir.ends_with("b"));
        assert_eq!(p.interval, DEFAULT_INTERVAL);
        assert_eq!(p.command, ["cargo", "test"]);
        let p = parse(&strings(&["--floor-gb=0.5", "--build-dir=b", "--interval", "1.5", "--", "x", "--", "y"])).unwrap();
        assert_eq!(p.floor, 1_073_741_824 / 2);
        assert_eq!(p.interval, Duration::from_millis(1500));
        assert_eq!(p.command, ["x", "--", "y"]);
        for bad in [
            &["--build-dir", "b", "--", "x"][..],
            &["--floor-gb", "1", "--", "x"],
            &["--floor-gb", "1", "--build-dir", "b", "--"],
            &["--floor-gb", "1", "--build-dir", "b", "x"],
            &["--floor-gb", "-1", "--build-dir", "b", "--", "x"],
            &["--floor-gb", "nan", "--build-dir", "b", "--", "x"],
            &["--floor-gb", "1", "--build-dir", "b", "--interval", "0", "--", "x"],
            &["--floor-gb", "1", "--build-dir", "b", "--bogus", "--", "x"],
        ] {
            assert!(parse(&strings(bad)).is_err(), "{bad:?}");
        }
    }

    #[test]
    fn the_build_dir_is_always_set_and_frugal_settings_only_where_unset() {
        let dir = Path::new("/b");
        let all = env(dir, |_| false);
        let keys: Vec<_> = all.iter().map(|(k, _)| *k).collect();
        assert_eq!(
            keys,
            [
                "CARGO_TARGET_DIR",
                "CARGO_BUILD_BUILD_DIR",
                "CARGO_INCREMENTAL",
                "CARGO_BUILD_JOBS",
                "CARGO_PROFILE_DEV_DEBUG",
                "CARGO_PROFILE_TEST_DEBUG"
            ]
        );
        assert_eq!(all[0].1, OsString::from("/b"));
        assert_eq!(all[3].1, OsString::from("4"));
        let some = env(dir, |k| k == "CARGO_BUILD_JOBS" || k == "CARGO_TARGET_DIR");
        let keys: Vec<_> = some.iter().map(|(k, _)| *k).collect();
        assert!(keys.contains(&"CARGO_TARGET_DIR") && !keys.contains(&"CARGO_BUILD_JOBS"));
    }

    #[test]
    fn free_space_is_read_at_the_nearest_existing_ancestor() {
        let tmp = std::env::temp_dir();
        let missing = tmp.join("house-watch-missing").join("deeper");
        assert_eq!(existing(&missing), tmp);
        assert!(sys::free_bytes(&existing(&missing)).is_some_and(|b| b > 0));
    }

    #[test]
    fn df_output_reads_the_available_column() {
        let out = "Filesystem     1024-blocks      Used Available Capacity Mounted on\n/dev/nvme0n1p2   491134104 187421296 278690512      41% /home\n";
        assert_eq!(sys::parse_df(out), Some(278_690_512 * 1024));
        assert_eq!(sys::parse_df("Filesystem 1024-blocks Used Available\n"), None);
    }
}
