// Copyright 2026 Mark Alan Boykin
// SPDX-License-Identifier: MPL-2.0

//! `house convergence [--manifest PATH]... [--repo NAME] [--all] | --list`: fails
//! when a convergence-set crate resolves at two versions, or a family crate
//! from two sources. The set, the family rule and the owner's grants are
//! `convergence.toml`, compiled in. Any other duplicate passes; `--all`
//! prints every duplicated crate and its versions, one per line. Where a
//! workspace keeps a `deny.toml`, cargo-deny's other bans (wrappers, denied
//! crates) run against it too, with duplicates allowed. A lock holding one
//! git source at two revisions fails in their place (`split`).

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::process::{Command, ExitCode};

use crate::args::Options;

const SHIPPED: &str = include_str!("convergence.toml");
const USAGE: &str = "usage: house convergence [--manifest PATH]... [--repo NAME] [--rows FEATURE,...] [--targets TRIPLE,...] [--all] | house convergence --list";
const REGISTRY: &str = "registry+https://github.com/rust-lang/crates.io-index";
/// The group a family crate is reported under.
pub const FAMILY: &str = "family";

/// Crates that must agree, under one name.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Group {
    pub name: String,
    /// A crate name, or a prefix ending in `*`.
    pub crates: Vec<String>,
}

/// One version of a set crate the owner lets through in one repository.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Grant {
    pub repo: String,
    pub krate: String,
    pub version: String,
    /// The workspaces it applies in, as directories from the repository
    /// root (`.` for the root): `workspaces` in the file, `["."]` if absent.
    pub workspaces: Vec<String>,
}

/// The convergence list.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct List {
    /// Git URL prefixes of family sources; a path is always family.
    pub family: Vec<String>,
    pub groups: Vec<Group>,
    pub grants: Vec<Grant>,
}

fn strings(v: Option<&toml::Value>, what: &str) -> Result<Vec<String>, String> {
    let items = v.and_then(toml::Value::as_array).ok_or_else(|| format!("{what} is not an array"))?;
    items.iter().map(|i| i.as_str().map(str::to_string).ok_or_else(|| format!("{what} holds a non-string"))).collect()
}

fn field(t: &toml::Value, key: &str, what: &str) -> Result<String, String> {
    match t.get(key).and_then(toml::Value::as_str).map(str::trim) {
        Some(s) if !s.is_empty() => Ok(s.to_string()),
        _ => Err(format!("{what} needs `{key}`")),
    }
}

fn tables<'a>(table: &'a toml::Table, key: &str) -> Result<&'a [toml::Value], String> {
    match table.get(key) {
        None => Ok(&[]),
        Some(v) => v.as_array().map(Vec::as_slice).ok_or_else(|| format!("`{key}` is not an array of tables")),
    }
}

impl List {
    /// Reads a list.
    ///
    /// # Errors
    /// Text that is not TOML, a group with no name or crates, or a grant
    /// missing its repository, crate, version, `by` or `until`.
    pub fn parse(text: &str) -> Result<List, String> {
        let table: toml::Table = text.parse().map_err(|e| format!("convergence list: {e}"))?;
        let family = strings(table.get("family"), "`family`")?;
        let mut groups = Vec::new();
        for g in tables(&table, "group")? {
            let name = field(g, "name", "a group")?;
            let crates = strings(g.get("crates"), &format!("group {name}: `crates`"))?;
            if crates.is_empty() {
                return Err(format!("group {name} names no crate"));
            }
            groups.push(Group { name, crates });
        }
        let mut grants = Vec::new();
        for g in tables(&table, "grant")? {
            let krate = field(g, "crate", "a grant")?;
            let what = format!("the grant for {krate}");
            field(g, "by", &what)?;
            field(g, "until", &what)?;
            let workspaces = match g.get("workspaces") {
                None => vec![".".to_string()],
                some => strings(some, &format!("{what}: `workspaces`"))?,
            };
            grants.push(Grant { repo: field(g, "repo", &what)?, version: field(g, "version", &what)?, krate, workspaces });
        }
        Ok(List { family, groups, grants })
    }

