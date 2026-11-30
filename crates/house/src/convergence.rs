// Copyright 2026 Mark Alan Boykin
// SPDX-License-Identifier: MPL-2.0

//! `house convergence [--manifest PATH]... [--repo NAME] [--all] | --list`: fails
//! when a convergence-set crate resolves at two versions, or a family crate
//! from two sources. The set, the family rule and the owner's grants are
//! `convergence.toml`, compiled in. Any other duplicate passes; `--all`
//! prints every duplicated crate and its versions, one per line. Where a
//! workspace keeps a `deny.toml`, cargo-deny's other bans (wrappers, denied
//! crates) run against it too, with duplicates allowed.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::process::{Command, ExitCode};

use crate::args::Options;
use crate::json::{self, Json};
use crate::patches::graph::metadata;

const SHIPPED: &str = include_str!("convergence.toml");
const USAGE: &str = "usage: house convergence [--manifest PATH]... [--repo NAME] [--all] | house convergence --list";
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
            grants.push(Grant { repo: field(g, "repo", &what)?, version: field(g, "version", &what)?, krate });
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
        self.family.iter().any(|prefix| git.to_ascii_lowercase().starts_with(&prefix.to_ascii_lowercase()))
    }
}

/// One resolved copy of a crate.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Copy {
    pub version: String,
    /// Cargo's source without the commit; `None` for a path.
    pub source: Option<String>,
    /// The packages that depend on this copy.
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

fn text<'a>(v: &'a Json, key: &str) -> Option<&'a str> {
    v.get(key).and_then(Json::as_str)
}

fn items(v: Option<&Json>) -> &[Json] {
    if let Some(Json::Arr(a)) = v { a } else { &[] }
}

/// Whether `holder`'s dependency on the package named `dep`, linked as
/// `linked`, is switched on: cargo metadata lists an optional dependency
/// whether or not a feature of the holder enables it.
fn switched_on(node: &Json, holder: &Json, dep: &str, linked: &str) -> bool {
    let key = |d: &'_ Json| text(d, "rename").or_else(|| text(d, "name")).unwrap_or_default().to_string();
    let declared = || items(holder.get("dependencies")).iter().filter(|d| text(d, "name") == Some(dep) && text(d, "kind") != Some("dev"));
    let named: Vec<&Json> = declared().filter(|d| key(d).replace('-', "_") == linked).collect();
    let rows: Vec<&Json> = if named.is_empty() { declared().collect() } else { named };
    if rows.is_empty() || rows.iter().any(|d| d.get("optional") != Some(&Json::Bool(true))) {
        return true;
    }
    let enables = |value: &str| {
        rows.iter().any(|d| {
            let k = key(d);
            value.strip_prefix("dep:") == Some(k.as_str()) || value.strip_prefix(k.as_str()).is_some_and(|rest| rest.starts_with('/'))
        })
    };
    let on: BTreeSet<&str> = items(node.get("features")).iter().filter_map(Json::as_str).collect();
    let features = holder.get("features").and_then(Json::as_obj).unwrap_or_default();
    features.iter().filter(|(f, _)| on.contains(f.as_str())).any(|(_, values)| items(Some(values)).iter().filter_map(Json::as_str).any(enables))
}

/// The package ids `node` builds against: its normal and build
/// dependencies that are switched on. A node without cargo's `deps` detail
/// counts every id under `dependencies`.
fn built_against<'a>(node: &'a Json, holder: &Json, packages: &BTreeMap<&str, &'a Json>) -> Vec<&'a str> {
    let Some(Json::Arr(deps)) = node.get("deps") else {
        return items(node.get("dependencies")).iter().filter_map(Json::as_str).collect();
    };
    let dev_only = |d: &Json| {
        let kinds = items(d.get("dep_kinds"));
        !kinds.is_empty() && kinds.iter().all(|k| text(k, "kind") == Some("dev"))
    };
    let on = |d: &&Json| {
        let name = text(d, "pkg").and_then(|id| packages.get(id)).and_then(|p| text(p, "name"));
        !dev_only(d) && name.is_some_and(|name| switched_on(node, holder, name, text(d, "name").unwrap_or_default()))
    };
    deps.iter().filter(on).filter_map(|d| text(d, "pkg")).collect()
}

