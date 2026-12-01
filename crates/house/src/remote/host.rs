// Copyright 2026 Mark Alan Boykin
// SPDX-License-Identifier: MPL-2.0

//! The host's half of `house remote`: `heads` lists the commits its standing
//! clone holds, and `receive` fetches a bundle from stdin into it, checks the
//! commit out, runs the command under the `house watch` floor and prints the
//! record.

use std::fs::{File, OpenOptions};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use super::record::{self, Ending, Record, RepoEntry};
use crate::args::Options;
use crate::watch;

/// The standing tree's layout under its root (`~/lanes`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Layout {
    pub root: PathBuf,
}

impl Layout {
    /// The standing clone and worktree of `repo`.
    pub fn worktree(&self, repo: &str) -> PathBuf {
        self.root.join(repo)
    }
    /// Its one build directory, reused run after run.
    pub fn build_dir(&self, repo: &str) -> PathBuf {
        self.root.join("build").join(repo)
    }
    pub fn logs(&self) -> PathBuf {
        self.root.join("logs")
    }
    pub fn records(&self) -> PathBuf {
        self.root.join("records")
    }
    pub fn inbox(&self) -> PathBuf {
        self.root.join("inbox")
    }
    /// Held for a whole run, so the host builds one thing at a time
    /// (long-runs D5 (8)).
    pub fn run_lock(&self) -> PathBuf {
        self.root.join(".run.lock")
    }
}

/// `--root`, else `lanes` in the user's home directory.
///
/// # Errors
/// No `--root` and no home directory.
pub fn layout(o: &Options) -> Result<Layout, String> {
    if let Some(root) = o.value("root") {
        let root = std::path::absolute(root).map_err(|e| format!("--root {root}: {e}"))?;
        return Ok(Layout { root });
    }
    let user = if cfg!(windows) { "USERPROFILE" } else { "HOME" };
    let home = std::env::var_os(user).filter(|h| !h.is_empty()).ok_or(format!("{user} is not set; pass --root"))?;
    Ok(Layout { root: PathBuf::from(home).join("lanes") })
}

/// Runs git in `dir` with git's repository variables cleared; its trimmed
/// stdout.
///
/// # Errors
/// Git could not start or failed; the message carries its stderr.
pub fn git(dir: &Path, args: &[&str]) -> Result<String, String> {
    let mut cmd = Command::new("git");
    crate::resolved::elsewhere(&mut cmd).current_dir(dir).args(args).stdin(Stdio::null());
    let out = cmd.output().map_err(|e| format!("git {}: {e}", args.join(" ")))?;
    if !out.status.success() {
        return Err(format!("git {}: {}", args.join(" "), String::from_utf8_lossy(&out.stderr).trim()));
    }
    Ok(String::from_utf8_lossy(&out.stdout).trim().to_string())
}

/// Paths `git status --porcelain` lists in `dir`: changed tracked files and
/// untracked ones, ignored ones not counted.
///
/// # Errors
/// Git failed.
pub fn dirty_count(dir: &Path) -> Result<u64, String> {
    Ok(git(dir, &["status", "--porcelain"])?.lines().filter(|l| !l.is_empty()).count() as u64)
}

/// `house remote heads --repo NAME [--root DIR]`: one commit per line for
/// each ref the standing clone holds under `refs/lanes/`, nothing when there
/// is no clone yet.
///
/// # Errors
/// A bad repository name, or git failed on an existing clone.
pub fn heads(args: &[String]) -> Result<(), String> {
    let o = Options::parse(args, &[], &["repo", "root"])?;
    let repo = super::checked_name(o.value("repo").ok_or("--repo is required")?)?;
    let dir = layout(&o)?.worktree(repo);
    if dir.join(".git").exists() {
        let out = git(&dir, &["for-each-ref", "--format=%(objectname)", "refs/lanes/"])?;
        println!("{out}");
    }
    Ok(())
}

/// A parsed `receive` command line.
#[derive(Debug)]
struct Receive {
    layout: Layout,
    repo: String,
    branch: String,
    commit: String,
    bundle_bytes: u64,
    plan: watch::Plan,
    floor_gb: f64,
}

