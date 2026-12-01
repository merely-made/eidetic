// Copyright 2026 Mark Alan Boykin
// SPDX-License-Identifier: MPL-2.0

//! What a `house remote` run reports: the test results read from cargo's
//! output, a bundle's header, a directory's size, and the versioned JSON
//! record that carries them back.

use std::path::Path;

use crate::json::Json;

/// The record's schema name; a reader refuses any other.
pub const SCHEMA: &str = "house-remote-v1";

/// One test as libtest reported it.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct TestResult {
    /// The test binary without its hash (`murm_transport`), or
    /// `doc-tests <crate>`.
    pub binary: String,
    /// The test's path inside its binary.
    pub name: String,
    /// `ok`, `FAILED`, `ignored` or `bench`.
    pub outcome: String,
}

/// The sums of every `test result:` line.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct Counts {
    /// `test result:` lines read, one per test binary run.
    pub suites: u64,
    pub passed: u64,
    pub failed: u64,
    pub ignored: u64,
    pub measured: u64,
    pub filtered_out: u64,
}

/// Reads cargo test's combined output: each test line under the binary
/// whose `Running` or `Doc-tests` line came before it, and the summaries.
pub fn parse_tests(log: &str) -> (Counts, Vec<TestResult>) {
    let mut counts = Counts::default();
    let mut results = Vec::new();
    let mut binary = String::new();
    for line in log.lines() {
        let t = line.trim();
        if let Some(rest) = t.strip_prefix("Running ") {
            if let Some(name) = running_binary(rest) {
                binary = name;
            }
        } else if let Some(krate) = t.strip_prefix("Doc-tests ") {
            binary = format!("doc-tests {}", krate.trim());
        } else if let Some(rest) = t.strip_prefix("test result: ") {
            add_summary(&mut counts, rest);
        } else if let Some((name, outcome)) = test_line(t) {
            results.push(TestResult { binary: binary.clone(), name, outcome });
        }
    }
    (counts, results)
}

/// `unittests src/lib.rs (/b/debug/deps/murm_transport-0a1b2c3d4e5f6a7b)`
/// to `murm_transport`; the path may be a Windows one ending in `.exe`.
fn running_binary(rest: &str) -> Option<String> {
    let path = rest.rsplit_once('(')?.1.strip_suffix(')')?;
    let file = path.rsplit(['/', '\\']).next()?;
    let file = file.strip_suffix(".exe").unwrap_or(file);
    Some(match file.rsplit_once('-') {
        Some((stem, hash)) if hash.len() >= 8 && hash.bytes().all(|b| b.is_ascii_hexdigit()) => stem.to_string(),
        _ => file.to_string(),
    })
}

/// `test a::b ... ok` (or `FAILED`, `ignored`, `ignored, <reason>`, `bench`).
fn test_line(t: &str) -> Option<(String, String)> {
    let (name, outcome) = t.strip_prefix("test ")?.rsplit_once(" ... ")?;
    let outcome = outcome.split(',').next()?.trim();
    let outcome = match outcome {
        "ok" | "FAILED" | "ignored" => outcome,
        o if o.starts_with("bench") => "bench",
        _ => return None,
    };
    Some((name.to_string(), outcome.to_string()))
}

/// `ok. 12 passed; 0 failed; 1 ignored; 0 measured; 0 filtered out; finished in 0.01s`.
fn add_summary(counts: &mut Counts, rest: &str) {
    counts.suites += 1;
    let body = rest.split_once(". ").map_or(rest, |(_, b)| b);
    for part in body.split(';') {
        let mut words = part.split_whitespace();
        let (Some(n), Some(what)) = (words.next().and_then(|n| n.parse::<u64>().ok()), words.next()) else {
            continue;
        };
        match what {
            "passed" => counts.passed += n,
            "failed" => counts.failed += n,
            "ignored" => counts.ignored += n,
            "measured" => counts.measured += n,
            "filtered" => counts.filtered_out += n,
            _ => {}
        }
    }
}

