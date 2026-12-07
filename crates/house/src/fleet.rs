// Copyright 2026 Mark Alan Boykin
// SPDX-License-Identifier: MPL-2.0

//! `house fleet`: installs `house` locally (handling Windows self-rename) and
//! updates every reachable SSH host in `~/.ssh/config` from a git bundle of
//! `eidetic`'s committed `HEAD`.

pub mod ssh;

#[cfg(test)]
mod tests;

use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};

use crate::args::Options;
use crate::checkouts::cargo_home;
use ssh::{HostProbe, ProbeOutcome, REMOTE_PATH, Target};

const USAGE: &str = "usage: house fleet [--ssh-config PATH] [--eidetic DIR] [--host HOST]... [--local-only] [--force] [--dry-run] [--timeout SECS] [--ssh PROG]";
const MAX_WORKERS: usize = 3;

#[derive(Debug)]
struct Config {
    ssh_config: PathBuf,
    ssh_config_given: bool,
    eidetic: Option<PathBuf>,
    hosts: Vec<String>,
    local_only: bool,
    force: bool,
    dry_run: bool,
    timeout_secs: u64,
    ssh_prog: String,
}

#[derive(Debug, Clone)]
struct Row {
    host: String,
    status: &'static str,
    detail: String,
    failed: bool,
}

/// The `fleet` command line, without `fleet` itself.
pub fn run(args: &[String]) -> ExitCode {
    let cfg = match parse_config(args) {
        Ok(c) => c,
        Err(e) => {
            eprintln!("house fleet: {e}\n{USAGE}");
            return ExitCode::from(2);
        }
    };
    match execute(&cfg) {
        Ok(rows) => {
            print_table(&rows);
            if rows.iter().any(|r| r.failed) { ExitCode::FAILURE } else { ExitCode::SUCCESS }
        }
        Err(e) => {
            eprintln!("house fleet: {e}");
            ExitCode::FAILURE
        }
    }
}

fn default_ssh_config() -> Result<PathBuf, String> {
    let var = if cfg!(windows) { "USERPROFILE" } else { "HOME" };
    let home = std::env::var_os(var).filter(|v| !v.is_empty()).ok_or("cannot locate home directory for ~/.ssh/config")?;
    Ok(PathBuf::from(home).join(".ssh").join("config"))
}

fn parse_config(args: &[String]) -> Result<Config, String> {
    let o = Options::parse(
        args,
        &["local-only", "force", "dry-run"],
        &["ssh-config", "eidetic", "host", "timeout", "ssh"],
    )?;
    let ssh_config = match o.value("ssh-config") {
        Some(p) => PathBuf::from(p),
        None => default_ssh_config()?,
    };
    let timeout_secs = match o.value("timeout") {
        Some(s) => s.parse::<u64>().ok().filter(|&v| v > 0).ok_or_else(|| format!("--timeout expects positive seconds, not {s}"))?,
        None => 5,
    };
    Ok(Config {
        ssh_config,
        ssh_config_given: o.value("ssh-config").is_some(),
        eidetic: o.value("eidetic").map(PathBuf::from),
        hosts: o.all("host").to_vec(),
        local_only: o.flag("local-only"),
        force: o.flag("force"),
        dry_run: o.flag("dry-run"),
        timeout_secs,
        ssh_prog: o.value("ssh").unwrap_or("ssh").to_string(),
    })
}

fn find_eidetic_root(explicit: Option<&Path>) -> Result<PathBuf, String> {
    if let Some(dir) = explicit {
        if dir.join("crates/house/Cargo.toml").is_file() {
            return Ok(dir.to_path_buf());
        }
        return Err(format!("{} does not contain crates/house/Cargo.toml", dir.display()));
    }
    if let Some(top) = crate::resolved::toplevel()
        && top.join("crates/house/Cargo.toml").is_file()
    {
        return Ok(top);
    }
    Err("run `house fleet` inside the eidetic checkout or pass `--eidetic DIR`".into())
}

