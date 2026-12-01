// Copyright 2026 Mark Alan Boykin
// SPDX-License-Identifier: MPL-2.0

//! `house remote`: runs a command on another host against a committed
//! branch (long-runs D31, the harness plan's ruling 4). The branch goes as a
//! git bundle over `ssh`, full on first contact and incremental after, into
//! a standing clone and worktree on the host (`~/lanes/<repo>`, build
//! directory `~/lanes/build/<repo>`, reused run after run). The host's own
//! `house` checks it out, runs the command under the `house watch` floor and
//! prints a versioned JSON record, which comes back on ssh's stdout. A dirty
//! or unknown branch is refused before anything is sent.

pub mod host;
pub mod record;

#[cfg(test)]
mod tests;

use std::fs::File;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode, Stdio};

use crate::args::Options;

const USAGE: &str = "usage: house remote --host HOST --floor-gb GB [--branch B] [--repo NAME] [--record PATH] [--interval SECS] [--ssh PROG] [--house PROG] -- COMMAND [ARGS]...\n       house remote tests LOG\n       (on the host) house remote heads --repo NAME | receive ... -- COMMAND [ARGS]...";

/// The `remote` command line, without `remote` itself.
pub fn run(args: &[String]) -> ExitCode {
    let rest = args.get(1..).unwrap_or_default();
    let done = match args.first().map(String::as_str) {
        Some("heads") => host::heads(rest).map(|()| 0),
        Some("receive") => host::receive(rest),
        Some("tests") => tests_of(rest),
        _ => send(args),
    };
    match done {
        Ok(code) => ExitCode::from(code),
        Err(e) => {
            eprintln!("house remote: {e}");
            if e.starts_with("unrecognized") || e.contains("required") || e.contains("follows `--`") {
                eprintln!("{USAGE}");
            }
            ExitCode::from(2)
        }
    }
}

/// `house remote tests LOG`: the results JSON of a cargo test log read
/// here, for comparing a local run with a host's record.
fn tests_of(args: &[String]) -> Result<u8, String> {
    let [log] = args else { return Err("tests takes one LOG path".into()) };
    let text = std::fs::read(log).map_err(|e| format!("{log}: {e}"))?;
    let (counts, results) = record::parse_tests(&String::from_utf8_lossy(&text));
    let rec = record::Record {
        host: String::new(),
        started_unix: 0,
        repos: Vec::new(),
        worktree: String::new(),
        build_dir: String::new(),
        command: Vec::new(),
        floor_gb: 0.0,
        ending: record::Ending::Exited(None),
        wall_s: 0.0,
        build_dir_bytes: 0,
        free_before: None,
        free_after: None,
        counts,
        results,
        log: log.clone(),
    };
    let json = rec.to_json();
    let keep = ["tests", "results", "log"];
    let picked = json.as_obj().unwrap_or_default().iter().filter(|(k, _)| keep.contains(&k.as_str())).cloned();
    println!("{}", crate::json::Json::Obj(picked.collect()).pretty());
    Ok(0)
}

/// A repository or branch name safe to place in a host path.
///
/// # Errors
/// Empty, a dot name, or a character outside `A-Za-z0-9._-`.
pub fn checked_name(name: &str) -> Result<&str, String> {
    let ok = !name.is_empty()
        && name != "."
        && name != ".."
        && name.bytes().all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b));
    if ok { Ok(name) } else { Err(format!("{name:?} is not a plain repository name")) }
}

/// A parsed `house remote` command line.
#[derive(Debug, Clone, PartialEq)]
pub struct Send {
    pub host: String,
    pub floor_gb: String,
    pub branch: Option<String>,
    pub repo: Option<String>,
    pub record: Option<PathBuf>,
    pub interval: Option<String>,
    pub ssh: String,
    pub house: String,
    pub command: Vec<String>,
}

/// Parses the options before `--` and takes the command after it.
///
/// # Errors
/// A missing `--`, host, floor or command, or an unknown option.
pub fn parse(args: &[String]) -> Result<Send, String> {
    let split = args.iter().position(|a| a == "--").ok_or("the command follows `--`")?;
    let o = Options::parse(
        &args[..split],
        &[],
        &["host", "floor-gb", "branch", "repo", "record", "interval", "ssh", "house"],
    )?;
    let command = args[split + 1..].to_vec();
    if command.is_empty() {
        return Err("no command after `--`".into());
    }
    let floor_gb = o.value("floor-gb").ok_or("--floor-gb is required")?.to_string();
    match floor_gb.parse::<f64>() {
        Ok(v) if v.is_finite() && v >= 0.0 => {}
        _ => return Err(format!("--floor-gb expects a non-negative number, not {floor_gb}")),
    }
    Ok(Send {
        host: o.value("host").ok_or("--host is required")?.to_string(),
        floor_gb,
        branch: o.value("branch").map(str::to_string),
        repo: o.value("repo").map(str::to_string),
        record: o.value("record").map(PathBuf::from),
        interval: o.value("interval").map(str::to_string),
        ssh: o.value("ssh").unwrap_or("ssh").to_string(),
        house: o.value("house").unwrap_or("house").to_string(),
        command,
    })
}

