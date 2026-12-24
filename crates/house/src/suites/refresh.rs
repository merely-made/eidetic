//! Brings suites to a newer upstream commit, with one commit in paredros for each.

use std::path::{Path, PathBuf};
use std::process::Command;

use paredros::{Kept, LIST, Listed, Suites};

use crate::remote::host::git;

/// A folder for upstream's files that goes away afterwards.
struct Scratch(PathBuf);

impl Scratch {
    fn new() -> Result<Scratch, String> {
        let dir = std::env::temp_dir().join(format!("house-suites-{}", std::process::id()));
        std::fs::create_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
        Ok(Scratch(dir))
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// Refreshes the named suites, or every suite that is not held. Commits, and does not push.
///
/// # Errors
///
/// If paredros has uncommitted changes, or a suite cannot be refreshed. The suites before it stay
/// committed.
pub fn run(suites: &Suites, names: &[String], to: Option<&str>) -> Result<String, String> {
    if to.is_some() && names.len() != 1 {
        return Err("--to needs exactly one suite".to_owned());
    }
    let root = suites.root();
    let changed = git(root, &["status", "--porcelain"])?;
    if !changed.is_empty() {
        return Err(format!("{} has uncommitted changes:\n{changed}", root.display()));
    }
    let mut chosen = Vec::new();
    let mut lines = Vec::new();
    if names.is_empty() {
        for listed in suites.listed() {
            match &listed.held {
                Some(why) => lines.push(format!("{}: held, {why}", listed.path)),
                None => chosen.push(listed.clone()),
            }
        }
    } else {
        for name in names {
            chosen.push(suites.suite(name).map_err(|e| e.to_string())?.listed().clone());
        }
    }
    for listed in chosen {
        let line = one(suites, &listed, to).map_err(|e| {
            let done = lines.join("\n");
            format!("{}: {e}\n{done}", listed.path)
        })?;
        eprintln!("house suites: {line}");
        lines.push(line);
    }
    Ok(lines.join("\n"))
}

fn one(suites: &Suites, listed: &Listed, to: Option<&str>) -> Result<String, String> {
    let root = suites.root();
    let path = &listed.path;
    if listed.file.is_some() {
        return Ok(format!("{path}: one file without a repository, left as it is"));
    }
    let target = match to {
        Some(commit) => commit.to_owned(),
        None => newest(root, &listed.upstream)?,
    };
    if target == listed.commit {
        return Ok(format!("{path}: already at {target}"));
    }
    let scratch = Scratch::new()?;
    let source = &scratch.0;
    let (commit, date) = fetch(source, listed, &target)?;
    if commit == listed.commit {
        return Ok(format!("{path}: already at {commit}"));
    }
    let step = match listed.kept {
        Kept::Crates => clone_to(suites, listed, &commit),
        Kept::Paredros if listed.make.is_some() => make(root, source, listed, &commit),
        Kept::Paredros => copy(root, source, listed),
    };
    let committed = step
        .and_then(|()| relist(root, listed, &commit, &date))
        .and_then(|()| finish(root, listed, &commit))
        .and_then(|()| record(root, listed, &commit, &date));
    if let Err(e) = committed {
        let undo = "git reset --hard && git clean -fd";
        return Err(format!("{e}\nnothing was committed. To undo it, run in {}: {undo}", root.display()));
    }
    let licence = licence_note(root, listed)?;
    let size = git(root, &["diff", "--shortstat", "HEAD~1", "HEAD"])?;
    Ok(format!("{path}: {} to {}, {date}, {size}{licence}", short(&listed.commit), short(&commit)))
}

fn short(commit: &str) -> &str {
    commit.get(..10).unwrap_or(commit)
}

fn newest(root: &Path, upstream: &str) -> Result<String, String> {
    let head = git(root, &["ls-remote", upstream, "HEAD"])?;
    let commit = head.split_whitespace().next().ok_or_else(|| format!("{upstream} has no HEAD"))?;
    Ok(commit.to_owned())
}

/// Gets one commit of upstream, without history, and gives its id and date.
fn fetch(source: &Path, listed: &Listed, target: &str) -> Result<(String, String), String> {
    git(source, &["init", "-q"])?;
    // The files are compared byte for byte.
    git(source, &["config", "core.autocrlf", "false"])?;
    git(source, &["config", "core.longpaths", "true"])?;
    git(source, &["fetch", "-q", "--depth", "1", &listed.upstream, target])?;
    let line = git(source, &["log", "-1", "--format=%H %cs", "FETCH_HEAD"])?;
    let (commit, date) = line.split_once(' ').ok_or("git log gave no commit")?;
    Ok((commit.to_owned(), date.to_owned()))
}

/// Puts upstream's files in the suite's folder, in the index and on disk. Git writes only the
/// files that differ, and stops before it would overwrite a changed one.
fn copy(root: &Path, source: &Path, listed: &Listed) -> Result<(), String> {
    git(source, &["read-tree", "FETCH_HEAD"])?;
    if !listed.only.is_empty() {
        git(source, &["read-tree", "--empty"])?;
        for part in &listed.only {
            let entry = git(source, &["ls-tree", "FETCH_HEAD", "--", part])?;
            let (facts, _) = entry.split_once('\t').ok_or_else(|| format!("upstream has no {part}"))?;
            let facts: Vec<_> = facts.split(' ').collect();
            let [mode, kind, id] = facts[..] else { return Err(format!("cannot read {entry}")) };
            if kind == "tree" {
                git(source, &["read-tree", &format!("--prefix={part}/"), id])?;
            } else {
                git(source, &["update-index", "--add", "--cacheinfo", &format!("{mode},{id},{part}")])?;
            }
        }
    }
    let tree = git(source, &["write-tree"])?;
    // A commit without parents, so that paredros does not become a shallow clone.
    let carrier = git(source, &with_identity(&["commit-tree", &tree, "-m", "files"]))?;
    git(source, &["update-ref", "refs/heads/carrier", &carrier])?;
    git(root, &["fetch", "-q", "--no-tags", &source.display().to_string(), "refs/heads/carrier"])?;

    let index = source.join("next-index");
    let next = |arguments: &[&str]| -> Result<String, String> {
        let mut command = Command::new("git");
        crate::resolved::elsewhere(&mut command).current_dir(root).args(arguments).env("GIT_INDEX_FILE", &index);
        let out = command.output().map_err(|e| format!("git {}: {e}", arguments.join(" ")))?;
        let text = |bytes: &[u8]| String::from_utf8_lossy(bytes).trim().to_owned();
        if out.status.success() {
            Ok(text(&out.stdout))
        } else {
            Err(format!("git {}: {}", arguments.join(" "), text(&out.stderr)))
        }
    };
    next(&["read-tree", "HEAD"])?;
    next(&["rm", "-r", "-q", "--cached", "--ignore-unmatch", "--sparse", "--", &listed.path])?;
    next(&["read-tree", &format!("--prefix={}/", listed.path), &tree])?;
    let whole = next(&["write-tree"])?;
    git(root, &["read-tree", "-m", "-u", "HEAD", &whole]).map(drop)
}

/// Runs the suite's own script with a checkout of upstream, the suite's folder and the commit.
fn make(root: &Path, source: &Path, listed: &Listed, commit: &str) -> Result<(), String> {
    git(source, &["checkout", "-q", "--detach", "FETCH_HEAD"])?;
    let script = listed.make.as_deref().unwrap_or_default();
    let folder = root.join(&listed.path);
    python(root, script, &[&source.display().to_string(), &folder.display().to_string(), commit])
}

fn finish(root: &Path, listed: &Listed, commit: &str) -> Result<(), String> {
    listed.finish.as_deref().map_or(Ok(()), |script| python(root, script, &[commit]))
}

fn python(root: &Path, script: &str, arguments: &[&str]) -> Result<(), String> {
    let program = if cfg!(windows) { "python" } else { "python3" };
    let mut command = Command::new(program);
    command.current_dir(root).arg(root.join(script)).args(arguments);
    let status = command.status().map_err(|e| format!("cannot run {program}: {e}"))?;
    if status.success() { Ok(()) } else { Err(format!("{script} failed: {status}")) }
}

/// Moves the plain clone of a suite that paredros does not hold.
fn clone_to(suites: &Suites, listed: &Listed, commit: &str) -> Result<(), String> {
    let found = suites.suite(&listed.path).map_err(|e| e.to_string())?;
    let folder = found.folder();
    let changed = git(folder, &["status", "--porcelain"])?;
    if !changed.is_empty() {
        return Err(format!("{} has uncommitted changes:\n{changed}", folder.display()));
    }
    git(folder, &["fetch", "-q", &listed.upstream, commit])?;
    git(folder, &["checkout", "-q", "--detach", commit]).map(drop)
}

/// Writes the new commit and date in the suite's entry and leaves the rest of the list alone.
fn relist(root: &Path, listed: &Listed, commit: &str, date: &str) -> Result<(), String> {
    let path = root.join(LIST);
    let text = std::fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
    let new = relisted(&text, listed, commit, date)?;
    std::fs::write(&path, new).map_err(|e| format!("{}: {e}", path.display()))
}

fn relisted(text: &str, listed: &Listed, commit: &str, date: &str) -> Result<String, String> {
    let header = "[[suite]]";
    let named = format!("path = \"{}\"", listed.path);
    let mut found = 0;
    let mut out: Vec<String> = Vec::new();
    for (index, entry) in text.split(header).enumerate() {
        let mut entry = entry.to_owned();
        if index > 0 && entry.lines().any(|line| line == named) {
            for (key, old, new) in [("commit", &listed.commit, commit), ("date", &listed.date, date)] {
                let line = format!("\n{key} = \"{old}\"");
                found += entry.matches(&line).count();
                entry = entry.replacen(&line, &format!("\n{key} = \"{new}\""), 1);
            }
        }
        out.push(entry);
    }
    if found == 2 { Ok(out.join(header)) } else { Err(format!("cannot find {}'s commit and date in {LIST}", listed.path)) }
}

fn with_identity<'a>(arguments: &[&'a str]) -> Vec<&'a str> {
    [&["-c", "user.name=house", "-c", "user.email=house@localhost"], arguments].concat()
}

