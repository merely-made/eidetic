// Copyright 2026 Mark Alan Boykin
// SPDX-License-Identifier: MPL-2.0

use super::ssh::{Target, parse_ssh_config};
use super::{no_fleet_here, prepare_windows_exe_slot, restore_windows_exe_slot};

#[test]
fn parses_concrete_hosts_and_groups_shared_host_key_alias_routes() {
    let cfg = "\
# Comment header
Host box-alpha alpha-old
    HostName 198.51.100.10
    HostKeyAlias alpha.local

Host mac-primary mac
    HostName 198.51.100.20
    HostKeyAlias workstation.local

Host mac-fallback
    HostName 198.51.100.21
    HostKeyAlias workstation.local

Host *
    User tester
    ConnectTimeout 8
";
    let got = parse_ssh_config(cfg);
    assert_eq!(
        got,
        vec![
            Target {
                name: "box-alpha".into(),
                routes: vec!["box-alpha".into()],
                key_alias: Some("alpha.local".into()),
            },
            Target {
                name: "mac-primary".into(),
                routes: vec!["mac-primary".into(), "mac-fallback".into()],
                key_alias: Some("workstation.local".into()),
            },
        ]
    );
}

#[test]
fn windows_exe_slot_renames_aside_and_restores_on_failure() {
    let dir = std::env::temp_dir().join(format!("house-fleet-slot-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let exe = dir.join("house.exe");
    let backup = dir.join("house.old.exe");
    std::fs::write(&exe, b"v1").unwrap();
    std::fs::write(&backup, b"stale").unwrap();

    let moved = prepare_windows_exe_slot(&exe).unwrap();
    assert_eq!(moved, Some(backup.clone()));
    assert!(!exe.exists());
    assert_eq!(std::fs::read(&backup).unwrap(), b"v1");

    // Simulate failed `cargo install`: backup restores cleanly.
    restore_windows_exe_slot(&exe, moved.as_deref());
    assert_eq!(std::fs::read(&exe).unwrap(), b"v1");

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_missing_default_ssh_config_means_no_fleet_and_is_not_an_error() {
    let dir = std::env::temp_dir().join(format!("house-fleet-nocfg-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let cfg = dir.join("config");

    assert!(no_fleet_here(&[], false, &cfg));
    // A path the caller passed, or a host they named, still goes to the resolver.
    assert!(!no_fleet_here(&[], true, &cfg));
    assert!(!no_fleet_here(&["box-alpha".to_string()], false, &cfg));

    std::fs::write(&cfg, b"Host box-alpha
").unwrap();
    assert!(!no_fleet_here(&[], false, &cfg));

    let _ = std::fs::remove_dir_all(&dir);
}
