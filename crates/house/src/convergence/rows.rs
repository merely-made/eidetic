// Copyright 2026 Mark Alan Boykin
// SPDX-License-Identifier: MPL-2.0

//! Row passes (Eidetic's convergence plan D19). A workspace whose crates pick
//! a dependency line through mutually exclusive features (`wgpu-28`,
//! `wgpu-29`, `wgpu-30`) is checked member by member as each builds by
//! default (its demos are separate hosts, each on its own wgpu), and once per
//! row: only the members that offer the row, with every feature that does
//! not turn on another row.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::process::{Command, Stdio};

use crate::json::{self, Json};

/// One `cargo tree` selection and the label findings carry.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Pass {
    pub label: String,
    /// Arguments in place of `--workspace --all-features`.
    pub args: Vec<String>,
}

/// The desktop targets every workspace is checked on (D23).
pub const DESKTOP: [&str; 4] = ["x86_64-pc-windows-msvc", "aarch64-apple-darwin", "x86_64-apple-darwin", "x86_64-unknown-linux-gnu"];
/// Added for a workspace that builds for the web.
pub const WASM: &str = "wasm32-unknown-unknown";
/// Crates a member names directly when the workspace builds for the web.
const WEB_CRATES: [&str; 3] = ["wasm-bindgen", "js-sys", "web-sys"];

/// A target's name in a report.
pub fn short(target: &str) -> &str {
    match target {
        "x86_64-pc-windows-msvc" => "windows",
        "aarch64-apple-darwin" => "macos-arm64",
        "x86_64-apple-darwin" => "macos-x86_64",
        "x86_64-unknown-linux-gnu" => "linux",
        "wasm32-unknown-unknown" => "wasm32",
        other => other,
    }
}

/// The targets for a workspace, from `cargo metadata --no-deps` output: the
/// desktop triples, and wasm32 when a member names a web crate directly.
///
/// # Errors
/// Output that is not metadata JSON.
pub fn targets(metadata: &str) -> Result<Vec<String>, String> {
    let parsed = json::parse(metadata)?;
    let ids: BTreeSet<&str> = match parsed.get("workspace_members") {
        Some(Json::Arr(a)) => a.iter().filter_map(Json::as_str).collect(),
        _ => BTreeSet::new(),
    };
    let Some(Json::Arr(packages)) = parsed.get("packages") else {
        return Err("cargo metadata printed no packages".into());
    };
    let web = packages.iter().filter(|p| p.get("id").and_then(Json::as_str).is_some_and(|id| ids.contains(id))).any(|p| {
        let deps = match p.get("dependencies") {
            Some(Json::Arr(d)) => d.as_slice(),
            _ => &[],
        };
        deps.iter().any(|d| d.get("name").and_then(Json::as_str).is_some_and(|n| WEB_CRATES.contains(&n)))
    });
    let mut out: Vec<String> = DESKTOP.iter().map(|t| (*t).to_string()).collect();
    if web {
        out.push(WASM.to_string());
    }
    Ok(out)
}

/// The single pass when no rows are named.
pub fn all_features() -> Vec<Pass> {
    vec![Pass { label: String::new(), args: vec!["--workspace".into(), "--all-features".into()] }]
}

/// A workspace member's features: name to the values it turns on.
pub type Features = BTreeMap<String, Vec<String>>;

/// Whether `feature` of a package with `features` turns on a row in `others`,
/// directly or through its own features, here or in a dependency
/// (`dep/row`, `dep?/row`).
fn reaches(features: &Features, feature: &str, others: &BTreeSet<&str>) -> bool {
    let mut seen = BTreeSet::new();
    let mut stack = vec![feature.to_string()];
    while let Some(f) = stack.pop() {
        if others.contains(f.as_str()) {
            return true;
        }
        if !seen.insert(f.clone()) {
            continue;
        }
        for value in features.get(&f).into_iter().flatten() {
            if let Some((_, sub)) = value.split_once('/') {
                if others.contains(sub) {
                    return true;
                }
            } else if !value.starts_with("dep:") {
                stack.push(value.clone());
            }
        }
    }
    false
}

/// The passes for `members` (name to features) and `rows`: each member's
/// default build, then one per row.
pub fn passes(members: &BTreeMap<String, Features>, rows: &[String]) -> Vec<Pass> {
    let mut out: Vec<Pass> =
        members.keys().map(|m| Pass { label: format!("{m}, default features"), args: vec!["-p".into(), m.clone()] }).collect();
    for row in rows {
        let others: BTreeSet<&str> = rows.iter().filter(|r| *r != row).map(String::as_str).collect();
        let mut args = Vec::new();
        let mut features = Vec::new();
        for (name, feats) in members.iter().filter(|(_, f)| f.contains_key(row)) {
            args.extend(["-p".to_string(), name.clone()]);
            for f in feats.keys().filter(|f| *f != "default" && !reaches(feats, f, &others)) {
                features.push(format!("{name}/{f}"));
            }
        }
        if args.is_empty() {
            continue;
        }
        args.extend(["--no-default-features".to_string(), "--features".to_string(), features.join(",")]);
        out.push(Pass { label: row.clone(), args });
    }
    out
}

