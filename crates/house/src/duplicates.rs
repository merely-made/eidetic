// Copyright 2026 Mark Alan Boykin
// SPDX-License-Identifier: MPL-2.0

//! `house duplicates [--manifest PATH]... [--repo NAME]`: the watch list.
//! Writes `duplicates.toml` beside each workspace manifest: every duplicated
//! crate the convergence check lets pass, and each holder of an older copy
//! with its class (family, a newer release drops it, a newer release still
//! needs it, at its latest release). Holders' releases come from the
//! crates.io sparse index through `curl`. No hook reads the file; the weekly
//! sweep rewrites it. Prints the actionable holders.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode, Stdio};

use semver::{Version, VersionReq};

use crate::args::Options;
use crate::convergence::{self, Copy, List};
use crate::json::{self, Json};

const USAGE: &str = "usage: house duplicates [--manifest PATH]... [--repo NAME]";
/// The file written beside each workspace manifest.
pub const FILE: &str = "duplicates.toml";
const INDEX: &str = "https://index.crates.io";
const HEADER: &str = "# The watch list: duplicated crates outside the convergence set, and each holder of an
# older copy with its class. Written by `house duplicates` (eidetic, crates/house);
# the weekly sweep rewrites it and no hook reads it. Eidetic's convergence plan D4.
";

/// What keeps an older copy in the graph.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Class {
    /// A family crate: update it in its own repository.
    Family,
    /// Its newest release no longer admits the older version.
    DropsIt(String),
    /// Its newest release still requires the older version.
    StillNeeds(String),
    /// It is at its newest release.
    Latest,
    /// A git source outside the family, such as a fork, with no crates.io
    /// releases to read.
    Git,
    /// It is itself an older copy of a duplicated crate, and goes when that
    /// copy's own holders move.
    Follows,
    /// Its releases could not be read.
    Unknown,
}

impl Class {
    fn words(&self) -> &'static str {
        match self {
            Class::Family => "family",
            Class::DropsIt(_) => "drops it",
            Class::StillNeeds(_) => "still needs it",
            Class::Latest => "latest",
            Class::Git => "git",
            Class::Follows => "goes with it",
            Class::Unknown => "unknown",
        }
    }

    fn newer(&self) -> Option<&str> {
        match self {
            Class::DropsIt(v) | Class::StillNeeds(v) => Some(v),
            _ => None,
        }
    }

    /// Whether the class names work someone can do now.
    pub fn actionable(&self) -> bool {
        matches!(self, Class::Family | Class::DropsIt(_))
    }
}

/// One release of a crate as the sparse index records it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Release {
    pub version: Version,
    pub yanked: bool,
    /// Normal and build requirements: (crate, requirement).
    pub requires: Vec<(String, String)>,
}

/// Reads a sparse-index file: one JSON object per line.
///
/// # Errors
/// A line that is not an index entry.
pub fn releases(text: &str) -> Result<Vec<Release>, String> {
    let mut out = Vec::new();
    for line in text.lines().filter(|l| !l.trim().is_empty()) {
        let entry = json::parse(line)?;
        let vers = entry.get("vers").and_then(Json::as_str).ok_or("index entry without `vers`")?;
        let Ok(version) = Version::parse(vers) else { continue };
        let yanked = entry.get("yanked") == Some(&Json::Bool(true));
        let mut requires = Vec::new();
        if let Some(Json::Arr(deps)) = entry.get("deps") {
            for d in deps {
                if d.get("kind").and_then(Json::as_str) == Some("dev") {
                    continue;
                }
                let name = d.get("package").and_then(Json::as_str).or_else(|| d.get("name").and_then(Json::as_str));
                if let (Some(name), Some(req)) = (name, d.get("req").and_then(Json::as_str)) {
                    requires.push((name.to_string(), req.to_string()));
                }
            }
        }
        out.push(Release { version, yanked, requires });
    }
    Ok(out)
}

/// The class of a registry holder at `held_by` that requires `krate` at
/// `old`, given the holder's releases. A pre-release holder may move to a
/// newer pre-release; a release holder moves only to releases.
pub fn classify(krate: &str, old: &str, held_by: &str, releases: &[Release]) -> Class {
    let (Ok(held_by), Ok(old)) = (Version::parse(held_by), Version::parse(old)) else { return Class::Unknown };
    let newest = releases
        .iter()
        .filter(|r| !r.yanked && r.version > held_by && (r.version.pre.is_empty() || !held_by.pre.is_empty()))
        .max_by(|a, b| a.version.cmp(&b.version));
    let Some(newest) = newest else { return Class::Latest };
    let reqs: Vec<VersionReq> =
        newest.requires.iter().filter(|(name, _)| name == krate).filter_map(|(_, req)| VersionReq::parse(req).ok()).collect();
    if reqs.iter().any(|r| r.matches(&old)) {
        Class::StillNeeds(newest.version.to_string())
    } else {
        Class::DropsIt(newest.version.to_string())
    }
}