fn record(root: &Path, listed: &Listed, commit: &str, date: &str) -> Result<(), String> {
    git(root, &["add", "-A"])?;
    let subject = format!("Refresh {} to {}, {date}", listed.name, short(commit));
    let body = format!("{} at {commit}, was {}.", listed.upstream, listed.commit);
    git(root, &["commit", "-q", "-m", &subject, "-m", &body]).map(drop)
}

/// A changed licence is for a person to read before the push.
fn licence_note(root: &Path, listed: &Listed) -> Result<String, String> {
    let Some(file) = listed.licence_file.as_deref() else { return Ok(String::new()) };
    let names = git(root, &["diff", "--name-only", "HEAD~1", "HEAD", "--", file])?;
    let gone = !root.join(file).is_file();
    Ok(match (names.is_empty(), gone) {
        (_, true) => format!("\n  its licence file {file} is gone: read upstream's licence before pushing"),
        (false, false) => format!("\n  its licence {file} changed: read it before pushing"),
        (true, false) => String::new(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const LIST: &str = "# Top.\n\n[[suite]]\nname = \"A\"\npath = \"a\"\ncommit = \"1\"\ndate = \"d1\"\n\n[[suite]]\npath = \"a/b\"\ncommit = \"1\"\ndate = \"d1\"\nchanges = \"None.\"\n";

    #[test]
    fn only_the_suites_own_entry_changes() {
        let suites: Vec<Listed> = ["a", "a/b"].map(listed).into();
        let new = relisted(LIST, &suites[1], "2", "d2").unwrap();
        assert_eq!(new, LIST.replacen("path = \"a/b\"\ncommit = \"1\"\ndate = \"d1\"", "path = \"a/b\"\ncommit = \"2\"\ndate = \"d2\"", 1));
        let new = relisted(LIST, &suites[0], "2", "d2").unwrap();
        assert!(new.contains("path = \"a\"\ncommit = \"2\"") && new.contains("path = \"a/b\"\ncommit = \"1\""));
        assert!(relisted(LIST, &listed("c"), "2", "d2").is_err());
    }

    fn listed(path: &str) -> Listed {
        let entry = format!("name = \"\"\npath = \"{path}\"\nupstream = \"\"\ncommit = \"1\"\ndate = \"d1\"");
        toml::from_str(&entry).unwrap()
    }
}
