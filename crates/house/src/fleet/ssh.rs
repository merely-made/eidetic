// Copyright 2026 Mark Alan Boykin
// SPDX-License-Identifier: MPL-2.0

//! OpenSSH config discovery (`Host` stanzas and `HostKeyAlias` fallback routes)
//! and non-interactive host probing for `house fleet`.

use std::path::Path;
use std::process::{Command, Stdio};

/// One fleet machine discovered from an SSH config or `--host` argument.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Target {
    /// Display name (the primary SSH alias).
    pub name: String,
    /// Ordered SSH host aliases to try; primary first, then `HostKeyAlias` fallbacks.
    pub routes: Vec<String>,
    /// Shared `HostKeyAlias`, if declared in `~/.ssh/config`.
    pub key_alias: Option<String>,
}

/// Capabilities reported by a reachable SSH host during probing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HostProbe {
    /// Which route from `Target::routes` answered.
    pub route: String,
    /// `<uname -s> <uname -m>`, e.g. `Linux x86_64` or `Darwin arm64`.
    pub platform: String,
    /// Whether `cargo` was found on the standard tool `PATH`.
    pub has_cargo: bool,
    /// Whether a C compiler (`cc`, `gcc`, or `clang`) was found.
    pub has_cc: bool,
    /// Output of `house --version` if `house` is already installed.
    pub installed_version: Option<String>,
    /// `HEAD` SHA of `~/.cache/house-fleet/eidetic` if previously cached.
    pub cached_head: Option<String>,
}

/// Outcome of probing every route of a `Target`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ProbeOutcome {
    Online(HostProbe),
    Unreachable(String),
}

/// Standard POSIX `PATH` preamble covering Linux and Intel/ARM macOS installs.
pub const REMOTE_PATH: &str = "export PATH=\"$HOME/.cargo/bin:/opt/homebrew/bin:/usr/local/bin:$PATH\"";

fn is_concrete_alias(pattern: &str) -> bool {
    !pattern.is_empty() && !pattern.contains(['*', '?', '!'])
}

fn split_directive(line: &str) -> Option<(&str, &str)> {
    let trimmed = line.split('#').next().unwrap_or("").trim();
    if trimmed.is_empty() {
        return None;
    }
    if let Some((k, v)) = trimmed.split_once('=') {
        return Some((k.trim(), v.trim()));
    }
    let idx = trimmed.find(char::is_whitespace)?;
    Some((&trimmed[..idx], trimmed[idx..].trim()))
}

fn flush_stanza(targets: &mut Vec<Target>, alias: Option<String>, key_alias: Option<String>) {
    let Some(primary) = alias else { return };
    if let Some(ref key) = key_alias
        && let Some(existing) = targets.iter_mut().find(|t| t.key_alias.as_deref() == Some(key.as_str()))
    {
        if !existing.routes.contains(&primary) {
            existing.routes.push(primary);
        }
        return;
    }
    if targets.iter().any(|t| t.name.eq_ignore_ascii_case(&primary)) {
        return;
    }
    targets.push(Target { name: primary.clone(), routes: vec![primary], key_alias });
}

/// Parses concrete `Host` stanzas from an OpenSSH config file, grouping stanzas
/// that declare the same `HostKeyAlias` as fallback routes on one `Target`.
pub fn parse_ssh_config(text: &str) -> Vec<Target> {
    let mut targets: Vec<Target> = Vec::new();
    let mut cur_alias: Option<String> = None;
    let mut cur_key: Option<String> = None;
    for raw in text.lines() {
        let Some((key, val)) = split_directive(raw) else { continue };
        if key.eq_ignore_ascii_case("Host") {
            flush_stanza(&mut targets, cur_alias.take(), cur_key.take());
            cur_alias = val.split_whitespace().find(|p| is_concrete_alias(p)).map(str::to_string);
        } else if key.eq_ignore_ascii_case("Match") {
            flush_stanza(&mut targets, cur_alias.take(), cur_key.take());
        } else if cur_alias.is_some() && key.eq_ignore_ascii_case("HostKeyAlias") {
            let token = val.split_whitespace().next().unwrap_or("").trim_matches('"');
            if !token.is_empty() {
                cur_key = Some(token.to_string());
            }
        }
    }
    flush_stanza(&mut targets, cur_alias, cur_key);
    targets
}