fn target_revision(root: &Path, dry_run: bool) -> Result<(String, String), String> {
    if !dry_run {
        let dirty = crate::resolved::git_out(
            &["status", "--porcelain", "--", "crates/house", "crates/line-ceiling", "crates/responsa"],
            Some(root),
        )
        .ok_or("git status failed in eidetic")?;
        if !String::from_utf8_lossy(&dirty).trim().is_empty() {
            return Err("crates/house (or its sibling tool crates) has uncommitted changes; commit first so local and fleet hosts install the same revision".into());
        }
    }
    let full = crate::resolved::git_out(&["rev-parse", "HEAD"], Some(root)).ok_or("git rev-parse HEAD failed")?;
    let sha = String::from_utf8_lossy(&full).trim().to_string();
    let short = sha.get(..7).unwrap_or(&sha);
    let manifest = std::fs::read_to_string(root.join("crates/house/Cargo.toml")).map_err(|e| format!("crates/house/Cargo.toml: {e}"))?;
    let table: toml::Table = manifest.parse().map_err(|e| format!("crates/house/Cargo.toml: {e}"))?;
    let pkg_ver = table
        .get("package")
        .and_then(toml::Value::as_table)
        .and_then(|p| p.get("version"))
        .and_then(toml::Value::as_str)
        .ok_or("crates/house/Cargo.toml has no package.version")?;
    let ver = format!("house {pkg_ver} ({short})");
    Ok((sha, ver))
}

/// Renames an existing Windows `house.exe` to `house.old.exe` so `cargo install`
/// can write a new binary even while `house.exe` is the running process.
pub(crate) fn prepare_windows_exe_slot(exe: &Path) -> Result<Option<PathBuf>, String> {
    if !exe.exists() {
        return Ok(None);
    }
    let backup = exe.with_extension("old.exe");
    if backup.exists() {
        let _ = std::fs::remove_file(&backup);
    }
    std::fs::rename(exe, &backup).map_err(|e| format!("rename {} -> {}: {e}", exe.display(), backup.display()))?;
    Ok(Some(backup))
}

pub(crate) fn restore_windows_exe_slot(exe: &Path, backup: Option<&Path>) {
    if !exe.exists()
        && let Some(b) = backup
        && b.exists()
    {
        let _ = std::fs::rename(b, exe);
    }
}

fn install_local(root: &Path, want_ver: &str, force: bool, dry_run: bool) -> Row {
    let bin = cargo_home().map(|h| h.join("bin").join(if cfg!(windows) { "house.exe" } else { "house" }));
    if !force
        && let Some(ref exe) = bin
        && let Ok(out) = Command::new(exe).arg("--version").stdin(Stdio::null()).output()
        && out.status.success()
    {
        let got = String::from_utf8_lossy(&out.stdout).lines().next().unwrap_or("").trim().to_string();
        if got == want_ver {
            return Row { host: "local".into(), status: "current", detail: got, failed: false };
        }
    }
    if dry_run {
        return Row { host: "local".into(), status: "would-update", detail: want_ver.into(), failed: false };
    }
    let moved = if cfg!(windows) {
        match bin.as_deref().map(prepare_windows_exe_slot).transpose() {
            Ok(m) => m.flatten(),
            Err(e) => return Row { host: "local".into(), status: "failed", detail: e, failed: true },
        }
    } else {
        None
    };
    let out = Command::new("cargo")
        .args(["install", "--path", "crates/house", "--force", "--quiet"])
        .current_dir(root)
        .stdin(Stdio::null())
        .output();
    match out {
        Ok(o) if o.status.success() => {
            if let Some(ref b) = moved {
                let _ = std::fs::remove_file(b);
            }
            let verified = bin
                .as_deref()
                .and_then(|exe| Command::new(exe).arg("--version").output().ok())
                .filter(|v| v.status.success())
                .map(|v| String::from_utf8_lossy(&v.stdout).lines().next().unwrap_or("").trim().to_string())
                .filter(|s| !s.is_empty())
                .unwrap_or_else(|| want_ver.to_string());
            Row { host: "local".into(), status: "updated", detail: verified, failed: false }
        }
        Ok(o) => {
            if let Some(ref exe) = bin {
                restore_windows_exe_slot(exe, moved.as_deref());
            }
            let err = String::from_utf8_lossy(&o.stderr);
            let first = err.lines().map(str::trim).find(|l| !l.is_empty()).unwrap_or("cargo install failed");
            Row { host: "local".into(), status: "failed", detail: first.into(), failed: true }
        }
        Err(e) => {
            if let Some(ref exe) = bin {
                restore_windows_exe_slot(exe, moved.as_deref());
            }
            Row { host: "local".into(), status: "failed", detail: format!("cargo: {e}"), failed: true }
        }
    }
}

