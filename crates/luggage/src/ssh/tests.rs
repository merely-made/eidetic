// Copyright 2026 Mark Alan Boykin
// SPDX-License-Identifier: MPL-2.0

use std::io::Cursor;

use base64::{engine::general_purpose::STANDARD, Engine as _};
use minisign::KeyPair;

use super::*;

fn signed_bundle(policy: &Policy, key: &KeyPair, version: &str) -> Bundle {
    let sign = |bytes: &[u8]| {
        minisign::sign(None, &key.sk, Cursor::new(bytes), None, None)
            .unwrap()
            .to_string()
    };
    let artifact = format!("app {version}").into_bytes();
    let manifest = serde_json::to_vec(&json!({
        "version": version,
        "platforms": { (&policy.target): {
            "url": Url::from_file_path(policy.feed.join("app.bin")).unwrap(),
            "signature": STANDARD.encode(sign(&artifact)),
            "blake3": blake3::hash(&artifact).to_hex().as_str(),
            "format": "external",
        }}
    }))
    .unwrap();
    Bundle {
        signature: sign(&manifest).into_bytes(),
        manifest,
        artifact,
    }
}

#[test]
fn publication_replaces_only_with_a_verified_newer_release() {
    let dir = tempfile::tempdir().unwrap();
    let key = KeyPair::generate_unencrypted_keypair().unwrap();
    let policy = Policy {
        feed: dir.path().canonicalize().unwrap(),
        publisher_key: STANDARD.encode(key.pk.to_box().unwrap().to_string()),
        target: "app-test".into(),
        installer: dir.path().join("unused"),
    };
    let path = policy.feed.join(PUBLISHED);
    let running = "1.0.0".parse().unwrap();
    let current = signed_bundle(&policy, &key, "1.1.0");
    let original = current.digest();
    assert_eq!(
        publish(&policy, &path, &running, current).unwrap()["status"],
        "published"
    );

    let mut tampered = signed_bundle(&policy, &key, "1.2.0");
    tampered.artifact.push(0);
    assert!(publish(&policy, &path, &running, tampered).is_err());
    assert_eq!(read_published(&path).unwrap().unwrap().digest(), original);

    let replacement = signed_bundle(&policy, &key, "1.2.0");
    let new_digest = replacement.digest();
    publish(&policy, &path, &running, replacement).unwrap();
    let old = signed_bundle(&policy, &key, "1.1.0");
    assert!(publish(&policy, &path, &running, old).is_err());
    assert_eq!(read_published(&path).unwrap().unwrap().digest(), new_digest);
}

#[test]
fn incomplete_or_extra_upload_bytes_are_refused() {
    let input = Bundle {
        manifest: vec![1],
        signature: vec![2],
        artifact: vec![3],
    };
    let mut frame = Vec::new();
    input.write(&mut frame).unwrap();
    let body = &frame[PUBLISH.len()..];
    assert!(Bundle::read(&mut &body[..body.len() - 1]).is_err());
    frame.push(4);
    assert!(Bundle::read(&mut &frame[PUBLISH.len()..]).is_err());
}

/// A stand-in installer: `running-version` prints the file `running` beside
/// it, and `install VERSION` requires the package `app VERSION` on stdin and
/// records VERSION there.
#[cfg(unix)]
fn write_installer(root: &Path) -> PathBuf {
    use std::os::unix::fs::PermissionsExt as _;

    let installer = root.join("installer");
    fs::write(
        &installer,
        r#"#!/bin/sh
set -eu
root=$(dirname "$0")
case "$1" in
    running-version) cat "$root/running" ;;
    install)
        [ "$(cat)" = "app $2" ]
        printf '%s\n' "$2" > "$root/running"
        ;;
    *) exit 2 ;;
esac
"#,
    )
    .unwrap();
    fs::set_permissions(&installer, fs::Permissions::from_mode(0o700)).unwrap();
    installer
}