/// Quotes one word for a POSIX shell. A leading `~/` stays outside the
/// quotes so the host's shell expands it.
pub fn sh_quote(word: &str) -> String {
    if let Some(rest) = word.strip_prefix("~/") {
        return format!("~/{}", sh_quote(rest));
    }
    if !word.is_empty() && word.bytes().all(|b| b.is_ascii_alphanumeric() || b"-_./=:,@+%".contains(&b)) {
        return word.to_string();
    }
    format!("'{}'", word.replace('\'', r"'\''"))
}

/// The command line the host's shell runs, each word quoted.
pub fn host_line(words: &[String]) -> String {
    words.iter().map(|w| sh_quote(w)).collect::<Vec<_>>().join(" ")
}

/// The host's `receive` words for this send.
pub fn receive_words(s: &Send, repo: &str, branch: &str, commit: &str, bundle_bytes: u64) -> Vec<String> {
    let mut w: Vec<String> = [s.house.as_str(), "remote", "receive", "--repo", repo, "--branch", branch, "--commit", commit]
        .iter()
        .map(|x| (*x).to_string())
        .collect();
    w.extend(["--bundle-bytes".to_string(), bundle_bytes.to_string(), "--floor-gb".into(), s.floor_gb.clone()]);
    if let Some(i) = &s.interval {
        w.extend(["--interval".to_string(), i.clone()]);
    }
    w.push("--".into());
    w.extend(s.command.iter().cloned());
    w
}

/// `ssh`'s arguments: no password prompts, then the host and the one
/// quoted command line.
pub fn ssh_args(host: &str, words: &[String]) -> Vec<String> {
    vec!["-o".into(), "BatchMode=yes".into(), host.into(), host_line(words)]
}

/// What to bundle: nothing when the host already holds the commit, else
/// the branch less the host's commits known here (none on first contact:
/// a full bundle).
#[derive(Debug, PartialEq, Eq)]
pub enum Bundle {
    None,
    Create { not: Vec<String> },
}

/// Chooses the bundle from the host's heads and those of them this
/// repository knows.
pub fn select(commit: &str, host_heads: &[String], known: &[String]) -> Bundle {
    if host_heads.iter().any(|h| h == commit) {
        return Bundle::None;
    }
    Bundle::Create { not: known.iter().filter(|k| host_heads.contains(k)).cloned().collect() }
}

/// `git bundle create`'s arguments for `branch` into `path`, less `not`.
pub fn bundle_args(path: &str, branch: &str, not: &[String]) -> Vec<String> {
    let mut args = vec!["bundle".to_string(), "create".into(), "-q".into(), path.into(), format!("refs/heads/{branch}")];
    if !not.is_empty() {
        args.push("--not".into());
        args.extend(not.iter().cloned());
    }
    args
}

/// Commits from `git cat-file --batch-check` output that are present
/// (`<sha> commit <size>`); missing ones read `<sha> missing`.
pub fn present(batch_check: &str) -> Vec<String> {
    batch_check
        .lines()
        .filter_map(|l| {
            let mut parts = l.split_whitespace();
            let sha = parts.next()?;
            (parts.next() == Some("commit")).then(|| sha.to_string())
        })
        .collect()
}

/// Worktrees holding `refs/heads/<branch>`, from `git worktree list --porcelain`.
pub fn worktrees_on(porcelain: &str, branch: &str) -> Vec<PathBuf> {
    let want = format!("branch refs/heads/{branch}");
    porcelain
        .split("\n\n")
        .filter(|block| block.lines().any(|l| l == want))
        .filter_map(|block| block.lines().find_map(|l| l.strip_prefix("worktree ")).map(PathBuf::from))
        .collect()
}

/// The repository name from `origin`'s URL, else the top level's directory.
pub fn repo_name(origin: Option<&str>, top: &Path) -> Option<String> {
    let from_url = origin.and_then(|u| {
        let last = u.trim_end_matches('/').rsplit(['/', ':']).next()?;
        Some(last.strip_suffix(".git").unwrap_or(last).to_string())
    });
    from_url.filter(|n| !n.is_empty()).or_else(|| top.file_name().map(|n| n.to_string_lossy().into_owned()))
}