fn create_bundle(root: &Path, path: &Path, base: Option<&str>) -> Result<Vec<u8>, String> {
    let mut args = vec!["bundle", "create", "-q"];
    let path_str = path.to_str().ok_or("non-UTF-8 temp bundle path")?;
    args.push(path_str);
    args.push("HEAD");
    if let Some(b) = base {
        args.push("--not");
        args.push(b);
    }
    crate::resolved::git_out(&args, Some(root)).ok_or("git bundle create failed")?;
    let bytes = std::fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let _ = std::fs::remove_file(path);
    Ok(bytes)
}

fn build_remote(
    cfg: &Config,
    root: &Path,
    idx: usize,
    target: &Target,
    probe: &HostProbe,
    full_bundle: &[u8],
    commit: &str,
) -> Row {
    let route_note = if probe.route == target.name { String::new() } else { format!(" (via {})", probe.route) };
    let can_inc = probe.cached_head.as_deref().is_some_and(|h| {
        h != commit && crate::resolved::git_out(&["cat-file", "-e", &format!("{h}^{{commit}}")], Some(root)).is_some()
    });
    let inc_path = std::env::temp_dir().join(format!("house-fleet-inc-{}-{idx}.bundle", std::process::id()));
    let payload = if can_inc {
        create_bundle(root, &inc_path, probe.cached_head.as_deref()).unwrap_or_else(|_| full_bundle.to_vec())
    } else {
        full_bundle.to_vec()
    };
    let script = format!(
        "set -e; {REMOTE_PATH}; \
         CACHE=\"$HOME/.cache/house-fleet/eidetic\"; \
         IN=\"$HOME/.cache/house-fleet/in-$$.bundle\"; \
         mkdir -p \"$HOME/.cache/house-fleet\"; \
         cat > \"$IN\"; \
         if [ -d \"$CACHE/.git\" ] && git -C \"$CACHE\" fetch -q \"$IN\" HEAD 2>/dev/null; then \
           git -C \"$CACHE\" checkout -q -f FETCH_HEAD; \
         else \
           rm -rf \"$CACHE\"; \
           git clone -q \"$IN\" \"$CACHE\"; \
           git -C \"$CACHE\" checkout -q -f {commit}; \
         fi; \
         rm -f \"$IN\"; \
         cargo install --path \"$CACHE/crates/house\" --force --quiet; \
         house --version"
    );
    let child = Command::new(&cfg.ssh_prog)
        .args([
            "-o",
            "BatchMode=yes",
            "-o",
            &format!("ConnectTimeout={}", cfg.timeout_secs),
            probe.route.as_str(),
            &script,
        ])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn();
    let mut child = match child {
        Ok(c) => c,
        Err(e) => return Row { host: target.name.clone(), status: "failed", detail: format!("ssh: {e}"), failed: true },
    };
    if let Some(mut stdin) = child.stdin.take() {
        let _ = stdin.write_all(&payload);
    }
    match child.wait_with_output() {
        Ok(o) if o.status.success() => {
            let ver = String::from_utf8_lossy(&o.stdout).lines().last().unwrap_or("").trim().to_string();
            Row { host: target.name.clone(), status: "updated", detail: format!("{ver}{route_note}"), failed: false }
        }
        Ok(o) => {
            let err = String::from_utf8_lossy(&o.stderr);
            let first = err.lines().map(str::trim).find(|l| !l.is_empty()).unwrap_or("remote build failed");
            Row { host: target.name.clone(), status: "failed", detail: format!("{first}{route_note}"), failed: true }
        }
        Err(e) => Row { host: target.name.clone(), status: "failed", detail: format!("ssh wait: {e}"), failed: true },
    }
}

