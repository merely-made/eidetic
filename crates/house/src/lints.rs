use std::path::Path;
use std::process::ExitCode;

use serde::Deserialize;

use crate::args::Options;
use crate::convergence::rows;
use crate::json::{self, Json};
use crate::text;

const BASELINE: &str = include_str!("lints/baseline.toml");
const USAGE: &str = "usage: house lints | house lints --check [--manifest PATH]...";
pub const FILE: &str = "lints.toml";

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Exception {
    pub lint: Option<String>,
    pub member: Option<String>,
    pub reason: String,
}

impl Exception {
    fn names(&self) -> Result<String, String> {
        match (&self.lint, &self.member) {
            (Some(lint), None) => Ok(lint.clone()),
            (None, Some(member)) => Ok(format!("member {member}")),
            _ => Err("each exception names one `lint` or one `member`".into()),
        }
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Exceptions {
    #[serde(default)]
    exception: Vec<Exception>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Member {
    pub dir: String,
    pub inherits: bool,
}

pub fn exceptions(text: &str) -> Result<Vec<Exception>, String> {
    let list = toml::from_str::<Exceptions>(text).map_err(|e| e.to_string())?.exception;
    for (i, e) in list.iter().enumerate() {
        let name = e.names()?;
        if e.reason.trim().is_empty() {
            return Err(format!("the exception for {name} has no reason"));
        }
        if list[..i].iter().any(|f| (&f.lint, &f.member) == (&e.lint, &e.member)) {
            return Err(format!("the exception for {name} is listed twice"));
        }
    }
    Ok(list)
}

fn baseline() -> Vec<(String, String)> {
    let table: toml::Table = BASELINE.parse().expect("the shipped baseline is TOML");
    let mut out = Vec::new();
    for (tool, lints) in table["workspace"]["lints"].as_table().into_iter().flatten() {
        out.extend(lints.as_table().into_iter().flatten().map(|(name, _)| (tool.clone(), name.clone())));
    }
    out
}

fn is_set(root: &toml::Table, tool: &str, name: &str) -> bool {
    let value = || root.get("workspace")?.get("lints")?.get(tool)?.get(name);
    let level = value().and_then(|v| v.as_str().or_else(|| v.get("level")?.as_str()));
    matches!(level, Some("warn" | "deny" | "forbid"))
}

pub fn findings(root: &toml::Table, members: &[Member], exceptions: &[Exception]) -> Vec<String> {
    let mut out = Vec::new();
    let mut unset = Vec::new();
    let mut known = Vec::new();
    for (tool, name) in baseline() {
        let set = is_set(root, &tool, &name);
        let shown = if tool == "rust" { name } else { format!("{tool}::{name}") };
        let excepted = exceptions.iter().any(|e| e.lint.as_ref() == Some(&shown));
        if set && excepted {
            out.push(format!("{FILE}: stale exception for {shown}: the workspace sets it; remove its entry"));
        } else if !set && !excepted {
            unset.push(shown.clone());
        }
        known.push(shown);
    }
    if !unset.is_empty() {
        out.insert(0, format!("[workspace.lints] leaves out or allows {}", unset.join(", ")));
    }
    for m in members {
        let excepted = exceptions.iter().any(|e| e.member.as_ref() == Some(&m.dir));
        if m.inherits && excepted {
            out.push(format!("{FILE}: stale exception for member {}: it inherits the workspace lints; remove its entry", m.dir));
        } else if !m.inherits && !excepted {
            out.push(format!("member {} does not inherit the workspace lints; give it `[lints]` with `workspace = true`", m.dir));
        }
    }
    for e in exceptions {
        if let Some(lint) = e.lint.as_ref().filter(|l| !known.contains(l)) {
            out.push(format!("{FILE}: exception for {lint}: the baseline has no such lint; remove its entry"));
        }
        if let Some(member) = e.member.as_ref().filter(|m| members.iter().all(|known| known.dir != **m)) {
            out.push(format!("{FILE}: stale exception for member {member}: the workspace has no such member; remove its entry"));
        }
    }
    out
}

fn table(path: &Path) -> Result<toml::Table, String> {
    text::read_utf8(path)?.parse().map_err(|e| format!("{}: {e}", path.display()))
}

fn member(root: &Path, manifest: &Path) -> Result<Member, String> {
    let dir = manifest.parent().unwrap_or(manifest);
    let dir = dir.strip_prefix(root).unwrap_or(dir).display().to_string().replace('\\', "/");
    let inherits = table(manifest)?.get("lints").and_then(|l| l.get("workspace")).and_then(toml::Value::as_bool);
    Ok(Member { dir: if dir.is_empty() { ".".into() } else { dir }, inherits: inherits == Some(true) })
}

pub fn check(manifest: &Path) -> Result<Vec<String>, String> {
    let metadata = json::parse(&rows::metadata(manifest)?)?;
    let root = metadata.get("workspace_root").and_then(Json::as_str).ok_or("cargo metadata named no workspace root")?;
    let root = Path::new(root);
    let own = root.join("Cargo.toml");
    if std::fs::canonicalize(&own).ok() != std::fs::canonicalize(manifest).ok() {
        return Err(format!("{} belongs to the workspace of {}; name that manifest", manifest.display(), own.display()));
    }
    let Some(Json::Arr(packages)) = metadata.get("packages") else { return Err("cargo metadata printed no packages".into()) };
    let paths = packages.iter().filter_map(|p| p.get("manifest_path").and_then(Json::as_str));
    let members = paths.map(|p| member(root, Path::new(p))).collect::<Result<Vec<_>, _>>()?;
    let listed = root.join(FILE);
    let excepted = if listed.is_file() {
        exceptions(&text::read_utf8(&listed)?).map_err(|e| format!("{}: {e}", listed.display()))?
    } else {
        Vec::new()
    };
    Ok(findings(&table(&own)?, &members, &excepted))
}

pub fn run(args: &[String]) -> ExitCode {
    let options = match Options::parse(args, &["check"], &["manifest"]) {
        Ok(o) if o.flag("check") || o.all("manifest").is_empty() => o,
        Ok(_) => return usage("--manifest goes with --check"),
        Err(e) => return usage(&e),
    };
    if !options.flag("check") {
        for line in BASELINE.lines() {
            println!("{line}");
        }
        return ExitCode::SUCCESS;
    }
    let default = ["Cargo.toml".to_string()];
    let manifests = if options.all("manifest").is_empty() { &default[..] } else { options.all("manifest") };
    let mut failed = false;
    for manifest in manifests {
        match check(Path::new(manifest)) {
            Ok(found) => {
                for line in &found {
                    eprintln!("house lints: {manifest}: {line}");
                }
                failed |= !found.is_empty();
            }
            Err(e) => {
                eprintln!("house lints: {e}");
                return ExitCode::from(2);
            }
        }
    }
    if failed { ExitCode::FAILURE } else { ExitCode::SUCCESS }
}

fn usage(e: &str) -> ExitCode {
    eprintln!("house lints: {e}\n{USAGE}");
    ExitCode::from(2)
}
