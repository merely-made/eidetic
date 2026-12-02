// Copyright 2026 Mark Alan Boykin
// SPDX-License-Identifier: MPL-2.0

//! `house resolved record | push | show`: what cargo resolved for a commit,
//! kept as a git note under `refs/notes/resolved` since no Cargo.lock is
//! tracked. A port of the family's `record-resolved.sh`.

use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode, Stdio};

use crate::notes;

/// The notes ref, without `refs/notes/`.
pub const REF: &str = "resolved";
/// Set in `git push`'s environment so the pre-push hook does not recurse.
pub const PUSHING: &str = "RESOLVED_NOTES_PUSH";

const USAGE: &str = "usage: house resolved record | push | show <commit> [--write [--force]]";

/// The `resolved` command line, without `resolved` itself.
pub fn run(args: &[String]) -> ExitCode {
    match args.first().map(String::as_str) {
        Some("record") if args.len() == 1 => {
            record();
            // Here and not in `record`, which the pre-push hook also calls.
            crate::checkouts::daily();
            ExitCode::SUCCESS
        }
        Some("push") if args.len() == 1 => {
            push();
            ExitCode::SUCCESS
        }
        Some("show") => match show(&args[1..]) {
            Ok(()) => ExitCode::SUCCESS,
            Err(Failure::Usage) => usage(),
            Err(Failure::Message(m)) => {
                eprintln!("house resolved show: {m}");
                ExitCode::FAILURE
            }
        },
        _ => usage(),
    }
}

fn usage() -> ExitCode {
    eprintln!("{USAGE}");
    ExitCode::from(2)
}

enum Failure {
    Usage,
    Message(String),
}

fn git() -> Command {
    Command::new("git")
}

/// Git's repository variables. A hook runs with them naming its own
/// repository, and a git call in another directory would follow them back.
const REPO_ENV: [&str; 5] = ["GIT_DIR", "GIT_WORK_TREE", "GIT_INDEX_FILE", "GIT_COMMON_DIR", "GIT_OBJECT_DIRECTORY"];

/// Clears git's repository variables, for a call aimed at another directory.
pub(crate) fn elsewhere(cmd: &mut Command) -> &mut Command {
    for var in REPO_ENV {
        cmd.env_remove(var);
    }
    cmd
}

/// Runs git quietly; its stdout when it succeeded.
pub(crate) fn git_out(args: &[&str], dir: Option<&Path>) -> Option<Vec<u8>> {
    let mut cmd = git();
    cmd.args(args).stdin(Stdio::null()).stderr(Stdio::null());
    if let Some(dir) = dir {
        elsewhere(&mut cmd).current_dir(dir);
    }
    let out = cmd.output().ok()?;
    out.status.success().then_some(out.stdout)
}

fn git_ok(args: &[&str]) -> bool {
    git_out(args, None).is_some()
}

pub(crate) fn toplevel() -> Option<PathBuf> {
    let out = git_out(&["rev-parse", "--show-toplevel"], None)?;
    let text = String::from_utf8(out).ok()?;
    Some(PathBuf::from(text.trim_end_matches(['\n', '\r'])))
}

/// Directory prefixes (empty for root, else `<dir>/`) of every tracked `Cargo.toml`.
fn tracked_manifest_dirs(root: &Path) -> Vec<String> {
    let Some(out) = git_out(&["ls-files", "-z", "--", "Cargo.toml", "*/Cargo.toml"], Some(root)) else {
        return Vec::new();
    };
    let mut dirs: Vec<String> = out
        .split(|b| *b == 0)
        .filter_map(|p| std::str::from_utf8(p).ok())
        .filter_map(|p| p.strip_suffix("Cargo.toml"))
        .map(str::to_string)
        .collect();
    dirs.sort();
    dirs
}

/// Whether `path` (relative to repo root, `/`-separated) can alter Cargo resolution.
pub fn is_cargo_input(path: &str) -> bool {
    let name = path.rsplit('/').next().unwrap_or(path);
    name == "Cargo.toml"
        || name == "Cargo.lock"
        || name == "rust-toolchain"
        || name == "rust-toolchain.toml"
        || path.ends_with(".rs")
        || path.starts_with(".cargo/")
        || path.contains("/.cargo/")
}

/// Whether `HEAD` has no single parent or changed any Cargo/Rust input since `HEAD~1`.
fn cargo_inputs_changed(root: &Path) -> bool {
    // Merge commits have `HEAD^2`: recompute rather than taking one parent's note.
    if git_out(&["rev-parse", "-q", "--verify", "HEAD^2"], Some(root)).is_some() {
        return true;
    }
    let Some(out) = git_out(&["diff-tree", "--no-commit-id", "--name-only", "-r", "-z", "HEAD~1", "HEAD"], Some(root))
    else {
        return true;
    };
    out.split(|b| *b == 0)
        .filter(|p| !p.is_empty())
        .any(|p| std::str::from_utf8(p).map_or(true, is_cargo_input))
}