/// One holder of an older copy.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Holder {
    pub holds: String,
    /// `name version`.
    pub holder: String,
    pub class: Class,
}

/// One duplicated crate on the watch list.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Duplicate {
    pub name: String,
    pub copies: Vec<Copy>,
    pub holders: Vec<Holder>,
}

fn newest_version(copies: &[Copy]) -> Option<Version> {
    copies.iter().filter_map(|c| Version::parse(&c.version).ok()).max()
}

/// The watch list for one workspace: every duplicated crate the check lets
/// pass, and each holder of a copy older than the newest, classed with
/// `index` (crate name to its releases; a name missing reads as unknown).
pub fn watch_list(
    list: &List,
    repo: &str,
    workspace: &str,
    graph: &BTreeMap<String, Vec<Copy>>,
    index: &BTreeMap<String, Vec<Release>>,
) -> Vec<Duplicate> {
    let failing: BTreeSet<String> = convergence::check(list, repo, workspace, graph).0.into_iter().map(|f| f.name).collect();
    let mut out = Vec::new();
    for (name, copies) in graph.iter().filter(|(n, c)| c.len() > 1 && !failing.contains(*n)) {
        let newest = newest_version(copies);
        let mut holders = Vec::new();
        for copy in copies.iter().filter(|c| Version::parse(&c.version).ok() != newest) {
            for holder in &copy.holders {
                let class = holder_class(list, graph, index, name, &copy.version, holder);
                holders.push(Holder { holds: copy.version.clone(), holder: holder.clone(), class });
            }
        }
        holders.sort();
        out.push(Duplicate { name: name.clone(), copies: copies.clone(), holders });
    }
    out
}

fn holder_class(
    list: &List,
    graph: &BTreeMap<String, Vec<Copy>>,
    index: &BTreeMap<String, Vec<Release>>,
    krate: &str,
    old: &str,
    holder: &str,
) -> Class {
    let (name, version) = holder.split_once(' ').unwrap_or((holder, ""));
    let copies = graph.get(name).map_or(&[][..], Vec::as_slice);
    let older = copies.len() > 1 && Version::parse(version).ok() != newest_version(copies);
    let source = copies.iter().find(|c| c.version == version).map(|c| c.source.clone());
    match source {
        _ if older => Class::Follows,
        Some(s) if list.family_source(s.as_deref()) => Class::Family,
        Some(Some(s)) if s.starts_with("git+") => index.get(name).map_or(Class::Git, |r| classify(krate, old, version, r)),
        _ => index.get(name).map_or(Class::Unknown, |r| classify(krate, old, version, r)),
    }
}

/// The holders `classify` reads crates.io for: registry holders, and git
/// holders, whose crate may also be released there. The family filter is
/// the caller's: a family holder is never classed from the index.
pub fn registry_holders(graph: &BTreeMap<String, Vec<Copy>>) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    for copies in graph.values().filter(|c| c.len() > 1) {
        for holder in copies.iter().flat_map(|c| &c.holders) {
            let (name, version) = holder.split_once(' ').unwrap_or((holder, ""));
            let copy = graph.get(name).and_then(|cs| cs.iter().find(|c| c.version == version));
            let registry_or_git = |s: &str| s.starts_with("registry+https://github.com/rust-lang/crates.io-index") || s.starts_with("git+");
            if copy.is_some_and(|c| c.source.as_deref().is_some_and(registry_or_git)) {
                out.insert(name.to_string());
            }
        }
    }
    out
}

fn quoted(s: &str) -> String {
    toml::Value::String(s.to_string()).to_string()
}

/// The file's text for one workspace.
pub fn render(duplicates: &[Duplicate]) -> String {
    let mut out = HEADER.to_string();
    for d in duplicates {
        out.push_str(&format!("\n[[duplicate]]\ncrate = {}\n", quoted(&d.name)));
        let copies: Vec<String> = d.copies.iter().map(|c| quoted(&format!("{} from {}", c.version, c.place()))).collect();
        out.push_str(&format!("copies = [{}]\n", copies.join(", ")));
        if d.holders.is_empty() {
            continue;
        }
        out.push_str("holders = [\n");
        for h in &d.holders {
            let newer = h.class.newer().map_or(String::new(), |v| format!(", newer = {}", quoted(v)));
            out.push_str(&format!(
                "  {{ holds = {}, holder = {}, class = {}{newer} }},\n",
                quoted(&h.holds),
                quoted(&h.holder),
                quoted(h.class.words())
            ));
        }
        out.push_str("]\n");
    }
    out
}

