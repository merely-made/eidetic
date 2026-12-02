// Copyright 2026 Mark Alan Boykin
// SPDX-License-Identifier: MPL-2.0

//! Embeds the short git commit hash (`HOUSE_GIT_SHA`) for `house --version`.

use std::path::Path;
use std::process::{Command, Stdio};

fn main() {
    for rel in ["../../.git/HEAD", "../../.git/refs/heads/main", "../../.git/packed-refs"] {
        if Path::new(rel).exists() {
            println!("cargo:rerun-if-changed={rel}");
        }
    }
    let sha = Command::new("git")
        .args(["rev-parse", "--short=7", "HEAD"])
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .ok()
        .filter(|o| o.status.success())
        .and_then(|o| String::from_utf8(o.stdout).ok())
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "unknown".to_string());
    println!("cargo:rustc-env=HOUSE_GIT_SHA={sha}");
}