fn copy_from_donor(cfg: &Config, donor_route: &str, target: &Target, recipient_route: &str) -> Row {
    let route_note = if recipient_route == target.name { String::new() } else { format!(" (via {recipient_route})") };
    let fetched = Command::new(&cfg.ssh_prog)
        .args(["-o", "BatchMode=yes", donor_route, &format!("{REMOTE_PATH}; cat \"$HOME/.cargo/bin/house\"")])
        .stdin(Stdio::null())
        .output();
    let bytes = match fetched {
        Ok(o) if o.status.success() && !o.stdout.is_empty() => o.stdout,
        _ => return Row { host: target.name.clone(), status: "failed", detail: format!("could not read binary from {donor_route}"), failed: true },
    };
    let install = format!(
        "set -e; {REMOTE_PATH}; mkdir -p \"$HOME/.cargo/bin\"; \
         cat > \"$HOME/.cargo/bin/house.new\"; chmod +x \"$HOME/.cargo/bin/house.new\"; \
         mv -f \"$HOME/.cargo/bin/house.new\" \"$HOME/.cargo/bin/house\"; house --version"
    );
    let Ok(mut child) = Command::new(&cfg.ssh_prog)
        .args(["-o", "BatchMode=yes", recipient_route, &install])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
    else {
        return Row { host: target.name.clone(), status: "failed", detail: "ssh spawn failed".into(), failed: true };
    };
    if let Some(mut stdin) = child.stdin.take() {
        let _ = stdin.write_all(&bytes);
    }
    match child.wait_with_output() {
        Ok(o) if o.status.success() => {
            let ver = String::from_utf8_lossy(&o.stdout).lines().last().unwrap_or("").trim().to_string();
            Row { host: target.name.clone(), status: "copied", detail: format!("{ver} from {donor_route}{route_note}"), failed: false }
        }
        Ok(o) => {
            let err = String::from_utf8_lossy(&o.stderr);
            let first = err.lines().map(str::trim).find(|l| !l.is_empty()).unwrap_or("binary copy failed");
            Row { host: target.name.clone(), status: "failed", detail: format!("{first}{route_note}"), failed: true }
        }
        Err(e) => Row { host: target.name.clone(), status: "failed", detail: format!("ssh: {e}"), failed: true },
    }
}

/// No fleet is described on this machine: no host was named, no `--ssh-config`
/// was passed, and the default config file is absent.
fn no_fleet_here(hosts: &[String], ssh_config_given: bool, ssh_config: &Path) -> bool {
    hosts.is_empty() && !ssh_config_given && !ssh_config.exists()
}

fn execute(cfg: &Config) -> Result<Vec<Row>, String> {
    let root = find_eidetic_root(cfg.eidetic.as_deref())?;
    let (commit, want_ver) = target_revision(&root, cfg.dry_run)?;
    let mut rows = vec![install_local(&root, &want_ver, cfg.force, cfg.dry_run)];
    if rows[0].failed || cfg.local_only {
        return Ok(rows);
    }
    if no_fleet_here(&cfg.hosts, cfg.ssh_config_given, &cfg.ssh_config) {
        rows.push(Row {
            host: "fleet".into(),
            status: "skipped",
            detail: format!("no SSH config at {}; installed here only", cfg.ssh_config.display()),
            failed: false,
        });
        return Ok(rows);
    }
    let targets = ssh::resolve_targets(&cfg.ssh_config, &cfg.hosts)?;
    if targets.is_empty() {
        return Ok(rows);
    }
    let probe_next = AtomicUsize::new(0);
    let probe_slots: Vec<std::sync::Mutex<Option<ProbeOutcome>>> =
        (0..targets.len()).map(|_| std::sync::Mutex::new(None)).collect();
    std::thread::scope(|s| {
        for _ in 0..targets.len().clamp(1, MAX_WORKERS) {
            s.spawn(|| {
                loop {
                    let i = probe_next.fetch_add(1, Ordering::Relaxed);
                    if i >= targets.len() {
                        break;
                    }
                    let res = ssh::probe_target(&cfg.ssh_prog, &targets[i], cfg.timeout_secs);
                    *probe_slots[i].lock().unwrap() = Some(res);
                }
            });
        }
    });
    let probes: Vec<ProbeOutcome> = probe_slots.into_iter().map(|m| m.into_inner().unwrap().unwrap()).collect();
    let full_path = std::env::temp_dir().join(format!("house-fleet-full-{}.bundle", std::process::id()));
    let full_bundle = if cfg.dry_run { Vec::new() } else { create_bundle(&root, &full_path, None)? };
    let remote_rows = run_remote_updates(cfg, &root, &targets, &probes, &full_bundle, &commit, &want_ver);
    rows.extend(remote_rows);
    Ok(rows)
}