fn parse_receive(args: &[String]) -> Result<Receive, String> {
    let split = args.iter().position(|a| a == "--").ok_or("the command follows `--`")?;
    let o = Options::parse(
        &args[..split],
        &[],
        &["repo", "branch", "commit", "bundle-bytes", "floor-gb", "interval", "root"],
    )?;
    let need = |k: &str| o.value(k).ok_or_else(|| format!("--{k} is required"));
    let layout = layout(&o)?;
    let repo = super::checked_name(need("repo")?)?.to_string();
    let branch = need("branch")?.to_string();
    let commit = need("commit")?.to_string();
    if commit.len() < 40 || !commit.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err(format!("--commit {commit} is not a full commit id"));
    }
    let bundle_bytes = o.value("bundle-bytes").map_or(Ok(0), |v| v.parse::<u64>().map_err(|_| format!("--bundle-bytes {v}")))?;
    let floor = need("floor-gb")?;
    let floor_gb: f64 = floor.parse().map_err(|_| format!("--floor-gb {floor}"))?;
    let mut watch_args = vec!["--floor-gb".to_string(), floor.to_string(), "--build-dir".into()];
    watch_args.push(layout.build_dir(&repo).to_string_lossy().into_owned());
    if let Some(i) = o.value("interval") {
        watch_args.extend(["--interval".to_string(), i.to_string()]);
    }
    watch_args.extend(args[split..].iter().cloned());
    let plan = watch::parse(&watch_args)?;
    Ok(Receive { layout, repo, branch, commit, bundle_bytes, plan, floor_gb })
}

/// `house remote receive`: see the module doc. Prints the record on stdout
/// and returns the command's exit code (3 when the floor stopped it).
///
/// # Errors
/// Anything before the command starts: arguments, the lock, the bundle,
/// the fetch, the checkout. No record is printed then.
pub fn receive(args: &[String]) -> Result<u8, String> {
    let r = parse_receive(args)?;
    let l = &r.layout;
    for dir in [l.root.clone(), l.logs(), l.records(), l.inbox(), l.build_dir(&r.repo)] {
        std::fs::create_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    }
    let lock = OpenOptions::new().create(true).truncate(false).write(true).open(l.run_lock()).map_err(|e| e.to_string())?;
    if lock.try_lock().is_err() {
        return Err(format!("another run holds {}; the host builds one thing at a time", l.run_lock().display()));
    }
    let worktree = l.worktree(&r.repo);
    if !worktree.join(".git").exists() {
        git(&l.root, &["init", "-q", &r.repo])?;
    }
    let (bundle, bundle_bytes) = fetch_bundle(&r, &worktree)?;
    let at = git(&worktree, &["rev-parse", "--verify", &format!("{}^{{commit}}", r.commit)])
        .map_err(|_| format!("the host has no commit {} after the fetch", r.commit))?;
    git(&worktree, &["checkout", "-q", "--force", "--detach", &at])?;
    // Ignored files go too: a lock left by the last run would stop this
    // one resolving fresh.
    git(&worktree, &["clean", "-q", "-ffdx"])?;
    let dirty_before = dirty_count(&worktree)?;
    let stamp = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs());
    let log_path = l.logs().join(format!("{}-{stamp}.log", r.repo));
    let (ending, wall, free_before, free_after) = run(&r.plan, &worktree, &log_path)?;
    let log = std::fs::read_to_string(&log_path).unwrap_or_default();
    let (counts, results) = record::parse_tests(&log);
    let entry = RepoEntry {
        name: r.repo.clone(),
        branch: r.branch.clone(),
        commit: at,
        bundle,
        bundle_bytes,
        dirty_before,
        dirty_after: dirty_count(&worktree)?,
    };
    let rec = Record {
        host: hostname(),
        started_unix: stamp,
        repos: vec![entry],
        worktree: worktree.to_string_lossy().into_owned(),
        build_dir: r.plan.build_dir.to_string_lossy().into_owned(),
        command: r.plan.command.clone(),
        floor_gb: r.floor_gb,
        ending,
        wall_s: wall.as_secs_f64(),
        build_dir_bytes: record::dir_bytes(&r.plan.build_dir),
        free_before,
        free_after,
        counts,
        results,
        log: log_path.to_string_lossy().into_owned(),
    };
    let text = rec.to_json().pretty();
    let path = l.records().join(format!("{}-{stamp}.json", r.repo));
    std::fs::write(&path, format!("{text}\n")).map_err(|e| format!("{}: {e}", path.display()))?;
    println!("{text}");
    drop(lock);
    Ok(match ending {
        Ending::Exited(code) => code.and_then(|c| u8::try_from(c).ok()).unwrap_or(1),
        Ending::Stopped => watch::FLOOR_EXIT,
    })
}

