// Copyright 2026 Mark Alan Boykin
// SPDX-License-Identifier: MPL-2.0

//! The detached run on the host (long-runs D33): `receive` starts
//! `house remote run` in a session of its own, its stdin the held run lock
//! and its stdout and stderr the run's log, so the run, its floor and the
//! lock outlive the ssh connection that started it. It fetches the bundle,
//! checks the commit out, runs the command under the `house watch` floor
//! and writes `records/<id>.json`, or `records/<id>.error` when it could
//! not run.

use std::fs::{File, OpenOptions};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

use super::host::{Layout, dirty_count, git, layout};
use super::record::{self, Ending, Record, RepoEntry};
use crate::args::Options;
use crate::watch;

/// A parsed `receive` or `run` command line.
#[derive(Debug, Clone)]
pub struct Job {
    pub layout: Layout,
    pub repo: String,
    pub branch: String,
    pub commit: String,
    /// `receive`: the bundle's size on stdin, 0 for none.
    pub bundle_bytes: u64,
    /// `run`: the run's id and its bundle in the inbox, if any.
    pub id: Option<String>,
    pub bundle: Option<PathBuf>,
    pub plan: watch::Plan,
    pub floor: String,
    pub interval: Option<String>,
}

const VALUED: [&str; 9] = ["repo", "branch", "commit", "bundle-bytes", "floor-gb", "interval", "root", "id", "bundle"];

/// Parses `receive`'s or `run`'s options before `--` and the command after.
///
/// # Errors
/// A missing option or command, a bad name or commit id.
pub fn parse(args: &[String]) -> Result<Job, String> {
    let split = args.iter().position(|a| a == "--").ok_or("the command follows `--`")?;
    let o = Options::parse(&args[..split], &[], &VALUED)?;
    let need = |k: &str| o.value(k).ok_or_else(|| format!("--{k} is required"));
    let layout = layout(&o)?;
    let repo = super::checked_name(need("repo")?)?.to_string();
    let commit = need("commit")?.to_string();
    if commit.len() < 40 || !commit.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err(format!("--commit {commit} is not a full commit id"));
    }
    let bundle_bytes = o.value("bundle-bytes").map_or(Ok(0), |v| v.parse::<u64>().map_err(|_| format!("--bundle-bytes {v}")))?;
    let floor = need("floor-gb")?.to_string();
    let mut watch_args = vec!["--floor-gb".to_string(), floor.clone(), "--build-dir".into()];
    watch_args.push(layout.build_dir(&repo).to_string_lossy().into_owned());
    let interval = o.value("interval").map(str::to_string);
    if let Some(i) = &interval {
        watch_args.extend(["--interval".to_string(), i.clone()]);
    }
    watch_args.extend(args[split..].iter().cloned());
    let plan = watch::parse(&watch_args)?;
    let id = o.value("id").map(|i| super::checked_name(i).map(str::to_string)).transpose()?;
    Ok(Job {
        repo,
        branch: need("branch")?.to_string(),
        commit,
        bundle_bytes,
        id,
        bundle: o.value("bundle").map(PathBuf::from),
        plan,
        floor,
        interval,
        layout,
    })
}

/// `run`'s arguments for `job` under `id`, its bundle at `bundle`.
pub fn run_args(job: &Job, id: &str, bundle: Option<&Path>) -> Vec<String> {
    let mut a: Vec<String> = ["remote", "run", "--id", id, "--repo", &job.repo, "--branch", &job.branch, "--commit", &job.commit]
        .map(String::from)
        .to_vec();
    a.extend(["--root".to_string(), job.layout.root.to_string_lossy().into_owned(), "--floor-gb".into(), job.floor.clone()]);
    if let Some(b) = bundle {
        a.extend(["--bundle".to_string(), b.to_string_lossy().into_owned()]);
    }
    if let Some(i) = &job.interval {
        a.extend(["--interval".to_string(), i.clone()]);
    }
    a.push("--".into());
    a.extend(job.plan.command.iter().cloned());
    a
}

