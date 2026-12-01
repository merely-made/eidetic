// Copyright 2026 Mark Alan Boykin
// SPDX-License-Identifier: MPL-2.0

//! `house remote` against real repositories: the refusals before anything
//! is sent, and the host's `heads` and `receive` run here against a root in
//! the temp dir, with this test binary as the command.

use std::fs::{File, OpenOptions};
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

/// A stand-in for the run: libtest's own output for one passing test.
#[test]
fn remote_noop() {}

struct Tree(PathBuf);

impl Tree {
    fn new(name: &str) -> Tree {
        let dir = std::env::temp_dir().join(format!("house-remote-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        Tree(dir)
    }
}

impl Drop for Tree {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn git(dir: &Path, args: &[&str]) -> String {
    let out = Command::new("git")
        .args(["-c", "user.name=house test", "-c", "user.email=house@example.invalid", "-c", "commit.gpgsign=false"])
        .args(args)
        .current_dir(dir)
        .output()
        .unwrap();
    assert!(out.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&out.stderr));
    String::from_utf8(out.stdout).unwrap().trim().to_string()
}

/// A repository on branch `lane` with one commit.
fn repo(tree: &Tree) -> PathBuf {
    let dir = tree.0.join("demo");
    std::fs::create_dir_all(&dir).unwrap();
    git(&dir, &["init", "-q", "-b", "lane"]);
    std::fs::write(dir.join("a.txt"), "one\n").unwrap();
    git(&dir, &["add", "a.txt"]);
    git(&dir, &["commit", "-q", "-m", "one"]);
    dir
}

fn house(dir: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_house")).args(args).current_dir(dir).output().unwrap()
}

const NO_SSH: &str = "house-test-no-such-ssh";

fn send(dir: &Path, extra: &[&str]) -> Output {
    let mut args = vec!["remote", "--host", "nowhere.invalid", "--floor-gb", "1", "--ssh", NO_SSH];
    args.extend_from_slice(extra);
    args.extend_from_slice(&["--", "true"]);
    house(dir, &args)
}

fn stderr(out: &Output) -> String {
    String::from_utf8_lossy(&out.stderr).into_owned()
}

#[test]
fn a_dirty_branch_is_refused_before_anything_is_sent_and_a_clean_one_goes_on() {
    let tree = Tree::new("dirty");
    let dir = repo(&tree);
    std::fs::write(dir.join("a.txt"), "changed\n").unwrap();
    let out = send(&dir, &[]);
    assert_eq!(out.status.code(), Some(2));
    assert!(stderr(&out).contains("checked out dirty") && !stderr(&out).contains(NO_SSH), "{}", stderr(&out));
    // An untracked file counts too.
    git(&dir, &["checkout", "--", "a.txt"]);
    std::fs::write(dir.join("new.txt"), "x").unwrap();
    assert!(stderr(&send(&dir, &[])).contains("checked out dirty"));
    // The control: clean, the same call gets as far as ssh.
    std::fs::remove_file(dir.join("new.txt")).unwrap();
    let out = send(&dir, &[]);
    assert!(stderr(&out).contains(NO_SSH) && !stderr(&out).contains("dirty"), "{}", stderr(&out));
    // Named by --branch from a worktree on another branch, still refused.
    git(&dir, &["branch", "other"]);
    let other = tree.0.join("other");
    git(&dir, &["worktree", "add", "-q", other.to_str().unwrap(), "other"]);
    std::fs::write(dir.join("a.txt"), "changed\n").unwrap();
    assert!(stderr(&send(&other, &["--branch", "lane"])).contains("checked out dirty"));
}

#[test]
fn an_unknown_branch_or_a_detached_head_is_refused() {
    let tree = Tree::new("unknown");
    let dir = repo(&tree);
    let out = send(&dir, &["--branch", "nope"]);
    assert_eq!(out.status.code(), Some(2));
    assert!(stderr(&out).contains("unknown branch nope") && !stderr(&out).contains(NO_SSH), "{}", stderr(&out));
    assert!(stderr(&send(&dir, &["--branch", "lane"])).contains(NO_SSH), "the control: a known branch goes on");
    git(&dir, &["checkout", "-q", "--detach"]);
    assert!(stderr(&send(&dir, &[])).contains("detached"));
}

/// Runs `receive` here with `bundle` on stdin; the record as text.
fn receive(dir: &Path, root: &Path, commit: &str, bundle: Option<&Path>) -> (Output, String) {
    let bytes = bundle.map_or(0, |b| std::fs::metadata(b).unwrap().len()).to_string();
    let exe = std::env::current_exe().unwrap();
    let args = [
        "remote", "receive", "--root", root.to_str().unwrap(), "--repo", "demo", "--branch", "lane", "--commit", commit,
        "--bundle-bytes", &bytes, "--floor-gb", "0", "--interval", "0.2", "--", exe.to_str().unwrap(), "remote_noop",
        "--exact",
    ];
    let stdin = bundle.map_or_else(Stdio::null, |b| Stdio::from(File::open(b).unwrap()));
    let out = Command::new(env!("CARGO_BIN_EXE_house")).args(args).current_dir(dir).stdin(stdin).output().unwrap();
    let text = String::from_utf8_lossy(&out.stdout).into_owned();
    (out, text)
}

fn field<'a>(text: &'a str, key: &str) -> &'a str {
    let at = text.find(&format!("\"{key}\": ")).unwrap_or_else(|| panic!("no {key} in {text}"));
    let rest = &text[at + key.len() + 4..];
    rest[..rest.find([',', '\n']).unwrap()].trim_matches('"')
}