/// A bundle's header: the commits it requires the receiver to have, and
/// the refs it carries as `(sha, refname)`.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct BundleHeader {
    pub prerequisites: Vec<String>,
    pub refs: Vec<(String, String)>,
}

/// Reads a v2 or v3 bundle header from the bundle's first bytes, up to the
/// blank line that ends it.
///
/// # Errors
/// The bytes do not start with a bundle signature, or the header has no end.
pub fn parse_bundle_header(bytes: &[u8]) -> Result<BundleHeader, String> {
    let end = bytes.windows(2).position(|w| w == b"\n\n").ok_or("the bundle header has no end")?;
    let text = std::str::from_utf8(&bytes[..end]).map_err(|_| "the bundle header is not UTF-8")?;
    let mut lines = text.lines();
    match lines.next() {
        Some("# v2 git bundle" | "# v3 git bundle") => {}
        other => return Err(format!("not a git bundle: {other:?}")),
    }
    let mut header = BundleHeader::default();
    for line in lines {
        if line.starts_with('@') {
            continue;
        }
        if let Some(pre) = line.strip_prefix('-') {
            header.prerequisites.push(pre.split_whitespace().next().unwrap_or_default().to_string());
        } else if let Some((sha, name)) = line.split_once(' ') {
            header.refs.push((sha.to_string(), name.to_string()));
        }
    }
    Ok(header)
}

/// Bytes of every file under `dir`, symlinks not followed; 0 when absent.
pub fn dir_bytes(dir: &Path) -> u64 {
    let Ok(entries) = std::fs::read_dir(dir) else { return 0 };
    entries
        .flatten()
        .map(|e| match e.file_type() {
            Ok(t) if t.is_dir() => dir_bytes(&e.path()),
            Ok(t) if t.is_file() => e.metadata().map_or(0, |m| m.len()),
            _ => 0,
        })
        .sum()
}

/// How the remote command ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ending {
    /// It exited with this code (`None` for a signal).
    Exited(Option<i32>),
    /// The free-space floor stopped it.
    Stopped,
}

/// The repository part of a record; a list, so a multi-repository run adds
/// entries rather than a new schema.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RepoEntry {
    pub name: String,
    pub branch: String,
    pub commit: String,
    /// `full`, `incremental` or `none` (the host had the commit).
    pub bundle: String,
    pub bundle_bytes: u64,
    pub dirty_before: u64,
    pub dirty_after: u64,
}

/// Everything a record holds.
#[derive(Debug, Clone)]
pub struct Record {
    pub host: String,
    pub started_unix: u64,
    pub repos: Vec<RepoEntry>,
    pub worktree: String,
    pub build_dir: String,
    pub command: Vec<String>,
    pub floor_gb: f64,
    pub ending: Ending,
    pub wall_s: f64,
    pub build_dir_bytes: u64,
    pub free_before: Option<u64>,
    pub free_after: Option<u64>,
    pub counts: Counts,
    pub results: Vec<TestResult>,
    pub log: String,
}

fn int(n: u64) -> Json {
    Json::Int(i64::try_from(n).unwrap_or(i64::MAX))
}

fn opt(n: Option<u64>) -> Json {
    n.map_or(Json::Null, int)
}

fn obj(entries: Vec<(&str, Json)>) -> Json {
    Json::Obj(entries.into_iter().map(|(k, v)| (k.to_string(), v)).collect())
}