/// A double-quoted curl config value: curl reads backslash escapes there,
/// and TOML's quoting may pick a single-quoted literal curl does not read.
fn curl_quoted(s: &str) -> String {
    let mut out = String::from('"');
    for c in s.chars() {
        if c == '"' || c == '\\' {
            out.push('\\');
        }
        out.push(c);
    }
    out.push('"');
    out
}

/// The sparse-index path of a crate.
pub fn index_path(name: &str) -> String {
    let n = name.to_ascii_lowercase();
    match n.len() {
        1 => format!("1/{n}"),
        2 => format!("2/{n}"),
        3 => format!("3/{}/{n}", &n[..1]),
        _ => format!("{}/{}/{n}", &n[..2], &n[2..4]),
    }
}

/// Fetches the index files of `names` with one `curl` run; a crate whose
/// file did not arrive is left out.
///
/// # Errors
/// `curl` failing to start, or the scratch directory failing.
pub fn fetch(names: &BTreeSet<String>) -> Result<BTreeMap<String, Vec<Release>>, String> {
    if names.is_empty() {
        return Ok(BTreeMap::new());
    }
    let nanos = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_nanos());
    let dir = std::env::temp_dir().join(format!("house-duplicates-{}-{nanos}", std::process::id()));
    std::fs::create_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    let file_of = |name: &str| dir.join(format!("{name}.index"));
    let mut config = String::new();
    for name in names {
        let url = format!("{INDEX}/{}", index_path(name));
        config.push_str(&format!("url = {}\noutput = {}\n", curl_quoted(&url), curl_quoted(&file_of(name).to_string_lossy())));
    }
    let config_path = dir.join("curl.config");
    let result = std::fs::write(&config_path, config).map_err(|e| format!("{}: {e}", config_path.display())).and_then(|()| {
        Command::new("curl")
            .args(["-sS", "--fail", "--parallel", "--parallel-max", "16", "-K"])
            .arg(&config_path)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .map_err(|e| format!("curl: {e}"))
    });
    let mut out = BTreeMap::new();
    if result.is_ok() {
        for name in names {
            if let Some(r) = std::fs::read_to_string(file_of(name)).ok().and_then(|t| releases(&t).ok()) {
                out.insert(name.clone(), r);
            }
        }
    }
    let _ = std::fs::remove_dir_all(&dir);
    result.map(|_| out)
}

fn target(manifest: &str) -> PathBuf {
    Path::new(manifest).parent().filter(|d| !d.as_os_str().is_empty()).unwrap_or(Path::new(".")).join(FILE)
}

/// The `duplicates` command line, without `duplicates` itself.
pub fn run(args: &[String]) -> ExitCode {
    let options = match Options::parse(args, &[], &["manifest", "repo"]) {
        Ok(o) => o,
        Err(e) => {
            eprintln!("house duplicates: {e}\n{USAGE}");
            return ExitCode::from(2);
        }
    };
    let Some(repo) = options.value("repo").map(str::to_string).or_else(convergence::origin_repo) else {
        eprintln!("house duplicates: no origin to name the repository; pass --repo NAME");
        return ExitCode::from(2);
    };
    let list = List::shipped();
    let default = ["Cargo.toml".to_string()];
    let manifests = if options.all("manifest").is_empty() { &default[..] } else { options.all("manifest") };
    for manifest in manifests {
        let written = convergence::tree(Path::new(manifest), &convergence::rows::all_features()[0].args, "all").and_then(|t| convergence::graph(&t)).and_then(|graph| {
            let index = fetch(&registry_holders(&graph))?;
            let duplicates = watch_list(&list, &repo, &convergence::workspace_of(manifest), &graph, &index);
            let path = target(manifest);
            let text = render(&duplicates);
            if std::fs::read_to_string(&path).ok().as_deref() != Some(text.as_str()) {
                std::fs::write(&path, &text).map_err(|e| format!("{}: {e}", path.display()))?;
            }
            Ok((path, duplicates))
        });
        match written {
            Ok((path, duplicates)) => {
                let queue: Vec<(&Duplicate, &Holder)> =
                    duplicates.iter().flat_map(|d| d.holders.iter().map(move |h| (d, h))).filter(|(_, h)| h.class.actionable()).collect();
                println!("{}: {} duplicated crates, {} actionable holders", path.display(), duplicates.len(), queue.len());
                for (d, h) in queue {
                    let newer = h.class.newer().map_or(String::new(), |v| format!(" ({v})"));
                    println!("  {} {}: {} {}{newer}", d.name, h.holds, h.holder, h.class.words());
                }
            }
            Err(e) => {
                eprintln!("house duplicates: {e}");
                return ExitCode::from(2);
            }
        }
    }
    ExitCode::SUCCESS
}

#[cfg(test)]
mod tests;