    /// The list this binary carries.
    ///
    /// # Panics
    /// Never for the file the crate ships; a malformed one is a build bug
    /// the tests catch.
    pub fn shipped() -> List {
        List::parse(SHIPPED).expect("convergence.toml")
    }

    /// The group whose rows name `krate`.
    pub fn group_of(&self, krate: &str) -> Option<&str> {
        let hit = |row: &String| match row.strip_suffix('*') {
            Some(prefix) => krate.starts_with(prefix),
            None => row == krate,
        };
        self.groups.iter().find(|g| g.crates.iter().any(hit)).map(|g| g.name.as_str())
    }

    /// Whether a package source is family: a path, or a family git URL.
    pub fn family_source(&self, source: Option<&str>) -> bool {
        let Some(source) = source else { return true };
        let Some(git) = source.strip_prefix("git+") else { return false };
        let key = url_key(git);
        self.family.iter().any(|prefix| key.starts_with(&url_key(prefix)))
    }
}

/// A git URL as `host/path/`, whatever its spelling: no scheme, user, query,
/// fragment or `.git`, lowercase, and scp's `host:path` read as `host/path`.
/// `https://github.com/Merely-Made/genet.git?branch=main`,
/// `ssh://git@github.com/merely-made/genet` and `git@github.com:merely-made/genet`
/// all give `github.com/merely-made/genet/`.
pub fn url_key(url: &str) -> String {
    let url = url.to_ascii_lowercase();
    let url = url.split(['?', '#']).next().unwrap_or_default();
    let (rest, scp) = match url.split_once("://") {
        Some((_, rest)) => (rest, false),
        None => (url, true),
    };
    let rest = rest.split_once('@').map_or(rest, |(_, host)| host);
    let rest = if scp { rest.replacen(':', "/", 1) } else { rest.to_string() };
    let rest = rest.trim_end_matches('/');
    format!("{}/", rest.strip_suffix(".git").unwrap_or(rest))
}

/// One resolved copy of a crate.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Copy {
    pub version: String,
    /// Cargo's source without the commit; `None` for a path.
    pub source: Option<String>,
    /// The packages that depend on this copy, as `name version`.
    pub holders: BTreeSet<String>,
}

impl Copy {
    /// The source as a report line names it.
    pub fn place(&self) -> String {
        match self.source.as_deref() {
            None => "a path".into(),
            Some(REGISTRY) => "crates.io".into(),
            Some(s) => s.trim_start_matches("git+").replace("https://github.com/", "git "),
        }
    }
}

/// The source of one `cargo tree --format {p}` line, as cargo metadata
/// spells it without the commit: `None` for a path.
fn tree_source(groups: &[&str]) -> Option<String> {
    for g in groups {
        if *g == "*" || *g == "proc-macro" {
            continue;
        }
        if let Some(name) = g.strip_prefix("registry `").and_then(|r| r.strip_suffix('`')) {
            return Some(format!("registry+{name}"));
        }
        if g.contains("://") || g.starts_with("git@") {
            return Some(format!("git+{}", g.split('#').next().unwrap_or(g)));
        }
        let drive = g.as_bytes().get(1) == Some(&b':') && g.as_bytes()[0].is_ascii_alphabetic();
        if g.starts_with('/') || g.starts_with('\\') || drive {
            return None;
        }
    }
    Some(REGISTRY.to_string())
}