#[test]
fn bundles_land_full_then_incremental_then_not_at_all_in_one_standing_tree() {
    let tree = Tree::new("receive");
    let dir = repo(&tree);
    let root = tree.0.join("lanes");
    let heads = |dir: &Path| String::from_utf8(house(dir, &["remote", "heads", "--root", root.to_str().unwrap(), "--repo", "demo"]).stdout).unwrap();
    assert_eq!(heads(&dir).trim(), "", "no clone yet");
    let first = git(&dir, &["rev-parse", "HEAD"]);
    let full = tree.0.join("full.bundle");
    git(&dir, &["bundle", "create", "-q", full.to_str().unwrap(), "refs/heads/lane"]);
    let (out, text) = receive(&dir, &root, &first, Some(&full));
    assert!(out.status.success(), "{}{text}", stderr(&out));
    assert_eq!(field(&text, "schema"), "house-remote-v1");
    assert_eq!((field(&text, "commit"), field(&text, "bundle")), (first.as_str(), "full"));
    assert_eq!((field(&text, "dirty_before"), field(&text, "passed"), field(&text, "failed")), ("0", "1", "0"));
    assert!(text.contains("\"name\": \"remote_noop\"") && text.contains("\"outcome\": \"ok\""), "{text}");
    assert!(root.join("demo/a.txt").exists() && root.join("build/demo").is_dir());
    assert_eq!(std::fs::read_dir(root.join("records")).unwrap().count(), 1);
    assert_eq!(std::fs::read_dir(root.join("inbox")).unwrap().count(), 0, "the bundle is deleted after the fetch");
    assert_eq!(heads(&dir).trim(), first);

    // A leftover in the standing tree goes before the next run.
    std::fs::write(root.join("demo/stale.lock"), "x").unwrap();
    std::fs::write(dir.join("a.txt"), "two\n").unwrap();
    git(&dir, &["commit", "-q", "-am", "two"]);
    let second = git(&dir, &["rev-parse", "HEAD"]);
    let inc = tree.0.join("inc.bundle");
    git(&dir, &["bundle", "create", "-q", inc.to_str().unwrap(), "refs/heads/lane", "--not", &first]);
    let (out, text) = receive(&dir, &root, &second, Some(&inc));
    assert!(out.status.success(), "{}{text}", stderr(&out));
    assert_eq!((field(&text, "commit"), field(&text, "bundle"), field(&text, "dirty_before")), (second.as_str(), "incremental", "0"));
    assert_eq!(std::fs::read_to_string(root.join("demo/a.txt")).unwrap().trim(), "two");
    assert!(!root.join("demo/stale.lock").exists());

    // The host has it: nothing is sent, and an earlier commit checks out too.
    let (out, text) = receive(&dir, &root, &first, None);
    assert!(out.status.success(), "{}{text}", stderr(&out));
    assert_eq!((field(&text, "commit"), field(&text, "bundle")), (first.as_str(), "none"));
}

