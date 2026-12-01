// Copyright 2026 Mark Alan Boykin
// SPDX-License-Identifier: MPL-2.0

//! `house remote`: runs a command on another host against a committed
//! branch (long-runs D31, the harness plan's ruling 4). The branch goes as a
//! git bundle over `ssh`, full on first contact and incremental after, into
//! a standing clone and worktree on the host (`~/lanes/<repo>`, build
//! directory `~/lanes/build/<repo>`, reused run after run). The host's own
//! `house` checks it out, runs the command under the `house watch` floor and
//! prints a versioned JSON record, which comes back on ssh's stdout. The
//! run is detached on the host (D33), so it, its floor and its lock outlive
//! a dropped connection, and `house remote fetch` brings its record back by
//! the id printed first. A dirty or unknown branch is refused before
//! anything is sent.

pub mod client;
pub mod host;
pub mod record;
pub mod runner;

#[cfg(test)]
mod tests;

use std::path::{Path, PathBuf};
use std::process::ExitCode;

use crate::args::Options;

const USAGE: &str = "usage: house remote --host HOST --floor-gb GB [--branch B] [--repo NAME] [--record PATH] [--interval SECS] [--ssh PROG] [--house PROG] -- COMMAND [ARGS]...\n       house remote fetch --host HOST (--run ID | --latest --repo NAME) [--wait] [--record PATH] [--ssh PROG] [--house PROG]\n       house remote tests LOG\n       (on the host) house remote heads | receive | run | status ...";

/// The `remote` command line, without `remote` itself.
pub fn run(args: &[String]) -> ExitCode {
    let rest = args.get(1..).unwrap_or_default();
    let done = match args.first().map(String::as_str) {
        Some("heads") => host::heads(rest).map(|()| 0),
        Some("receive") => host::receive(rest),
        Some("run") => Ok(runner::run(rest)),
        Some("status") => host::status(rest),
        Some("fetch") => client::fetch(rest),
        Some("tests") => tests_of(rest),
        _ => client::send(args),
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

/// What a host's `receive` or `status` printed on stdout.
#[derive(Debug, PartialEq, Eq)]
pub enum Reply {
    /// The run ended: its id and record.
    Done { id: String, record: String },
    /// The run is still going.
    Running { id: String },
    /// No record: the connection dropped, or nothing ran. The id, if one
    /// was printed.
    Partial { id: Option<String> },
}

/// The id on a reply line tagged `tag` (`house-remote-run ID`), the tag
/// matched as a whole word.
pub fn tagged_id<'a>(line: &'a str, tag: &str) -> Option<&'a str> {
    let id = line.strip_prefix(tag)?.strip_prefix(' ')?.trim();
    (!id.is_empty()).then_some(id)
}

/// Reads a reply: the record is what follows the last run line.
pub fn parse_reply(text: &str) -> Reply {
    let id_of = |line: &str, tag: &str| tagged_id(line, tag).map(str::to_string);
    let mut id = None;
    let mut record_at = None;
    let mut offset = 0;
    for line in text.split_inclusive('\n') {
        offset += line.len();
        if let Some(i) = id_of(line, host::RUNNING_LINE) {
            return Reply::Running { id: i };
        }
        if let Some(i) = id_of(line, host::RUN_LINE) {
            id = Some(i);
            record_at = Some(offset);
        }
    }
    match (id, record_at.map(|at| text[at..].trim())) {
        (Some(id), Some(record)) if !record.is_empty() => Reply::Done { id, record: format!("{record}\n") },
        (id, _) => Reply::Partial { id },
    }
}