/// Every crate a workspace builds, with its resolved copies, from `cargo
/// tree --prefix depth --format {p}` output: cargo's own resolver, per
/// target, over normal and build edges, so an optional dependency counts
/// only where its features are on (cargo metadata unifies features across
/// targets and dev-dependencies and lists more).
///
/// # Errors
/// A line that does not read as `<depth><name> v<version>`.
pub fn graph(tree: &str) -> Result<BTreeMap<String, Vec<Copy>>, String> {
    let mut out: BTreeMap<String, Vec<Copy>> = BTreeMap::new();
    let mut path: Vec<String> = Vec::new();
    for line in tree.lines().map(str::trim_end).filter(|l| !l.is_empty()) {
        let digits = line.len() - line.trim_start_matches(|c: char| c.is_ascii_digit()).len();
        let Ok(depth) = line[..digits].parse::<usize>() else { continue };
        let rest = &line[digits..];
        let bad = || format!("cargo tree: unreadable line {line:?}");
        let (name, rest) = rest.split_once(' ').ok_or_else(bad)?;
        let (version, rest) = rest.split_once(' ').unwrap_or((rest, ""));
        let version = version.strip_prefix('v').ok_or_else(bad)?;
        let groups: Vec<&str> = rest.split(" (").map(|g| g.trim().trim_start_matches('(').trim_end_matches(')')).filter(|g| !g.is_empty()).collect();
        let source = tree_source(&groups);
        path.truncate(depth);
        let holder = path.last().cloned();
        path.push(format!("{name} {version}"));
        let copies = out.entry(name.to_string()).or_default();
        let at = copies.iter().position(|c| c.version == version && c.source == source).unwrap_or_else(|| {
            copies.push(Copy { version: version.to_string(), source, holders: BTreeSet::new() });
            copies.len() - 1
        });
        copies[at].holders.extend(holder);
    }
    out.values_mut().for_each(|copies| copies.sort());
    Ok(out)
}

/// `cargo tree` for the workspace at `manifest` with `selection` (packages
/// and features: `rows::all_features` for every member and feature) for one
/// target triple (`all` for every target),
/// normal and build edges, from the manifest's directory so its
/// `.cargo/config.toml` holds.
///
/// # Errors
/// Cargo failing, with its first error line.
pub fn tree(manifest: &Path, selection: &[String], target: &str) -> Result<String, String> {
    let manifest = std::path::absolute(manifest).map_err(|e| format!("{}: {e}", manifest.display()))?;
    let dir = manifest.parent().unwrap_or(Path::new("."));
    let out = Command::new("cargo")
        .arg("tree")
        .args(selection)
        .args(["--target", target, "-e", "normal,build"])
        .args(["--prefix", "depth", "--format", "{p}", "--color", "never", "--manifest-path"])
        .arg(&manifest)
        .current_dir(dir)
        .stdin(std::process::Stdio::null())
        .output()
        .map_err(|e| format!("cargo tree: {e}"))?;
    if !out.status.success() {
        let err = String::from_utf8_lossy(&out.stderr);
        let first = err.lines().find(|l| l.starts_with("error")).unwrap_or("failed").trim().to_string();
        return Err(format!("cargo tree for {}: {first}", manifest.display()));
    }
    Ok(String::from_utf8_lossy(&out.stdout).into_owned())
}

/// Why a crate fails.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// More than one version.
    Versions,
    /// A family crate at one version from more than one source.
    Sources,
}

/// A crate that fails the check, with the copies no grant covers.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Finding {
    pub name: String,
    pub group: String,
    pub kind: Kind,
    pub copies: Vec<Copy>,
}

fn fails(copies: &[&Copy], family: bool) -> Option<Kind> {
    let versions: BTreeSet<&str> = copies.iter().map(|c| c.version.as_str()).collect();
    match (versions.len(), copies.len()) {
        (2.., _) => Some(Kind::Versions),
        (_, 2..) if family => Some(Kind::Sources),
        _ => None,
    }
}