/// Checks the branch here, ships it, runs the command on the host and
/// brings the record back.
fn send(args: &[String]) -> Result<u8, String> {
    let s = parse(args)?;
    let cwd = std::env::current_dir().map_err(|e| e.to_string())?;
    let top = PathBuf::from(host::git(&cwd, &["rev-parse", "--show-toplevel"])?);
    let branch = match &s.branch {
        Some(b) => b.clone(),
        None => host::git(&top, &["symbolic-ref", "--short", "-q", "HEAD"])
            .map_err(|_| "HEAD is detached; name a branch with --branch".to_string())?,
    };
    let commit = host::git(&top, &["rev-parse", "--verify", "-q", &format!("refs/heads/{branch}^{{commit}}")])
        .map_err(|_| format!("unknown branch {branch}: no refs/heads/{branch} here"))?;
    let porcelain = host::git(&top, &["worktree", "list", "--porcelain"])?;
    for tree in worktrees_on(&porcelain, &branch) {
        let n = host::dirty_count(&tree)?;
        if n > 0 {
            return Err(format!("{branch} is checked out dirty at {} ({n} paths); commit or stash first", tree.display()));
        }
    }
    let origin = host::git(&top, &["remote", "get-url", "origin"]).ok();
    let repo = match &s.repo {
        Some(r) => r.clone(),
        None => repo_name(origin.as_deref(), &top).ok_or("cannot name the repository; pass --repo")?,
    };
    checked_name(&repo)?;
    let heads_words: Vec<String> = [s.house.as_str(), "remote", "heads", "--repo", &repo].map(String::from).to_vec();
    let heads = ssh_output(&s, &heads_words)?;
    let host_heads: Vec<String> = heads.split_whitespace().map(str::to_string).collect();
    let known = if host_heads.is_empty() { Vec::new() } else { present(&batch_check(&top, &host_heads)?) };
    let bundle = std::env::temp_dir().join(format!("house-remote-{repo}-{}.bundle", std::process::id()));
    let bytes = match select(&commit, &host_heads, &known) {
        Bundle::None => 0,
        Bundle::Create { not } => {
            let git_args = bundle_args(&bundle.to_string_lossy(), &branch, &not);
            let refs: Vec<&str> = git_args.iter().map(String::as_str).collect();
            host::git(&top, &refs)?;
            std::fs::metadata(&bundle).map_err(|e| format!("{}: {e}", bundle.display()))?.len()
        }
    };
    eprintln!("house remote: {repo} {branch} at {commit} to {}, bundle {bytes} bytes", s.host);
    let words = receive_words(&s, &repo, &branch, &commit, bytes);
    let fetched = run_receive(&s, &words, (bytes > 0).then_some(bundle.as_path()));
    let _ = std::fs::remove_file(&bundle);
    let (text, ssh_code) = fetched?;
    let summary = record::summarize(&text).map_err(|e| format!("no record came back (ssh exit {ssh_code:?}): {e}"))?;
    if let Some(path) = &s.record {
        std::fs::write(path, &text).map_err(|e| format!("{}: {e}", path.display()))?;
    }
    let _ = std::io::stdout().write_all(text.as_bytes());
    eprintln!("house remote: {}", summary.line);
    Ok(summary.exit)
}

fn ssh_output(s: &Send, words: &[String]) -> Result<String, String> {
    let out = Command::new(&s.ssh)
        .args(ssh_args(&s.host, words))
        .stdin(Stdio::null())
        .output()
        .map_err(|e| format!("{}: {e}", s.ssh))?;
    if !out.status.success() {
        let err = String::from_utf8_lossy(&out.stderr);
        let hint = if out.status.code() == Some(2) { " (is a house with `remote` installed there?)" } else { "" };
        return Err(format!("{} on {}: {}{hint}", host_line(words), s.host, err.trim()));
    }
    Ok(String::from_utf8_lossy(&out.stdout).into_owned())
}

fn batch_check(top: &Path, shas: &[String]) -> Result<String, String> {
    let mut child = Command::new("git");
    crate::resolved::elsewhere(&mut child).current_dir(top).args(["cat-file", "--batch-check"]);
    let mut child = child.stdin(Stdio::piped()).stdout(Stdio::piped()).spawn().map_err(|e| e.to_string())?;
    let mut input = child.stdin.take().ok_or("no stdin")?;
    input.write_all(shas.join("\n").as_bytes()).and_then(|()| input.write_all(b"\n")).map_err(|e| e.to_string())?;
    drop(input);
    let out = child.wait_with_output().map_err(|e| e.to_string())?;
    Ok(String::from_utf8_lossy(&out.stdout).into_owned())
}

/// Runs `receive` over ssh with the bundle on its stdin; the record text
/// from its stdout and ssh's exit code.
fn run_receive(s: &Send, words: &[String], bundle: Option<&Path>) -> Result<(String, Option<i32>), String> {
    let stdin = match bundle {
        Some(path) => Stdio::from(File::open(path).map_err(|e| format!("{}: {e}", path.display()))?),
        None => Stdio::null(),
    };
    let mut child = Command::new(&s.ssh)
        .args(ssh_args(&s.host, words))
        .stdin(stdin)
        .stdout(Stdio::piped())
        .spawn()
        .map_err(|e| format!("{}: {e}", s.ssh))?;
    let mut text = String::new();
    child.stdout.take().ok_or("no stdout")?.read_to_string(&mut text).map_err(|e| e.to_string())?;
    let status = child.wait().map_err(|e| e.to_string())?;
    Ok((text, status.code()))
}