/// Every crate a workspace builds, from `cargo metadata` output, with its
/// resolved copies: what its members reach through normal and build
/// dependencies that are switched on, as cargo-deny counts duplicates.
/// Output that names no workspace members counts every resolved package.
///
/// # Errors
/// Output that is not metadata JSON.
pub fn graph(metadata: &str) -> Result<BTreeMap<String, Vec<Copy>>, String> {
    let parsed = json::parse(metadata)?;
    let Some(Json::Arr(packages)) = parsed.get("packages") else {
        return Err("cargo metadata printed no packages".into());
    };
    let by_id: BTreeMap<&str, &Json> = packages.iter().filter_map(|p| Some((text(p, "id")?, p))).collect();
    let nodes = items(parsed.get("resolve").and_then(|r| r.get("nodes")));
    let node_of: BTreeMap<&str, &Json> = nodes.iter().filter_map(|n| Some((text(n, "id")?, n))).collect();
    let mut queue: Vec<&str> = items(parsed.get("workspace_members")).iter().filter_map(Json::as_str).collect();
    if queue.is_empty() {
        queue = if nodes.is_empty() { by_id.keys().copied().collect() } else { node_of.keys().copied().collect() };
    }
    let mut holders: BTreeMap<&str, BTreeSet<String>> = BTreeMap::new();
    let mut resolved: BTreeSet<&str> = BTreeSet::new();
    while let Some(id) = queue.pop() {
        let (true, Some(package)) = (resolved.insert(id), by_id.get(id)) else { continue };
        let Some(node) = node_of.get(id) else { continue };
        for dep in built_against(node, package, &by_id) {
            holders.entry(dep).or_default().insert(text(package, "name").unwrap_or_default().to_string());
            queue.push(dep);
        }
    }
    let mut out: BTreeMap<String, Vec<Copy>> = BTreeMap::new();
    for p in packages {
        let (Some(id), Some(name), Some(version)) = (text(p, "id"), text(p, "name"), text(p, "version")) else { continue };
        if !resolved.contains(id) {
            continue;
        }
        let source = text(p, "source").map(|s| s.split('#').next().unwrap_or(s).to_string());
        let copies = out.entry(name.to_string()).or_default();
        let held = holders.remove(id).unwrap_or_default();
        match copies.iter_mut().find(|c| c.version == version && c.source == source) {
            Some(copy) => copy.holders.extend(held),
            None => copies.push(Copy { version: version.to_string(), source, holders: held }),
        }
    }
    out.values_mut().for_each(|copies| copies.sort());
    Ok(out)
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

/// The crates of `graph` that fail in `repo`, and the indexes of the grants
/// that let a copy through.
pub fn check(list: &List, repo: &str, graph: &BTreeMap<String, Vec<Copy>>) -> (Vec<Finding>, BTreeSet<usize>) {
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
        let grant = |c: &Copy| list.grants.iter().position(|g| g.repo == repo && g.krate == *name && g.version == c.version);
        used.extend(all.iter().filter_map(|c| grant(c)));
        let kept: Vec<&Copy> = all.into_iter().filter(|c| grant(c).is_none()).collect();
        if let Some(kind) = fails(&kept, family) {
            let copies = kept.into_iter().cloned().collect();
            findings.push(Finding { name: name.clone(), group: group.to_string(), kind, copies });
        }
    }
    (findings, used)
}

/// The grants for `repo` that let nothing through, given those `used`
/// across every workspace checked.
pub fn stale<'a>(list: &'a List, repo: &str, used: &BTreeSet<usize>) -> Vec<&'a Grant> {
    list.grants.iter().enumerate().filter(|(i, g)| g.repo == repo && !used.contains(i)).map(|(_, g)| g).collect()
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
fn origin_repo() -> Option<String> {
    let out = Command::new("git").args(["config", "--get", "remote.origin.url"]).output().ok()?;
    let url = String::from_utf8_lossy(&out.stdout).trim().trim_end_matches('/').trim_end_matches(".git").to_string();
    url.rsplit(['/', ':']).next().filter(|n| !n.is_empty()).map(str::to_string)
}

/// The `convergence` command line, without `convergence` itself.
pub fn run(args: &[String]) -> ExitCode {
    let options = match Options::parse(args, &["list", "all"], &["manifest", "repo"]) {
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
    let (mut failed, mut used) = (false, BTreeSet::new());
    for manifest in manifests {
        let resolved = metadata(Path::new(manifest), &[]).and_then(|m| graph(&m));
        let graph = match resolved {
            Ok(g) => g,
            Err(e) => {
                eprintln!("house convergence: {e}");
                return ExitCode::from(2);
            }
        };
        if options.flag("all") {
            for (name, copies) in graph.iter().filter(|(_, c)| c.len() > 1) {
                let each: Vec<String> = copies.iter().map(|c| format!("{} from {}", c.version, c.place())).collect();
                println!("{manifest}: {name}: {}", each.join("; "));
            }
        }
        let (findings, granted) = check(&list, &repo, &graph);
        used.extend(granted);
        for f in &findings {
            eprint!("{}", report(manifest, f));
            failed = true;
        }
        if let Err(e) = other_bans(Path::new(manifest)) {
            eprintln!("house convergence: {e}");
            failed = true;
        }
    }
    for g in stale(&list, &repo, &used) {
        eprintln!("house convergence: the grant for {} {} in {repo} matches nothing; remove it from convergence.toml", g.krate, g.version);
        failed = true;
    }
    if failed { ExitCode::FAILURE } else { ExitCode::SUCCESS }
}

#[cfg(test)]
mod tests;