fn run_remote_updates(
    cfg: &Config,
    root: &Path,
    targets: &[Target],
    probes: &[ProbeOutcome],
    full_bundle: &[u8],
    commit: &str,
    want_ver: &str,
) -> Vec<Row> {
    let slots: Vec<std::sync::Mutex<Option<Row>>> = (0..targets.len()).map(|_| std::sync::Mutex::new(None)).collect();
    let mut need_donor: Vec<(usize, String, String)> = Vec::new();
    let mut build_indices: Vec<usize> = Vec::new();
    for (i, (target, probe)) in targets.iter().zip(probes.iter()).enumerate() {
        match probe {
            ProbeOutcome::Unreachable(why) => {
                *slots[i].lock().unwrap() = Some(Row { host: target.name.clone(), status: "unreachable", detail: why.clone(), failed: false });
            }
            ProbeOutcome::Online(p) => {
                let route_note = if p.route == target.name { String::new() } else { format!(" (via {})", p.route) };
                if !cfg.force && p.installed_version.as_deref() == Some(want_ver) {
                    *slots[i].lock().unwrap() = Some(Row { host: target.name.clone(), status: "current", detail: format!("{want_ver}{route_note}"), failed: false });
                } else if cfg.dry_run {
                    *slots[i].lock().unwrap() = Some(Row { host: target.name.clone(), status: "would-update", detail: format!("{want_ver}{route_note}"), failed: false });
                } else if p.has_cargo && p.has_cc {
                    build_indices.push(i);
                } else {
                    need_donor.push((i, p.platform.clone(), p.route.clone()));
                }
            }
        }
    }
    let build_next = AtomicUsize::new(0);
    std::thread::scope(|s| {
        for _ in 0..build_indices.len().clamp(0, MAX_WORKERS) {
            s.spawn(|| {
                loop {
                    let pos = build_next.fetch_add(1, Ordering::Relaxed);
                    if pos >= build_indices.len() {
                        break;
                    }
                    let idx = build_indices[pos];
                    if let ProbeOutcome::Online(ref p) = probes[idx] {
                        let row = build_remote(cfg, root, idx, &targets[idx], p, full_bundle, commit);
                        *slots[idx].lock().unwrap() = Some(row);
                    }
                }
            });
        }
    });
    for (idx, platform, route) in need_donor {
        let donor = probes.iter().enumerate().find_map(|(j, pr)| {
            let ProbeOutcome::Online(dp) = pr else { return None };
            let ok = slots[j].lock().unwrap().as_ref().is_some_and(|r| !r.failed && (r.status == "updated" || r.status == "current"));
            (ok && !platform.is_empty() && dp.platform == platform).then(|| dp.route.clone())
        });
        let row = match donor {
            Some(d) => copy_from_donor(cfg, &d, &targets[idx], &route),
            None => Row { host: targets[idx].name.clone(), status: "failed", detail: format!("missing cargo/cc and no matching {platform} donor"), failed: true },
        };
        *slots[idx].lock().unwrap() = Some(row);
    }
    slots.into_iter().map(|m| m.into_inner().unwrap().unwrap()).collect()
}

fn print_table(rows: &[Row]) {
    let w_host = rows.iter().map(|r| r.host.len()).max().unwrap_or(4).max(4);
    let w_stat = rows.iter().map(|r| r.status.len()).max().unwrap_or(6).max(6);
    for r in rows {
        println!("{:<w_host$}  {:<w_stat$}  {}", r.host, r.status, r.detail);
    }
}