/// Whether `member_dir` (without trailing `/`) matches `pattern` under `ws_dir`.
fn matches_member(ws_dir: &str, pattern: &str, member_dir: &str) -> bool {
    let full = format!("{ws_dir}{}", pattern.trim_end_matches('/'));
    if let Some(prefix) = full.strip_suffix("/*") {
        let want = format!("{prefix}/");
        member_dir.strip_prefix(&want).is_some_and(|rest| !rest.is_empty() && !rest.contains('/'))
    } else {
        member_dir == full
    }
}

/// Tracked manifest directories (`""` or `"sub/"`) that own their own `Cargo.lock`.
pub fn workspace_roots(root: &Path, dirs: &[String]) -> Vec<String> {
    let mut parsed: Vec<(&str, toml::Table)> = Vec::new();
    for dir in dirs {
        let Ok(text) = std::fs::read_to_string(root.join(format!("{dir}Cargo.toml"))) else { continue };
        let Ok(table) = text.parse::<toml::Table>() else { continue };
        parsed.push((dir.as_str(), table));
    }
    let mut claimed: Vec<(&str, Vec<String>, Vec<String>)> = Vec::new();
    for (dir, table) in &parsed {
        if let Some(ws) = table.get("workspace").and_then(toml::Value::as_table) {
            let list = |key| -> Vec<String> {
                ws.get(key)
                    .and_then(toml::Value::as_array)
                    .map(|a| a.iter().filter_map(toml::Value::as_str).map(String::from).collect())
                    .unwrap_or_default()
            };
            claimed.push((dir, list("members"), list("exclude")));
        }
    }
    let mut roots = Vec::new();
    for (dir, table) in &parsed {
        if table.contains_key("workspace") {
            roots.push((*dir).to_string());
            continue;
        }
        let has_pkg = table
            .get("package")
            .and_then(toml::Value::as_table)
            .is_some_and(|p| p.get("version").and_then(toml::Value::as_str).is_some());
        if !has_pkg {
            continue;
        }
        let bare = dir.trim_end_matches('/');
        let in_parent = claimed.iter().any(|(ws_dir, members, exclude)| {
            bare.starts_with(ws_dir)
                && members.iter().any(|m| matches_member(ws_dir, m, bare))
                && !exclude.iter().any(|e| matches_member(ws_dir, e, bare))
        });
        if !in_parent {
            roots.push((*dir).to_string());
        }
    }
    roots
}

fn generate_missing_locks(root: &Path) {
    let dirs = tracked_manifest_dirs(root);
    for dir in workspace_roots(root, &dirs) {
        let lock = root.join(format!("{dir}Cargo.lock"));
        if lock.exists() {
            continue;
        }
        let manifest = root.join(format!("{dir}Cargo.toml"));
        let _ = Command::new("cargo")
            .args(["generate-lockfile", "--quiet", "--manifest-path"])
            .arg(&manifest)
            .current_dir(root)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
    }
}

/// The lock beside every tracked `Cargo.toml` that has one on disk, sorted
/// by path. Build output is never walked.
pub fn collect(root: &Path) -> Vec<(String, Vec<u8>)> {
    tracked_manifest_dirs(root)
        .into_iter()
        .map(|dir| format!("{dir}Cargo.lock"))
        .filter_map(|p| std::fs::read(root.join(&p)).ok().map(|b| (p, b)))
        .collect()
}

/// Attaches every lock to `HEAD`, replacing any note there. Never fails.
pub fn record() {
    let Some(root) = toplevel() else { return };
    let note_ref = format!("--ref={REF}");
    if !cargo_inputs_changed(&root)
        && let Some(parent_note) = git_out(&["notes", &note_ref, "show", "HEAD~1"], Some(&root))
        && !parent_note.is_empty()
    {
        if !attach(&root, &parent_note) {
            eprintln!("record-resolved: could not attach the note");
        }
        return;
    }
    generate_missing_locks(&root);
    let note = notes::assemble(&collect(&root));
    if note.is_empty() {
        return;
    }
    if !attach(&root, &note) {
        eprintln!("record-resolved: could not attach the note");
    }
}

fn attach(root: &Path, note: &[u8]) -> bool {
    let child = git()
        .args(["notes", &format!("--ref={REF}"), "add", "-f", "-F", "-", "HEAD"])
        .current_dir(root)
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn();
    let Ok(mut child) = child else { return false };
    let wrote = child.stdin.take().is_some_and(|mut s| s.write_all(note).is_ok());
    child.wait().is_ok_and(|s| s.success()) && wrote
}

