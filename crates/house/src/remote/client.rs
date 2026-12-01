// Copyright 2026 Mark Alan Boykin
// SPDX-License-Identifier: MPL-2.0

//! The calling side of `house remote`: `send` checks the branch, ships it
//! and follows the run; `fetch` asks the host for a run's record later.

use std::fs::File;
use std::io::{BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use super::{Bundle, Reply, bundle_args, checked_name, host, host_line, parse, parse_reply, present, receive_words};
use super::{record, repo_name, select, ssh_args, worktrees_on};
use crate::args::Options;

/// Checks the branch here, ships it, runs the command on the host and
/// brings the record back.
pub(super) fn send(args: &[String]) -> Result<u8, String> {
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
    let heads = ssh_output(&s.ssh, &s.host, &heads_words)?;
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
    let stdin = if bytes > 0 { Some(bundle.as_path()) } else { None };
    let replied = ssh_reply(&s.ssh, &s.host, &words, stdin);
    let _ = std::fs::remove_file(&bundle);
    let (text, code) = replied?;
    finish(&s.host, &text, code, s.record.as_deref())
}

/// `house remote fetch`: a run's record by id, or the latest of a
/// repository; `--wait` follows a run still going until it ends.
pub(super) fn fetch(args: &[String]) -> Result<u8, String> {
    let o = Options::parse(args, &["latest", "wait"], &["host", "run", "repo", "record", "ssh", "house"])?;
    let host = o.value("host").ok_or("--host is required")?;
    let mut words = vec![o.value("house").unwrap_or("house").to_string(), "remote".into(), "status".into()];
    match (o.value("run"), o.flag("latest"), o.value("repo")) {
        (Some(id), false, _) => words.extend(["--run".to_string(), checked_name(id)?.to_string()]),
        (None, true, Some(repo)) => words.extend(["--latest".to_string(), "--repo".into(), checked_name(repo)?.to_string()]),
        _ => return Err("fetch takes --run ID, or --latest --repo NAME".into()),
    }
    if o.flag("wait") {
        words.push("--wait".into());
    }
    let (text, code) = ssh_reply(o.value("ssh").unwrap_or("ssh"), host, &words, None)?;
    finish(host, &text, code, o.value("record").map(Path::new))
}

/// Acts on a host's reply: a record is checked, written to `record` if
/// given, printed, and summed up; its exit code comes back.
fn finish(host: &str, text: &str, ssh_code: Option<i32>, record: Option<&Path>) -> Result<u8, String> {
    match parse_reply(text) {
        Reply::Done { record: rec, .. } => {
            let summary = record::summarize(&rec)?;
            if let Some(path) = record {
                std::fs::write(path, &rec).map_err(|e| format!("{}: {e}", path.display()))?;
            }
            let _ = std::io::stdout().write_all(rec.as_bytes());
            eprintln!("house remote: {}", summary.line);
            Ok(summary.exit)
        }
        Reply::Running { id } => {
            eprintln!("house remote: run {id} is still going on {host}; fetch --wait follows it");
            Ok(host::RUNNING_EXIT)
        }
        Reply::Partial { id: Some(id) } => Err(format!(
            "no record came back (ssh exit {ssh_code:?}); run {id} may still be going: house remote fetch --host {host} --run {id} --wait"
        )),
        Reply::Partial { id: None } => Err(format!("no record came back (ssh exit {ssh_code:?})")),
    }
}

fn ssh_output(ssh: &str, host: &str, words: &[String]) -> Result<String, String> {
    let out = Command::new(ssh).args(ssh_args(host, words)).stdin(Stdio::null()).output().map_err(|e| format!("{ssh}: {e}"))?;
    if !out.status.success() {
        let err = String::from_utf8_lossy(&out.stderr);
        let hint = if out.status.code() == Some(2) { " (is a house with `remote` installed there?)" } else { "" };
        return Err(format!("{} on {host}: {}{hint}", host_line(words), err.trim()));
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

/// Runs `words` on the host with `stdin` (a bundle) or none, the host's
/// stderr passed through. A run's id is printed as soon as its line
/// arrives; the whole stdout and ssh's exit code come back.
fn ssh_reply(ssh: &str, host: &str, words: &[String], stdin: Option<&Path>) -> Result<(String, Option<i32>), String> {
    let input = match stdin {
        Some(path) => Stdio::from(File::open(path).map_err(|e| format!("{}: {e}", path.display()))?),
        None => Stdio::null(),
    };
    let mut child = Command::new(ssh)
        .args(ssh_args(host, words))
        .stdin(input)
        .stdout(Stdio::piped())
        .spawn()
        .map_err(|e| format!("{ssh}: {e}"))?;
    let mut out = BufReader::new(child.stdout.take().ok_or("no stdout")?);
    let mut text = String::new();
    let _ = out.read_line(&mut text);
    if let Some(id) = text.strip_prefix(host::RUN_LINE).map(str::trim).filter(|i| !i.is_empty()) {
        eprintln!("house remote: run {id} on {host} (if the connection drops: house remote fetch --host {host} --run {id} --wait)");
    }
    let _ = out.read_to_string(&mut text);
    let status = child.wait().map_err(|e| e.to_string())?;
    Ok((text, status.code()))
}
