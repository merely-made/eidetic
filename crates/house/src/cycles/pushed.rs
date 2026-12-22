//! The quick form of the check, for every push: manifests as committed, read out
//! of git, with no clone, no working-tree walk and no locks.

use std::collections::{BTreeMap, BTreeSet};
use std::io::{BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use super::judge::{self, Allowlist, Findings};
use super::scan::{self, Manifest, Roots};
use super::tree;
use crate::resolved::{elsewhere, git_out};
use crate::text;

/// This repository as it stands at `HEAD`, every other as its `origin/main` was last fetched.
pub fn analyse(repos: &BTreeMap<String, PathBuf>, own: &str, allowlist: &Allowlist, dev_warn: bool) -> Result<Findings, String> {
    let read = |name: &str, dir: &Path| committed(dir, if name == own { "HEAD" } else { "refs/remotes/origin/main" });
    let mut scanned = BTreeMap::new();
    let results: Vec<_> = std::thread::scope(|s| {
        let jobs: Vec<_> = repos.iter().map(|(n, d)| (n, s.spawn(move || read(n, d)))).collect();
        jobs.into_iter().map(|(n, j)| (n, j.join().expect("manifest reader"))).collect()
    });
    for (name, found) in results {
        match found {
            Ok(m) => drop(scanned.insert(name.clone(), m)),
            Err(e) if name == own => return Err(format!("{name}: {e}")),
            Err(e) => eprintln!("warning: cannot read {name}: {e}"),
        }
    }
    let roots = Roots::new(&scanned);
    let edges = scanned.iter().flat_map(|(n, m)| scan::manifest_edges(n, m, &roots)).collect();
    Ok(judge::judge(scanned.keys().cloned().collect(), edges, &BTreeMap::new(), allowlist, dev_warn))
}

/// Whether a cycle that is left runs through `own`, which is what a push from it can mend.
pub fn runs_through(f: &Findings, own: &str) -> bool {
    let dev = if f.dev_is_warning { &BTreeSet::new() } else { &f.dev };
    f.strict.iter().chain(dev).any(|(a, _)| scan::repo_of_node(a) == own)
}

fn committed(dir: &Path, rev: &str) -> Result<Vec<Manifest>, String> {
    let listing = git_out(&["ls-tree", "-r", "-z", "--name-only", "--full-tree", rev], Some(dir)).ok_or_else(|| format!("no {rev}"))?;
    let listing = String::from_utf8_lossy(&listing);
    let paths: Vec<&str> = listing
        .split('\0')
        .filter(|p| (*p == "Cargo.toml" || p.ends_with("/Cargo.toml")) && !scan::path_skipped(p))
        .collect();
    let texts = contents(dir, rev, &paths).map_err(|e| format!("git cat-file: {e}"))?;
    let mut out = Vec::new();
    for (rel, body) in paths.iter().zip(texts) {
        let body = text::universal(body.strip_prefix('\u{feff}').unwrap_or(&body));
        match tree::parse(&body) {
            Ok(data) => out.push(Manifest { rel: (*rel).to_string(), data, text: body.to_string() }),
            Err(e) => eprintln!("warning: cannot read {}/{rel} at {rev}: {e}", text::py_path(dir)),
        }
    }
    Ok(out)
}

fn contents(dir: &Path, rev: &str, paths: &[&str]) -> std::io::Result<Vec<String>> {
    let mut cmd = Command::new("git");
    let mut child = elsewhere(&mut cmd)
        .args(["cat-file", "--batch"])
        .current_dir(dir)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()?;
    let mut ask = child.stdin.take().expect("piped stdin");
    let mut answer = BufReader::new(child.stdout.take().expect("piped stdout"));
    let mut out = Vec::new();
    for path in paths {
        writeln!(ask, "{rev}:{path}")?;
        ask.flush()?;
        let mut header = String::new();
        answer.read_line(&mut header)?;
        let size = header.trim_end().rsplit(' ').next().and_then(|n| n.parse::<usize>().ok());
        let size = size.ok_or_else(|| std::io::Error::other(header.trim_end().to_string()))?;
        let mut body = vec![0; size + 1];
        answer.read_exact(&mut body)?;
        body.pop();
        out.push(String::from_utf8_lossy(&body).into_owned());
    }
    drop(ask);
    child.wait()?;
    Ok(out)
}