/// Reads `--bundle-bytes` bytes from stdin into the inbox, checks and
/// fetches it into `refs/lanes/<branch>`, and deletes it. Returns the
/// bundle's kind and size.
fn fetch_bundle(r: &Receive, worktree: &Path) -> Result<(String, u64), String> {
    if r.bundle_bytes == 0 {
        return Ok(("none".into(), 0));
    }
    let path = r.layout.inbox().join(format!("{}-{}.bundle", r.repo, std::process::id()));
    let mut bytes = Vec::new();
    std::io::stdin().lock().take(r.bundle_bytes).read_to_end(&mut bytes).map_err(|e| format!("stdin: {e}"))?;
    if bytes.len() as u64 != r.bundle_bytes {
        return Err(format!("the bundle arrived short: {} of {} bytes", bytes.len(), r.bundle_bytes));
    }
    let header = record::parse_bundle_header(&bytes)?;
    std::fs::write(&path, &bytes).map_err(|e| format!("{}: {e}", path.display()))?;
    let bundle = path.to_string_lossy().into_owned();
    let refspec = format!("+refs/heads/{0}:refs/lanes/{0}", r.branch);
    let fetched = git(worktree, &["bundle", "verify", "-q", &bundle]).and_then(|_| git(worktree, &["fetch", "-q", &bundle, &refspec]));
    let _ = std::fs::remove_file(&path);
    fetched?;
    let kind = if header.prerequisites.is_empty() { "full" } else { "incremental" };
    Ok((kind.into(), r.bundle_bytes))
}

/// Runs the plan's command in `dir` under the floor, its stdout and stderr
/// into one log file, which a second thread copies to this process's
/// stderr as it grows.
fn run(plan: &watch::Plan, dir: &Path, log_path: &Path) -> Result<(Ending, Duration, Option<u64>, Option<u64>), String> {
    let log = File::create(log_path).map_err(|e| format!("{}: {e}", log_path.display()))?;
    let err = log.try_clone().map_err(|e| e.to_string())?;
    let mut cmd = Command::new(&plan.command[0]);
    cmd.args(&plan.command[1..]).current_dir(dir).stdin(Stdio::null()).stdout(log).stderr(err);
    for (key, value) in watch::env(&plan.build_dir, |k| std::env::var_os(k).is_some()) {
        cmd.env(key, value);
    }
    let probe = watch::existing(&plan.build_dir);
    let free_before = watch::sys::free_bytes(&probe);
    let done = Arc::new(AtomicBool::new(false));
    let tail = std::thread::spawn({
        let done = Arc::clone(&done);
        let path = log_path.to_path_buf();
        move || copy_growing(&path, &done)
    });
    let start = Instant::now();
    let outcome = watch::supervise(&mut cmd, plan.floor, plan.interval, || watch::sys::free_bytes(&probe));
    let wall = start.elapsed();
    done.store(true, Ordering::SeqCst);
    let _ = tail.join();
    let ending = match outcome.map_err(|e| format!("{}: {e}", plan.command[0]))? {
        watch::Outcome::Exited(status) => Ending::Exited(status.code()),
        watch::Outcome::Stopped { .. } => Ending::Stopped,
    };
    Ok((ending, wall, free_before, watch::sys::free_bytes(&probe)))
}

/// Copies `path` to stderr as it grows, until `done` and nothing is left.
fn copy_growing(path: &Path, done: &AtomicBool) {
    let Ok(mut file) = File::open(path) else { return };
    let mut buf = Vec::new();
    loop {
        let finished = done.load(Ordering::SeqCst);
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