#[test]
fn a_held_run_lock_refuses_a_second_run_and_a_short_bundle_is_refused() {
    let tree = Tree::new("lock");
    let dir = repo(&tree);
    let root = tree.0.join("lanes");
    std::fs::create_dir_all(&root).unwrap();
    let commit = git(&dir, &["rev-parse", "HEAD"]);
    let full = tree.0.join("full.bundle");
    git(&dir, &["bundle", "create", "-q", full.to_str().unwrap(), "refs/heads/lane"]);
    let held = OpenOptions::new().create(true).truncate(false).write(true).open(root.join(".run.lock")).unwrap();
    held.lock().unwrap();
    let (out, text) = receive(&dir, &root, &commit, Some(&full));
    assert_eq!(out.status.code(), Some(2));
    assert!(stderr(&out).contains("another run holds") && text.is_empty(), "{}", stderr(&out));
    held.unlock().unwrap();
    // The bundle cut short: claimed larger than what arrives.
    let short = tree.0.join("short.bundle");
    std::fs::write(&short, &std::fs::read(&full).unwrap()[..40]).unwrap();
    let exe = std::env::current_exe().unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_house"))
        .args(["remote", "receive", "--root", root.to_str().unwrap(), "--repo", "demo", "--branch", "lane", "--commit", &commit])
        .args(["--bundle-bytes", "4000", "--floor-gb", "0", "--", exe.to_str().unwrap()])
        .stdin(File::open(&short).unwrap())
        .output()
        .unwrap();
    assert!(stderr(&out).contains("arrived short"), "{}", stderr(&out));
    // The control: with the lock free and the whole bundle, the run goes.
    let (out, text) = receive(&dir, &root, &commit, Some(&full));
    assert!(out.status.success(), "{}{text}", stderr(&out));
}

#[test]
fn status_reports_a_finished_run_a_run_still_going_and_no_such_run() {
    let tree = Tree::new("status");
    let dir = repo(&tree);
    let root = tree.0.join("lanes");
    let commit = git(&dir, &["rev-parse", "HEAD"]);
    let full = tree.0.join("full.bundle");
    git(&dir, &["bundle", "create", "-q", full.to_str().unwrap(), "refs/heads/lane"]);
    let (out, text) = receive(&dir, &root, &commit, Some(&full));
    assert!(out.status.success(), "{}{text}", stderr(&out));
    let id = text.lines().next().unwrap().strip_prefix("house-remote-run ").unwrap().to_string();
    assert!(id.starts_with("demo-"), "the run's id is printed first: {text}");
    let r = root.to_str().unwrap();
    let latest = house(&dir, &["remote", "status", "--root", r, "--latest", "--repo", "demo"]);
    let by_id = house(&dir, &["remote", "status", "--root", r, "--run", &id]);
    for out in [&latest, &by_id] {
        let t = String::from_utf8_lossy(&out.stdout);
        assert!(out.status.success() && t.starts_with(&format!("house-remote-run {id}\n")), "{t}{}", stderr(out));
        assert_eq!(field(&t, "commit"), commit);
    }
    // A run still going: the lock held and naming it, no record yet.
    let going = format!("demo-{}", 4_000_000_000u64);
    std::fs::write(root.join(format!("logs/{going}.log")), "").unwrap();
    std::fs::write(root.join(".run.id"), &going).unwrap();
    let held = OpenOptions::new().write(true).open(root.join(".run.lock")).unwrap();
    held.lock().unwrap();
    let out = house(&dir, &["remote", "status", "--root", r, "--latest", "--repo", "demo"]);
    assert_eq!(out.status.code(), Some(4), "{}", stderr(&out));
    assert_eq!(String::from_utf8_lossy(&out.stdout).trim(), format!("house-remote-running {going}"));
    held.unlock().unwrap();
    // The lock let go with no record: the run ended without one.
    let out = house(&dir, &["remote", "status", "--root", r, "--run", &going]);
    assert!(out.status.code() == Some(2) && stderr(&out).contains("ended without a record"), "{}", stderr(&out));
    let out = house(&dir, &["remote", "status", "--root", r, "--run", "demo-1"]);
    assert!(out.status.code() == Some(2) && stderr(&out).contains("no run demo-1"), "{}", stderr(&out));
}