/// The workspace members and their features, from `cargo metadata
/// --no-deps` output.
///
/// # Errors
/// Output that is not metadata JSON.
pub fn members(metadata: &str) -> Result<BTreeMap<String, Features>, String> {
    let parsed = json::parse(metadata)?;
    let ids: BTreeSet<&str> = match parsed.get("workspace_members") {
        Some(Json::Arr(a)) => a.iter().filter_map(Json::as_str).collect(),
        _ => BTreeSet::new(),
    };
    let Some(Json::Arr(packages)) = parsed.get("packages") else {
        return Err("cargo metadata printed no packages".into());
    };
    let mut out = BTreeMap::new();
    for p in packages {
        let (Some(id), Some(name)) = (p.get("id").and_then(Json::as_str), p.get("name").and_then(Json::as_str)) else { continue };
        if !ids.contains(id) {
            continue;
        }
        let mut features = Features::new();
        for (f, values) in p.get("features").and_then(Json::as_obj).unwrap_or_default() {
            let values = match values {
                Json::Arr(a) => a.iter().filter_map(Json::as_str).map(str::to_string).collect(),
                _ => Vec::new(),
            };
            features.insert(f.clone(), values);
        }
        out.insert(name.to_string(), features);
    }
    Ok(out)
}

/// `cargo metadata --no-deps` for the workspace at `manifest`.
///
/// # Errors
/// Cargo failing, with its first error line.
pub fn metadata(manifest: &Path) -> Result<String, String> {
    let manifest = std::path::absolute(manifest).map_err(|e| format!("{}: {e}", manifest.display()))?;
    let dir = manifest.parent().unwrap_or(Path::new("."));
    let out = Command::new("cargo")
        .args(["metadata", "--no-deps", "--format-version", "1", "--manifest-path"])
        .arg(&manifest)
        .current_dir(dir)
        .stdin(Stdio::null())
        .output()
        .map_err(|e| format!("cargo metadata: {e}"))?;
    if !out.status.success() {
        let err = String::from_utf8_lossy(&out.stderr);
        let first = err.lines().find(|l| l.starts_with("error")).unwrap_or("failed").trim().to_string();
        return Err(format!("cargo metadata for {}: {first}", manifest.display()));
    }
    Ok(String::from_utf8_lossy(&out.stdout).into_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn feats(pairs: &[(&str, &[&str])]) -> Features {
        pairs.iter().map(|(f, v)| ((*f).to_string(), v.iter().map(|s| (*s).to_string()).collect())).collect()
    }

    #[test]
    fn each_row_takes_the_members_that_offer_it_and_the_features_that_do_not_reach_another_row() {
        let members: BTreeMap<String, Features> = [
            (
                "welding".to_string(),
                feats(&[
                    ("default", &["wgpu-30"]),
                    ("wgpu-30", &["dep:wgpu_30", "grafting/wgpu-30"]),
                    ("wgpu-29", &["dep:wgpu_29", "grafting/wgpu-29"]),
                    ("cef-runtime", &["dep:cef"]),
                    ("modern", &["wgpu-30"]),
                    ("cpu", &["grafting?/wgpu-29"]),
                ]),
            ),
            ("demo".to_string(), feats(&[])),
        ]
        .into_iter()
        .collect();
        let rows = ["wgpu-30".to_string(), "wgpu-29".to_string()];
        let p = passes(&members, &rows);
        assert_eq!(p[0], Pass { label: "demo, default features".into(), args: vec!["-p".into(), "demo".into()] });
        assert_eq!(p[1], Pass { label: "welding, default features".into(), args: vec!["-p".into(), "welding".into()] });
        assert_eq!(p[2].label, "wgpu-30");
        assert_eq!(p[2].args[..2], ["-p".to_string(), "welding".to_string()]);
        assert_eq!(p[2].args.last().unwrap(), "welding/cef-runtime,welding/modern,welding/wgpu-30", "cpu reaches wgpu-29; default is left out");
        assert_eq!(p[3].args.last().unwrap(), "welding/cef-runtime,welding/cpu,welding/wgpu-29", "modern reaches wgpu-30");
        assert!(p[3].args.contains(&"--no-default-features".to_string()));
        assert_eq!(passes(&members, &["wgpu-31".to_string()]).len(), 2, "a row no member offers adds no pass");
    }

    #[test]
    fn web_workspaces_add_wasm32() {
        let plain = r#"{"packages":[{"id":"a","name":"a","dependencies":[{"name":"serde"}]}],"workspace_members":["a"]}"#;
        assert_eq!(targets(plain).unwrap(), DESKTOP);
        let web = r#"{"packages":[{"id":"a","name":"a","dependencies":[{"name":"web-sys"}]},{"id":"z","name":"z","dependencies":[{"name":"js-sys"}]}],"workspace_members":["a"]}"#;
        assert_eq!(targets(web).unwrap().last().unwrap(), WASM);
        let not_member = r#"{"packages":[{"id":"a","name":"a","dependencies":[]},{"id":"z","name":"z","dependencies":[{"name":"js-sys"}]}],"workspace_members":["a"]}"#;
        assert_eq!(targets(not_member).unwrap().len(), 4, "only members count");
        assert_eq!(short("x86_64-unknown-linux-gnu"), "linux");
    }

    #[test]
    fn members_come_from_metadata() {
        let text = r#"{"packages":[{"id":"w","name":"welding","features":{"wgpu-30":["dep:wgpu_30"]}},{"id":"x","name":"other","features":{}}],"workspace_members":["w"]}"#;
        let m = members(text).unwrap();
        assert_eq!(m.keys().collect::<Vec<_>>(), ["welding"]);
        assert_eq!(m["welding"]["wgpu-30"], ["dep:wgpu_30"]);
    }
}