/// Starts `house remote run` detached: a session of its own on Unix, its
/// stdin `lock` (so the run lock is held as long as it lives) and its
/// stdout and stderr appended to `log`.
///
/// # Errors
/// This executable, the log or the lock could not be opened, or the run
/// could not start.
pub fn spawn(args: &[String], lock: &File, log: &Path) -> Result<Child, String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let out = OpenOptions::new().append(true).open(log).map_err(|e| format!("{}: {e}", log.display()))?;
    let err = out.try_clone().map_err(|e| e.to_string())?;
    let held = lock.try_clone().map_err(|e| e.to_string())?;
    let mut cmd = Command::new(exe);
    cmd.args(args).stdin(held).stdout(out).stderr(err);
    detach(&mut cmd);
    cmd.spawn().map_err(|e| format!("house remote run: {e}"))
}

#[cfg(unix)]
fn detach(cmd: &mut Command) {
    use std::os::unix::process::CommandExt;
    unsafe extern "C" {
        fn setsid() -> i32;
    }
    // SAFETY: `setsid` is async-signal-safe and touches no memory; it runs
    // in the forked child before exec.
    unsafe {
        cmd.pre_exec(|| {
            if setsid() == -1 {
                return Err(std::io::Error::last_os_error());
            }
            Ok(())
        });
    }
}

/// Windows hosts are not targets (D33): there the run is an ordinary child.
#[cfg(not(unix))]
fn detach(_cmd: &mut Command) {}

/// `house remote run`: the detached body. Its errors go to the log and to
/// `records/<id>.error`.
pub fn run(args: &[String]) -> u8 {
    let job = match parse(args) {
        Ok(job) => job,
        Err(e) => {
            eprintln!("house remote run: {e}");
            return 2;
        }
    };
    let Some(id) = job.id.clone() else {
        eprintln!("house remote run: --id is required");
        return 2;
    };
    match execute(&job, &id) {
        Ok(code) => code,
        Err(e) => {
            eprintln!("house remote run: {e}");
            let _ = std::fs::write(job.layout.records().join(format!("{id}.error")), format!("{e}\n"));
            2
        }
    }
}

fn execute(job: &Job, id: &str) -> Result<u8, String> {
    let l = &job.layout;
    let worktree = l.worktree(&job.repo);
    if !worktree.join(".git").exists() {
        git(&l.root, &["init", "-q", &job.repo])?;
    }
    let (kind, bundle_bytes) = match &job.bundle {
        Some(path) => fetch(job, &worktree, path)?,
        None => ("none".to_string(), 0),
    };
    let at = git(&worktree, &["rev-parse", "--verify", &format!("{}^{{commit}}", job.commit)])
        .map_err(|_| format!("the host has no commit {} after the fetch", job.commit))?;
    git(&worktree, &["checkout", "-q", "--force", "--detach", &at])?;
    // Ignored files go too: a lock left by the last run would stop this
    // one resolving fresh.
    git(&worktree, &["clean", "-q", "-ffdx"])?;
    let dirty_before = dirty_count(&worktree)?;
    let log_path = l.log(id);
    let started = super::host::id_parts(&job.repo, id).map_or(0, |(s, _)| s);
    let (ending, wall, free_before, free_after) = command(&job.plan, &worktree, &log_path)?;
    let log = std::fs::read_to_string(&log_path).unwrap_or_default();
    let (counts, results) = record::parse_tests(&log);
    let entry = RepoEntry {
        name: job.repo.clone(),
        branch: job.branch.clone(),
        commit: at,
        bundle: kind,
        bundle_bytes,
        dirty_before,
        dirty_after: dirty_count(&worktree)?,
    };
    let rec = Record {
        host: hostname(),
        started_unix: started,
        repos: vec![entry],
        worktree: worktree.to_string_lossy().into_owned(),
        build_dir: job.plan.build_dir.to_string_lossy().into_owned(),
        command: job.plan.command.clone(),
        floor_gb: job.floor.parse().unwrap_or(0.0),
        ending,
        wall_s: wall.as_secs_f64(),
        build_dir_bytes: record::dir_bytes(&job.plan.build_dir),
        free_before,
        free_after,
        counts,
        results,
        log: log_path.to_string_lossy().into_owned(),
    };
    let path = l.record(id);
    // Written whole then renamed, so a reader never sees half a record.
    let part = path.with_extension("part");
    std::fs::write(&part, format!("{}\n", rec.to_json().pretty())).map_err(|e| format!("{}: {e}", part.display()))?;
    std::fs::rename(&part, &path).map_err(|e| format!("{}: {e}", path.display()))?;
    Ok(match ending {
        Ending::Exited(code) => code.and_then(|c| u8::try_from(c).ok()).unwrap_or(1),
        Ending::Stopped => watch::FLOOR_EXIT,
    })
}

