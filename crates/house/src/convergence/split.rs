// Copyright 2026 Mark Alan Boykin
// SPDX-License-Identifier: MPL-2.0

//! A lock that holds one git source at two revisions. A fresh resolve never
//! writes one; a scoped `cargo update -p` or a hand-moved line does. Cargo
//! still builds from it, so packages of one repository compile against each
//! other at commits that never met upstream, and cargo-deny panics reading it.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

/// One git source and the packages a lock holds at each of its revisions.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Split {
    /// Cargo's source without `git+` or the commit.
    pub source: String,
    /// Full revision to the names of the packages held there.
    pub revisions: BTreeMap<String, BTreeSet<String>>,
}

/// The git sources `lock` (a `Cargo.lock`'s text) holds at more than one
/// revision, by source. A `branch` and a `rev` of one repository are two
/// sources to cargo and are not compared.
///
/// # Errors
/// Text that is not TOML.
pub fn splits(lock: &str) -> Result<Vec<Split>, String> {
    let table: toml::Table = lock.parse().map_err(|e| format!("Cargo.lock: {e}"))?;
    let mut held: BTreeMap<String, BTreeMap<String, BTreeSet<String>>> = BTreeMap::new();
    let packages = table.get("package").and_then(toml::Value::as_array).map(Vec::as_slice).unwrap_or_default();
    for package in packages {
        let text = |key: &str| package.get(key).and_then(toml::Value::as_str);
        let (Some(name), Some(source)) = (text("name"), text("source")) else { continue };
        let Some((source, revision)) = source.strip_prefix("git+").and_then(|s| s.rsplit_once('#')) else { continue };
        held.entry(source.to_string()).or_default().entry(revision.to_string()).or_default().insert(name.to_string());
    }
    Ok(held.into_iter().filter(|(_, r)| r.len() > 1).map(|(source, revisions)| Split { source, revisions }).collect())
}

/// How many package names a line lists per revision before counting.
const NAMED: usize = 3;

impl Split {
    /// One line: the source, then each revision with the packages held there.
    pub fn line(&self, lock: &Path) -> String {
        let each: Vec<String> = self
            .revisions
            .iter()
            .map(|(revision, names)| {
                let shown: Vec<&str> = names.iter().take(NAMED).map(String::as_str).collect();
                let more = names.len().saturating_sub(NAMED);
                let more = if more > 0 { format!(" and {more} more") } else { String::new() };
                format!("{} holds {}{more}", revision.get(..8).unwrap_or(revision), shown.join(", "))
            })
            .collect();
        format!(
            "{} holds {} at {} revisions ({}); `cargo update -p` on the packages left behind puts the source at one",
            lock.display(),
            self.source,
            self.revisions.len(),
            each.join("; ")
        )
    }
}

/// The splits in the lock beside `manifest`, one line each. A missing or
/// unreadable lock gives none: cargo writes one before any check reads it.
pub fn lines(manifest: &Path) -> Vec<String> {
    let dir = manifest.parent().filter(|d| !d.as_os_str().is_empty()).unwrap_or(Path::new("."));
    let lock = dir.join("Cargo.lock");
    let Ok(text) = std::fs::read_to_string(&lock) else { return Vec::new() };
    splits(&text).unwrap_or_default().iter().map(|s| s.line(&lock)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn package(name: &str, source: &str) -> String {
        format!("[[package]]\nname = \"{name}\"\nversion = \"0.1.0\"\nsource = \"{source}\"\n\n")
    }

    const GRAFT: &str = "git+https://github.com/merely-made/wgpu-graft.git?branch=main";

    #[test]
    fn one_source_at_two_revisions_is_a_split() {
        let lock = [
            "version = 4\n\n".to_string(),
            package("grafting", &format!("{GRAFT}#0937f16c00000000")),
            package("grafting-servo", &format!("{GRAFT}#9863cace00000000")),
            package("serde", "registry+https://github.com/rust-lang/crates.io-index"),
            "[[package]]\nname = \"local\"\nversion = \"0.1.0\"\n".to_string(),
        ]
        .concat();
        let found = splits(&lock).unwrap();
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].source, "https://github.com/merely-made/wgpu-graft.git?branch=main");
        let line = found[0].line(Path::new("Cargo.lock"));
        assert!(line.contains("at 2 revisions"), "{line}");
        assert!(line.contains("0937f16c holds grafting;"), "{line}");
        assert!(line.contains("9863cace holds grafting-servo)"), "{line}");
    }

    #[test]
    fn one_revision_and_a_branch_beside_a_rev_are_not_splits() {
        let lock = [
            package("grafting", &format!("{GRAFT}#0937f16c00000000")),
            package("grafting-servo", &format!("{GRAFT}#0937f16c00000000")),
            package("scrying", "git+https://github.com/merely-made/wgpu-scry.git?branch=main#aaaaaaaa"),
            package("scrying-old", "git+https://github.com/merely-made/wgpu-scry.git?rev=bbbbbbbb#bbbbbbbb"),
        ]
        .concat();
        assert_eq!(splits(&lock).unwrap(), Vec::new());
    }

    #[test]
    fn a_line_counts_the_packages_it_does_not_name() {
        let names = ["a", "b", "c", "d", "e"];
        let mut lock: String = names.iter().map(|n| package(n, &format!("{GRAFT}#1111111100000000"))).collect();
        lock.push_str(&package("z", &format!("{GRAFT}#2222222200000000")));
        let line = splits(&lock).unwrap()[0].line(Path::new("ws/Cargo.lock"));
        assert!(line.contains("11111111 holds a, b, c and 2 more"), "{line}");
    }

    #[test]
    fn text_that_is_not_a_lock_is_an_error_and_a_missing_lock_is_quiet() {
        assert!(splits("[[package").is_err());
        assert!(lines(Path::new("no-such-dir-for-house/Cargo.toml")).is_empty());
    }
}