/// Sends the notes beside the branch. Never blocks a push.
pub fn push() {
    if std::env::var_os(PUSHING).is_some_and(|v| !v.is_empty()) {
        return;
    }
    let notes_ref = format!("--ref={REF}");
    // A rebase gives a commit a new id and leaves its note behind.
    if !git_ok(&["notes", &notes_ref, "show", "HEAD"]) {
        record();
    }
    let full = format!("refs/notes/{REF}");
    if !git_ok(&["rev-parse", "-q", "--verify", &full]) {
        return;
    }
    let remote = std::env::var("PRE_COMMIT_REMOTE_NAME").ok().filter(|r| !r.is_empty());
    let remote = remote.as_deref().unwrap_or("origin");
    let local_copy = format!("refs/notes/{REF}-remote");
    match git_quiet(&["fetch", "-q", remote, &format!("+{full}:{local_copy}")], false) {
        Ok(()) => {
            let merge = ["notes", &notes_ref, "merge", "-q", "-s", "ours", &local_copy];
            if let Err(e) = git_quiet(&merge, false) {
                eprintln!("house resolved push: could not merge {full} from {remote}: {e}");
            }
        }
        // The first push to a remote finds no notes there yet.
        Err(e) if e.contains("couldn't find remote ref") => {}
        Err(e) => eprintln!("house resolved push: could not fetch {full} from {remote}: {e}"),
    }
    if let Err(e) = git_quiet(&["push", "-q", remote, &full], true) {
        eprintln!("house resolved push: could not push {full} to {remote}: {e}");
    }
}

/// Fetches `refs/notes/resolved` from `origin` without prompting and merges with `-s ours`.
fn fetch_notes_on_miss() {
    let full = format!("refs/notes/{REF}");
    let local_copy = format!("refs/notes/{REF}-remote");
    let notes_ref = format!("--ref={REF}");
    let mut cmd = git();
    cmd.args(["fetch", "-q", "origin", &format!("+{full}:{local_copy}")])
        .env("GIT_TERMINAL_PROMPT", "0")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    if cmd.status().is_ok_and(|s| s.success()) {
        if !git_ok(&["rev-parse", "-q", "--verify", &full]) {
            let _ = git_out(&["update-ref", &full, &local_copy], None);
        } else {
            let _ = git_out(
                &[
                    "-c",
                    "user.name=house",
                    "-c",
                    "user.email=house@localhost",
                    "notes",
                    &notes_ref,
                    "merge",
                    "-q",
                    "-s",
                    "ours",
                    &local_copy,
                ],
                None,
            );
        }
    }
}

/// Runs git with stdout passed through; on failure, the first line of its
/// stderr. `pushing` sets `RESOLVED_NOTES_PUSH=1` for the child.
fn git_quiet(args: &[&str], pushing: bool) -> Result<(), String> {
    let mut cmd = git();
    cmd.args(args).stdin(Stdio::null()).stdout(Stdio::inherit()).stderr(Stdio::piped());
    if pushing {
        cmd.env(PUSHING, "1");
    }
    let out = cmd.output().map_err(|e| format!("git: {e}"))?;
    if out.status.success() {
        return Ok(());
    }
    let err = String::from_utf8_lossy(&out.stderr);
    let first = err.lines().map(str::trim).find(|l| !l.is_empty()).unwrap_or("git failed");
    Err(first.to_string())
}

fn show(args: &[String]) -> Result<(), Failure> {
    let (mut commit, mut write, mut force) = (None, false, false);
    for a in args {
        match a.as_str() {
            "--write" => write = true,
            "--force" => force = true,
            s if s.starts_with('-') || commit.is_some() => return Err(Failure::Usage),
            s => commit = Some(s),
        }
    }
    let commit = commit.ok_or(Failure::Usage)?;
    if force && !write {
        return Err(Failure::Usage);
    }
    let query = ["notes", &format!("--ref={REF}"), "show", commit];
    let note = git_out(&query, None)
        .or_else(|| {
            fetch_notes_on_miss();
            git_out(&query, None)
        })
        .ok_or_else(|| Failure::Message(format!("{commit} has no note under refs/notes/{REF}")))?;
    let note = String::from_utf8(note).map_err(|_| Failure::Message("the note is not UTF-8".into()))?;
    if !write {
        print!("{note}");
        return Ok(());
    }
    let root = toplevel().ok_or_else(|| Failure::Message("not in a git repository".into()))?;
    write_locks(&root, &notes::split(&note), force).map_err(Failure::Message)
}

/// Writes each lock to its path under `root`. Nothing is written when any
/// path is unsafe, or exists and `force` is off.
///
/// # Errors
/// No locks, an unsafe or present path, or a failed write.
pub fn write_locks(root: &Path, locks: &[(String, String)], force: bool) -> Result<(), String> {
    if locks.is_empty() {
        return Err("the note holds no locks".into());
    }
    let mut refused = Vec::new();
    for (path, _) in locks {
        if !notes::safe_path(path) {
            return Err(format!("refusing to write outside the repository: {path}"));
        }
        if !force && root.join(path).exists() {
            refused.push(path.as_str());
        }
    }
    if !refused.is_empty() {
        return Err(format!("already present, pass --force to overwrite: {}", refused.join(", ")));
    }
    for (path, text) in locks {
        let full = root.join(path);
        if let Some(dir) = full.parent() {
            std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
        }
        std::fs::write(&full, text).map_err(|e| format!("{path}: {e}"))?;
        eprintln!("wrote {path}");
    }
    Ok(())
}