/// Verifies and fetches the bundle into `refs/lanes/<branch>`, then deletes
/// it. Returns its kind and size.
fn fetch(job: &Job, worktree: &Path, path: &Path) -> Result<(String, u64), String> {
    let mut head = Vec::new();
    File::open(path).and_then(|f| f.take(64 * 1024).read_to_end(&mut head)).map_err(|e| format!("{}: {e}", path.display()))?;
    let header = record::parse_bundle_header(&head)?;
    let bytes = std::fs::metadata(path).map_or(0, |m| m.len());
    let bundle = path.to_string_lossy().into_owned();
    let refspec = format!("+refs/heads/{0}:refs/lanes/{0}", job.branch);
    let fetched = git(worktree, &["bundle", "verify", "-q", &bundle]).and_then(|_| git(worktree, &["fetch", "-q", &bundle, &refspec]));
    let _ = std::fs::remove_file(path);
    fetched?;
    let kind = if header.prerequisites.is_empty() { "full" } else { "incremental" };
    Ok((kind.into(), bytes))
}

/// Runs the plan's command in `dir` under the floor, its stdout and stderr
/// appended to the run's log.
fn command(plan: &watch::Plan, dir: &Path, log_path: &Path) -> Result<(Ending, Duration, Option<u64>, Option<u64>), String> {
    let log = OpenOptions::new().append(true).create(true).open(log_path).map_err(|e| format!("{}: {e}", log_path.display()))?;
    let err = log.try_clone().map_err(|e| e.to_string())?;
    let mut cmd = Command::new(&plan.command[0]);
    cmd.args(&plan.command[1..]).current_dir(dir).stdin(Stdio::null()).stdout(log).stderr(err);
    for (key, value) in watch::env(&plan.build_dir, |k| std::env::var_os(k).is_some()) {
        cmd.env(key, value);
    }
    let probe = watch::existing(&plan.build_dir);
    let free_before = watch::sys::free_bytes(&probe);
    let start = Instant::now();
    let outcome = watch::supervise(&mut cmd, plan.floor, plan.interval, || watch::sys::free_bytes(&probe));
    let wall = start.elapsed();
    let ending = match outcome.map_err(|e| format!("{}: {e}", plan.command[0]))? {
        watch::Outcome::Exited(status) => Ending::Exited(status.code()),
        watch::Outcome::Stopped { .. } => Ending::Stopped,
    };
    Ok((ending, wall, free_before, watch::sys::free_bytes(&probe)))
}

/// Copies `path` to stderr from byte `from` as it grows, until `done()`
/// says the run is over and nothing is left. Write errors are ignored: a
/// dropped connection must not stop the caller.
pub fn follow(path: &Path, from: u64, mut done: impl FnMut() -> bool) {
    let Ok(mut file) = File::open(path) else { return };
    let _ = std::io::Seek::seek(&mut file, std::io::SeekFrom::Start(from));
    let mut buf = Vec::new();
    loop {
        let finished = done();
        buf.clear();
        if file.read_to_end(&mut buf).is_ok() && !buf.is_empty() {
            let _ = std::io::stderr().write_all(&buf);
        } else if finished {
            return;
        }
        std::thread::sleep(Duration::from_millis(250));
    }
}

fn hostname() -> String {
    if let Some(name) = std::env::var_os(if cfg!(windows) { "COMPUTERNAME" } else { "HOSTNAME" }) {
        return name.to_string_lossy().into_owned();
    }
    Command::new("hostname")
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .ok()
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "unknown".into())
}