/// Reads targets from `config_path` and filters/creates entries when `requested` is non-empty.
///
/// # Errors
/// Missing or unreadable `config_path` when `requested` is empty.
pub fn resolve_targets(config_path: &Path, requested: &[String]) -> Result<Vec<Target>, String> {
    let parsed = match std::fs::read_to_string(config_path) {
        Ok(text) => parse_ssh_config(&text),
        Err(_) if !requested.is_empty() => Vec::new(),
        Err(e) => return Err(format!("{}: {e}", config_path.display())),
    };
    if requested.is_empty() {
        return Ok(parsed);
    }
    let mut out = Vec::new();
    for want in requested {
        if let Some(found) = parsed.iter().find(|t| {
            t.name.eq_ignore_ascii_case(want) || t.routes.iter().any(|r| r.eq_ignore_ascii_case(want))
        }) {
            if !out.iter().any(|t: &Target| t.name == found.name) {
                out.push(found.clone());
            }
        } else {
            out.push(Target { name: want.clone(), routes: vec![want.clone()], key_alias: None });
        }
    }
    Ok(out)
}

fn parse_probe_stdout(route: &str, text: &str) -> HostProbe {
    let mut platform = String::new();
    let mut has_cargo = false;
    let mut has_cc = false;
    let mut installed_version = None;
    let mut cached_head = None;
    for line in text.lines() {
        let line = line.trim();
        if let Some(v) = line.strip_prefix("OS=") {
            platform = v.trim().to_string();
        } else if let Some(v) = line.strip_prefix("CARGO=") {
            has_cargo = !v.trim().is_empty();
        } else if let Some(v) = line.strip_prefix("CC=") {
            has_cc = !v.trim().is_empty();
        } else if let Some(v) = line.strip_prefix("VER=") {
            let v = v.trim();
            if !v.is_empty() {
                installed_version = Some(v.to_string());
            }
        } else if let Some(v) = line.strip_prefix("HEAD=") {
            let v = v.trim();
            if v.len() >= 7 && v.bytes().all(|b| b.is_ascii_hexdigit()) {
                cached_head = Some(v.to_string());
            }
        }
    }
    HostProbe { route: route.to_string(), platform, has_cargo, has_cc, installed_version, cached_head }
}

/// Probes each route in `target.routes` until one answers over SSH.
pub fn probe_target(ssh_prog: &str, target: &Target, timeout_secs: u64) -> ProbeOutcome {
    let script = format!(
        "{REMOTE_PATH}; \
         printf 'OS=%s\\n' \"$(uname -sm 2>/dev/null)\"; \
         printf 'CARGO=%s\\n' \"$(command -v cargo 2>/dev/null)\"; \
         printf 'CC=%s\\n' \"$(command -v cc 2>/dev/null || command -v gcc 2>/dev/null || command -v clang 2>/dev/null)\"; \
         printf 'VER=%s\\n' \"$(house --version 2>/dev/null | head -n 1)\"; \
         printf 'HEAD=%s\\n' \"$(git -C \"$HOME/.cache/house-fleet/eidetic\" rev-parse HEAD 2>/dev/null)\""
    );
    let mut last_err = String::from("unreachable");
    for route in &target.routes {
        let out = Command::new(ssh_prog)
            .args([
                "-o",
                "BatchMode=yes",
                "-o",
                &format!("ConnectTimeout={timeout_secs}"),
                route.as_str(),
                &script,
            ])
            .stdin(Stdio::null())
            .output();
        match out {
            Ok(o) if o.status.success() => {
                let text = String::from_utf8_lossy(&o.stdout);
                return ProbeOutcome::Online(parse_probe_stdout(route, &text));
            }
            Ok(o) => {
                let err = String::from_utf8_lossy(&o.stderr);
                last_err = err.lines().map(str::trim).find(|l| !l.is_empty()).unwrap_or("ssh failed").to_string();
            }
            Err(e) => {
                last_err = format!("{ssh_prog}: {e}");
            }
        }
    }
    ProbeOutcome::Unreachable(last_err)
}
