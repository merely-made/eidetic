use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};

use super::scan::{self, ORG};
use crate::json;
use crate::resolved::{REF, elsewhere, git_out};
use crate::text::py_path;

const CLONE_WORKERS: usize = 6;

fn git_text(args: &[&str], dir: &Path) -> Option<String> {
    let out = git_out(args, Some(dir))?;
    Some(String::from_utf8_lossy(&out).trim().to_string())
}

pub fn head(dir: &Path) -> Option<String> {
    git_text(&["rev-parse", "HEAD"], dir)
}

pub fn identify(dir: &Path) -> Option<String> {
    match git_text(&["config", "--get", "remote.origin.url"], dir).filter(|o| !o.is_empty()) {
        Some(origin) => scan::repo_of_url(&origin),
        None => dir.file_name().map(|n| n.to_string_lossy().into_owned()),
    }
}

/// The directory holding the main checkout, also when `top` is a worktree elsewhere.
pub fn family_of(top: &Path) -> Option<PathBuf> {
    let common = git_text(&["rev-parse", "--path-format=absolute", "--git-common-dir"], top)?;
    Path::new(&common).parent()?.parent().map(Path::to_path_buf)
}

pub fn local(family_dir: &Path) -> Result<BTreeMap<String, PathBuf>, String> {
    let mut repos = BTreeMap::new();
    for (name, dirs) in checkouts(family_dir)? {
        if let [first, second, ..] = &dirs[..] {
            return Err(format!(
                "two checkouts of {name}: {} and {}; name one family directory",
                py_path(first),
                py_path(second)
            ));
        }
        repos.extend(dirs.into_iter().map(|dir| (name.clone(), dir)));
    }
    Ok(repos)
}

/// As `local`, but of two checkouts of one repository, the one whose `origin/main`
/// is the later commit.
pub fn latest(family_dir: &Path) -> Result<BTreeMap<String, PathBuf>, String> {
    let fetched = |dir: &PathBuf| -> i64 {
        git_text(&["log", "-1", "--format=%ct", "refs/remotes/origin/main"], dir).and_then(|t| t.parse().ok()).unwrap_or(-1)
    };
    let pick = |mut dirs: Vec<PathBuf>| if dirs.len() > 1 { dirs.into_iter().max_by_key(fetched) } else { dirs.pop() };
    Ok(checkouts(family_dir)?.into_iter().filter_map(|(name, dirs)| Some((name, pick(dirs)?))).collect())
}

fn checkouts(family_dir: &Path) -> Result<BTreeMap<String, Vec<PathBuf>>, String> {
    let mut children: Vec<PathBuf> =
        std::fs::read_dir(family_dir).map_err(|e| format!("{}: {e}", py_path(family_dir)))?.flatten().map(|e| e.path()).collect();
    children.sort();
    let mut repos: BTreeMap<String, Vec<PathBuf>> = BTreeMap::new();
    for child in children {
        let hidden = child.file_name().is_some_and(|n| n.to_string_lossy().starts_with('.'));
        if !child.is_dir() || hidden {
            continue;
        }
        let Some(name) = identify(&child) else { continue };
        repos.entry(name).or_default().push(child);
    }
    Ok(repos)
}

pub fn remote(workdir: &Path, only: &BTreeSet<String>) -> Result<BTreeMap<String, PathBuf>, String> {
    let listing = Command::new("gh")
        .args(["repo", "list", ORG, "--limit", "300", "--no-archived", "--json", "name"])
        .stdin(Stdio::null())
        .output()
        .map_err(|e| format!("gh: {e}"))?;
    if !listing.status.success() {
        return Err(format!("gh repo list failed: {}", String::from_utf8_lossy(&listing.stderr).trim()));
    }
    let parsed = json::parse(&String::from_utf8_lossy(&listing.stdout))?;
    let mut names: Vec<String> = match parsed {
        json::Json::Arr(items) => items.iter().filter_map(|i| i.get("name")?.as_str().map(str::to_string)).collect(),
        _ => return Err("gh repo list did not print a list".into()),
    };
    names.sort();
    if !only.is_empty() {
        names.retain(|n| only.contains(n));
    }
    let results: Mutex<Vec<Option<std::io::Result<Output>>>> = Mutex::new((0..names.len()).map(|_| None).collect());
    let next = AtomicUsize::new(0);
    std::thread::scope(|s| {
        for _ in 0..CLONE_WORKERS {
            s.spawn(|| {
                loop {
                    let i = next.fetch_add(1, Ordering::SeqCst);
                    let Some(name) = names.get(i) else { break };
                    let done = clone(workdir, name);
                    results.lock().expect("clone results")[i] = Some(done);
                }
            });
        }
    });
    let mut repos = BTreeMap::new();
    for (name, done) in names.iter().zip(results.into_inner().expect("clone results")) {
        match done {
            Some(Ok(out)) if out.status.success() => {
                repos.insert(name.clone(), workdir.join(name));
            }
            Some(Ok(out)) => eprintln!("warning: cannot clone {name}: {}", String::from_utf8_lossy(&out.stderr).trim()),
            Some(Err(e)) => eprintln!("warning: cannot clone {name}: {e}"),
            None => eprintln!("warning: cannot clone {name}: not attempted"),
        }
    }
    Ok(repos)
}

fn clone(workdir: &Path, name: &str) -> std::io::Result<Output> {
    let target = workdir.join(name);
    let url = format!("https://github.com/{ORG}/{name}.git");
    let mut cmd = Command::new("git");
    let out = elsewhere(&mut cmd)
        .args(["clone", "-q", "--depth", "1", &url])
        .arg(&target)
        .env("GIT_TERMINAL_PROMPT", "0")
        .stdin(Stdio::null())
        .output()?;
    if out.status.success() {
        let notes = format!("refs/notes/{REF}:refs/notes/{REF}");
        let mut cmd = Command::new("git");
        let _ = elsewhere(&mut cmd)
            .args(["fetch", "-q", "--depth", "1", "origin", &notes])
            .current_dir(&target)
            .env("GIT_TERMINAL_PROMPT", "0")
            .stdin(Stdio::null())
            .output();
    }
    Ok(out)
}