/// The crates of `graph` that fail in the workspace `workspace` of `repo`
/// (`.` for its root), and the indexes of the grants that let a copy through.
pub fn check(list: &List, repo: &str, workspace: &str, graph: &BTreeMap<String, Vec<Copy>>) -> (Vec<Finding>, BTreeSet<usize>) {
    let mut findings = Vec::new();
    let mut used = BTreeSet::new();
    for (name, copies) in graph {
        let family = copies.iter().any(|c| list.family_source(c.source.as_deref()));
        let group = if family { Some(FAMILY) } else { list.group_of(name) };
        let Some(group) = group else { continue };
        let all: Vec<&Copy> = copies.iter().collect();
        if fails(&all, family).is_none() {
            continue;
        }
        let applies = |g: &Grant| g.repo == repo && g.workspaces.iter().any(|w| w == workspace);
        let grant = |c: &Copy| list.grants.iter().position(|g| applies(g) && g.krate == *name && g.version == c.version);
        used.extend(all.iter().filter_map(|c| grant(c)));
        let kept: Vec<&Copy> = all.into_iter().filter(|c| grant(c).is_none()).collect();
        if let Some(kind) = fails(&kept, family) {
            let copies = kept.into_iter().cloned().collect();
            findings.push(Finding { name: name.clone(), group: group.to_string(), kind, copies });
        }
    }
    (findings, used)
}

/// Each grant for `repo` with a `checked` workspace it names where it let
/// nothing through, given the (grant, workspace) pairs `used`.
pub fn stale<'a>(
    list: &'a List,
    repo: &str,
    checked: &BTreeSet<String>,
    used: &BTreeSet<(usize, String)>,
) -> Vec<(&'a Grant, String)> {
    let mut out = Vec::new();
    for (i, g) in list.grants.iter().enumerate().filter(|(_, g)| g.repo == repo) {
        for w in g.workspaces.iter().filter(|w| checked.contains(*w) && !used.contains(&(i, (*w).clone()))) {
            out.push((g, w.clone()));
        }
    }
    out
}

/// Notes on what the resolve in `workspace_dir` may not show: a local Cargo
/// configuration that patches or overrides sources (it can merge two
/// sources a fresh clone keeps apart), and a lock older than a day (it can
/// hold an older graph than the manifests name). Each is one line.
pub fn notes(workspace_dir: &Path) -> Vec<String> {
    let mut out = Vec::new();
    let start = std::path::absolute(workspace_dir).unwrap_or_else(|_| workspace_dir.to_path_buf());
    for dir in start.ancestors() {
        for name in ["config.toml", "config"] {
            let path = dir.join(".cargo").join(name);
            let Ok(text) = std::fs::read_to_string(&path) else { continue };
            let patches = text.lines().any(|l| {
                let l = l.trim_start();
                l.starts_with("[patch") || l.starts_with("paths") || l.starts_with("[source")
            });
            if patches {
                out.push(format!(
                    "note: {} patches or replaces sources; a fresh clone may resolve two sources this run merged",
                    path.display()
                ));
            }
        }
    }
    let lock = start.join("Cargo.lock");
    let age = std::fs::metadata(&lock).and_then(|m| m.modified()).ok().and_then(|t| t.elapsed().ok());
    if let Some(age) = age.filter(|a| a.as_secs() > 24 * 3600) {
        out.push(format!(
            "note: {} was written {} days ago; `cargo update` there gives the graph main resolves today",
            lock.display(),
            age.as_secs() / 86400
        ));
    }
    out
}

/// The workspace a manifest path names: its directory with `/` separators,
/// `.` for a manifest at the root.
pub fn workspace_of(manifest: &str) -> String {
    let dir = manifest.replace('\\', "/");
    let dir = dir.strip_suffix("Cargo.toml").unwrap_or(&dir).trim_end_matches('/');
    let dir = dir.strip_prefix("./").unwrap_or(dir);
    if dir.is_empty() || dir == "." { ".".into() } else { dir.to_string() }
}