impl Record {
    /// The record as JSON, keys in a fixed order.
    pub fn to_json(&self) -> Json {
        let repos = self.repos.iter().map(|r| {
            obj(vec![
                ("name", Json::Str(r.name.clone())),
                ("branch", Json::Str(r.branch.clone())),
                ("commit", Json::Str(r.commit.clone())),
                ("bundle", Json::Str(r.bundle.clone())),
                ("bundle_bytes", int(r.bundle_bytes)),
                ("dirty_before", int(r.dirty_before)),
                ("dirty_after", int(r.dirty_after)),
            ])
        });
        let (outcome, code) = match self.ending {
            Ending::Exited(code) => ("exited", code.map_or(Json::Null, |c| Json::Int(c.into()))),
            Ending::Stopped => ("stopped", Json::Null),
        };
        let c = self.counts;
        let results = self.results.iter().map(|t| {
            obj(vec![
                ("binary", Json::Str(t.binary.clone())),
                ("name", Json::Str(t.name.clone())),
                ("outcome", Json::Str(t.outcome.clone())),
            ])
        });
        obj(vec![
            ("schema", Json::Str(SCHEMA.into())),
            ("host", Json::Str(self.host.clone())),
            ("started_unix", int(self.started_unix)),
            ("repos", Json::Arr(repos.collect())),
            ("worktree", Json::Str(self.worktree.clone())),
            ("build_dir", Json::Str(self.build_dir.clone())),
            ("command", crate::json::strings(self.command.clone())),
            ("floor_gb", Json::Float(self.floor_gb)),
            ("outcome", Json::Str(outcome.into())),
            ("exit_code", code),
            ("wall_s", Json::Float((self.wall_s * 10.0).round() / 10.0)),
            ("build_dir_bytes", int(self.build_dir_bytes)),
            ("free_bytes_before", opt(self.free_before)),
            ("free_bytes_after", opt(self.free_after)),
            (
                "tests",
                obj(vec![
                    ("suites", int(c.suites)),
                    ("passed", int(c.passed)),
                    ("failed", int(c.failed)),
                    ("ignored", int(c.ignored)),
                    ("measured", int(c.measured)),
                    ("filtered_out", int(c.filtered_out)),
                ]),
            ),
            ("results", Json::Arr(results.collect())),
            ("log", Json::Str(self.log.clone())),
        ])
    }
}

/// What the caller needs from a fetched record: one line for the terminal
/// and the exit code to pass on.
#[derive(Debug, PartialEq, Eq)]
pub struct Summary {
    pub line: String,
    pub exit: u8,
}

/// Checks a fetched record's schema and reads its summary.
///
/// # Errors
/// Not JSON, another schema, or a field the schema requires is missing.
pub fn summarize(text: &str) -> Result<Summary, String> {
    let json = crate::json::parse(text)?;
    match json.get("schema").and_then(Json::as_str) {
        Some(SCHEMA) => {}
        other => return Err(format!("the record's schema is {other:?}, not {SCHEMA}")),
    }
    let field = |k: &str| json.get(k).ok_or_else(|| format!("the record has no {k}"));
    let repo = match field("repos")? {
        Json::Arr(a) if !a.is_empty() => &a[0],
        _ => return Err("the record names no repository".into()),
    };
    let tests = field("tests")?;
    let n = |k: &str| tests.get(k).map_or(0, Json::py_int);
    let outcome = field("outcome")?.as_str().unwrap_or_default();
    let exit = match outcome {
        "stopped" => crate::watch::FLOOR_EXIT,
        _ => match field("exit_code")? {
            Json::Int(c) => u8::try_from(*c).unwrap_or(1),
            _ => 1,
        },
    };
    let commit = repo.get("commit").and_then(Json::as_str).unwrap_or_default();
    // Display only.
    #[allow(clippy::cast_precision_loss)]
    let gb = field("build_dir_bytes")?.py_int() as f64 / 1_073_741_824.0;
    let line = format!(
        "{} {} at {}: {outcome} {exit}, {} passed, {} failed, {} ignored in {} suites, dirty {} then {}, {} s, build dir {:.2} GB",
        field("host")?.as_str().unwrap_or_default(),
        repo.get("name").and_then(Json::as_str).unwrap_or_default(),
        commit.get(..12).unwrap_or(commit),
        n("passed"),
        n("failed"),
        n("ignored"),
        n("suites"),
        repo.get("dirty_before").map_or(0, Json::py_int),
        repo.get("dirty_after").map_or(0, Json::py_int),
        field("wall_s")?.py_str(),
        gb,
    );
    Ok(Summary { line, exit })
}