/// The same installer as a batch file. It requires what the receiver's
/// cleared environment must still give a Windows program: the Windows
/// directory named (PowerShell and sockets fail without it), its drive (the
/// shell's known folders fail without it) and System32's tools on the path
/// (`findstr` checks the package).
#[cfg(windows)]
fn write_installer(root: &Path) -> PathBuf {
    let installer = root.join("installer.cmd");
    fs::write(
        &installer,
        "@echo off\r\n\
         if not defined SystemRoot exit /b 3\r\n\
         if not \"%SystemDrive%\"==\"%SystemRoot:~0,2%\" exit /b 4\r\n\
         if \"%~1\"==\"running-version\" goto version\r\n\
         if \"%~1\"==\"install\" goto install\r\n\
         exit /b 2\r\n\
         :version\r\n\
         type \"%~dp0running\"\r\n\
         exit /b 0\r\n\
         :install\r\n\
         findstr /x /c:\"app %~2\" >nul || exit /b 1\r\n\
         >\"%~dp0running\" echo %~2\r\n\
         exit /b 0\r\n",
    )
    .unwrap();
    installer
}

#[test]
fn receiver_publishes_then_installs_by_digest() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().canonicalize().unwrap();
    let key = KeyPair::generate_unencrypted_keypair().unwrap();
    let policy = Policy {
        feed: root.join("feed"),
        publisher_key: STANDARD.encode(key.pk.to_box().unwrap().to_string()),
        target: "app-test".into(),
        installer: write_installer(&root),
    };
    fs::create_dir(&policy.feed).unwrap();
    let running = root.join("running");
    fs::write(&running, "1.0.0\n").unwrap();
    let recorded = || fs::read_to_string(&running).unwrap().trim().to_owned();
    let policy_file = root.join("policy.json");
    fs::write(
        &policy_file,
        serde_json::to_vec(&json!({
            "feed": policy.feed,
            "publisher_key": policy.publisher_key,
            "target": policy.target,
            "installer": policy.installer,
        }))
        .unwrap(),
    )
    .unwrap();
    let bundle = signed_bundle(&policy, &key, "1.1.0");
    let request = format!("{}\n", bundle.digest());
    let mut upload = Vec::new();
    bundle.write(&mut upload).unwrap();
    assert_eq!(
        serve(&policy_file, upload.as_slice()).unwrap()["status"],
        "published"
    );
    assert_eq!(recorded(), "1.0.0");
    assert_eq!(
        serve(&policy_file, request.as_bytes()).unwrap()["status"],
        "installed"
    );
    assert_eq!(recorded(), "1.1.0");
    assert!(serve(&policy_file, request.as_bytes()).is_err());
}

#[test]
fn a_dispatcher_serves_only_listed_products_and_the_default_for_none() {
    let dir = tempfile::tempdir().unwrap();
    let policies = dir.path().canonicalize().unwrap();
    for name in ["djinn", "djinn-resident-dev"] {
        fs::write(policies.join(format!("{name}.json")), "{}").unwrap();
    }
    fs::create_dir(policies.join("folder.json")).unwrap();
    let select = |requested| select_policy(&policies, "djinn", requested);
    assert_eq!(select(None).unwrap(), policies.join("djinn.json"));
    assert_eq!(select(Some("")).unwrap(), policies.join("djinn.json"));
    assert_eq!(
        select(Some("djinn-resident-dev")).unwrap(),
        policies.join("djinn-resident-dev.json")
    );
    for refused in [
        "unlisted",
        "folder",
        "../djinn",
        "djinn.json",
        "djinn resident",
        "Djinn",
        "-djinn",
        "djinn-",
        "djinn/../djinn",
    ] {
        assert!(select(Some(refused)).is_err(), "{refused:?}");
    }
    assert!(select_policy(Path::new("relative"), "djinn", None).is_err());
    assert!(select_policy(&policies, "unlisted", None).is_err());
}

#[cfg(unix)]
#[test]
fn a_listed_link_resolves_to_the_policy_beside_its_lock() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().canonicalize().unwrap();
    let products = root.join("products.d");
    fs::create_dir(&products).unwrap();
    fs::write(root.join("djinn.json"), "{}").unwrap();
    std::os::unix::fs::symlink("../djinn.json", products.join("djinn.json")).unwrap();
    assert_eq!(
        select_policy(&products, "djinn", None).unwrap(),
        root.join("djinn.json")
    );
}