/// The report lines for one finding in the workspace at `manifest`.
pub fn report(manifest: &str, f: &Finding) -> String {
    let what = match f.kind {
        Kind::Versions => format!("{} versions", f.copies.iter().map(|c| &c.version).collect::<BTreeSet<_>>().len()),
        Kind::Sources => format!("{} sources", f.copies.len()),
    };
    let mut out = format!("house convergence: {manifest}: {} ({}) has {what}\n", f.name, f.group);
    for c in &f.copies {
        let held: Vec<&str> = c.holders.iter().map(String::as_str).take(4).collect();
        let more = if c.holders.len() > held.len() { format!(" and {} more", c.holders.len() - held.len()) } else { String::new() };
        let by = if held.is_empty() { "a workspace member".to_string() } else { format!("held by {}{more}", held.join(", ")) };
        out.push_str(&format!("  {} from {}, {by}\n", c.version, c.place()));
    }
    out
}

/// cargo-deny's bans for the workspace at `manifest`, against the
/// `deny.toml` beside it, with duplicates allowed: they are this check's.
/// `Ok(false)` when there is no `deny.toml`.
///
/// # Errors
/// cargo-deny failing to start, or finding a ban (its report is on stderr).
pub fn other_bans(manifest: &Path) -> Result<bool, String> {
    let dir = manifest.parent().filter(|d| !d.as_os_str().is_empty()).unwrap_or(Path::new("."));
    let config = dir.join("deny.toml");
    if !config.is_file() {
        return Ok(false);
    }
    let status = Command::new("cargo")
        .args(["deny", "--manifest-path"])
        .arg(manifest)
        .args(["--workspace", "--all-features", "--config"])
        .arg(&config)
        .args(["check", "-A", "duplicate", "bans"])
        .status()
        .map_err(|e| format!("cargo deny: {e}"))?;
    if status.success() { Ok(true) } else { Err(format!("cargo deny bans failed for {}", manifest.display())) }
}

/// The repository's name: the last segment of its origin URL.
pub(crate) fn origin_repo() -> Option<String> {
    let out = Command::new("git").args(["config", "--get", "remote.origin.url"]).output().ok()?;
    let url = String::from_utf8_lossy(&out.stdout).trim().trim_end_matches('/').trim_end_matches(".git").to_string();
    url.rsplit(['/', ':']).next().filter(|n| !n.is_empty()).map(str::to_string)
}

/// `--rows a,b,c` as its features.
fn split_rows(rows: &str) -> Vec<String> {
    rows.split(',').map(str::trim).filter(|s| !s.is_empty()).map(str::to_string).collect()
}

/// The passes for the workspace at `manifest` (every member and feature, or
/// with `rows` each member's default build and one pass per row, D19) and
/// the targets each runs on: `targets` when given, else the desktop triples,
/// and wasm32 too when a member depends on wasm-bindgen, js-sys or web-sys
/// (D23).
fn passes_for(manifest: &Path, rows: &[String], targets: &[String]) -> Result<(Vec<rows::Pass>, Vec<String>), String> {
    let metadata = rows::metadata(manifest)?;
    let targets = if targets.is_empty() { rows::targets(&metadata)? } else { targets.to_vec() };
    if rows.is_empty() {
        return Ok((rows::all_features(), targets));
    }
    let members = rows::members(&metadata)?;
    Ok((rows::passes(&members, rows), targets))
}

/// A finding's place: the manifest, then the pass and targets in brackets.
fn pass_label(manifest: &str, pass: &str, on: &[&str]) -> String {
    let on = on.join(", ");
    if pass.is_empty() { format!("{manifest} [{on}]") } else { format!("{manifest} [{pass}; {on}]") }
}

/// `--all`'s lines: every duplicated crate with its versions and sources.
fn print_duplicates(label: &str, graph: &BTreeMap<String, Vec<Copy>>) {
    for (name, copies) in graph.iter().filter(|(_, c)| c.len() > 1) {
        let each: Vec<String> = copies.iter().map(|c| format!("{} from {}", c.version, c.place())).collect();
        println!("{label}: {name}: {}", each.join("; "));
    }
}

/// The `convergence` command line, without `convergence` itself.
pub fn run(args: &[String]) -> ExitCode {
    let options = match Options::parse(args, &["list", "all"], &["manifest", "repo", "rows", "targets"]) {
        Ok(o) => o,
        Err(e) => {
            eprintln!("house convergence: {e}\n{USAGE}");
            return ExitCode::from(2);
        }
    };
    if options.flag("list") {
        print!("{SHIPPED}");
        return ExitCode::SUCCESS;
    }
    let Some(repo) = options.value("repo").map(str::to_string).or_else(origin_repo) else {
        eprintln!("house convergence: no origin to name the repository; pass --repo NAME");
        return ExitCode::from(2);
    };
    let list = List::shipped();
    let default = ["Cargo.toml".to_string()];
    let manifests = if options.all("manifest").is_empty() { &default[..] } else { options.all("manifest") };
    let rows: Vec<String> = options.value("rows").map(split_rows).unwrap_or_default();
    let targets: Vec<String> = options.value("targets").map(split_rows).unwrap_or_default();
    let (mut failed, mut used, mut checked) = (false, BTreeSet::new(), BTreeSet::new());
    for manifest in manifests {
        let plan = match passes_for(Path::new(manifest), &rows, &targets) {
            Ok(p) => p,
            Err(e) => {
                eprintln!("house convergence: {e}");
                return ExitCode::from(2);
            }
        };
        let workspace = workspace_of(manifest);
        checked.insert(workspace.clone());
        let (passes, targets) = plan;
        for pass in passes {
            // One finding per crate, with every target it shows on.
            let mut found: BTreeMap<String, (Finding, Vec<&str>)> = BTreeMap::new();
            for target in &targets {
                let graph = match tree(Path::new(manifest), &pass.args, target).and_then(|t| graph(&t)) {
                    Ok(g) => g,
                    Err(e) => {
                        eprintln!("house convergence: {e}");
                        return ExitCode::from(2);
                    }
                };
                if options.flag("all") {
                    print_duplicates(&pass_label(manifest, &pass.label, &[rows::short(target)]), &graph);
                }
                let (findings, granted) = check(&list, &repo, &workspace, &graph);
                used.extend(granted.into_iter().map(|i| (i, workspace.clone())));
                for f in findings {
                    found.entry(f.name.clone()).or_insert_with(|| (f, Vec::new())).1.push(rows::short(target));
                }
            }
            for (f, on) in found.values() {
                eprint!("{}", report(&pass_label(manifest, &pass.label, on), f));
                failed = true;
            }
        }
        let dir = Path::new(manifest).parent().filter(|d| !d.as_os_str().is_empty()).unwrap_or(Path::new("."));
        for note in notes(dir) {
            eprintln!("house convergence: {note}");
        }
        // cargo-deny panics on a split lock, so the split is the finding.
        let splits = split::lines(Path::new(manifest));
        for line in &splits {
            eprintln!("house convergence: {line}");
            failed = true;
        }
        if splits.is_empty()
            && let Err(e) = other_bans(Path::new(manifest))
        {
            eprintln!("house convergence: {e}");
            failed = true;
        }
    }
    for (g, workspace) in stale(&list, &repo, &checked, &used) {
        let advice = if g.workspaces.len() > 1 {
            format!("drop `{workspace}` from its workspaces in convergence.toml")
        } else {
            "remove it from convergence.toml".to_string()
        };
        eprintln!("house convergence: the grant for {} {} in {repo} lets nothing through in `{workspace}`; {advice}", g.krate, g.version);
        failed = true;
    }
    if failed { ExitCode::FAILURE } else { ExitCode::SUCCESS }
}

pub mod rows;
pub mod split;

#[cfg(test)]
mod tests;
