// Copyright 2026 Mark Alan Boykin
// SPDX-License-Identifier: MPL-2.0

use std::path::{Path, PathBuf};

use super::record::{self, Counts, Ending, Record, RepoEntry, TestResult};
use super::*;

fn strings(a: &[&str]) -> Vec<String> {
    a.iter().map(|s| (*s).to_string()).collect()
}

#[test]
fn the_host_floor_and_command_are_required() {
    let s = parse(&strings(&["--host", "T-PC", "--floor-gb", "150", "--", "cargo", "test", "--workspace"])).unwrap();
    assert_eq!((s.host.as_str(), s.floor_gb.as_str(), s.ssh.as_str(), s.house.as_str()), ("T-PC", "150", "ssh", "house"));
    assert_eq!(s.command, ["cargo", "test", "--workspace"]);
    assert_eq!((s.branch, s.repo, s.record), (None, None, None));
    let s = parse(&strings(&["--host=h", "--floor-gb=1", "--branch", "b", "--house", "~/x/house", "--", "a", "--", "b"])).unwrap();
    assert_eq!(s.branch.as_deref(), Some("b"));
    assert_eq!(s.command, ["a", "--", "b"]);
    for bad in [
        &["--floor-gb", "1", "--", "x"][..],
        &["--host", "h", "--", "x"],
        &["--host", "h", "--floor-gb", "1", "--"],
        &["--host", "h", "--floor-gb", "1", "x"],
        &["--host", "h", "--floor-gb", "-1", "--", "x"],
        &["--host", "h", "--floor-gb", "1", "--nope", "--", "x"],
    ] {
        assert!(parse(&strings(bad)).is_err(), "{bad:?}");
    }
}

#[test]
fn words_reach_the_host_shell_quoted() {
    assert_eq!(sh_quote("cargo"), "cargo");
    assert_eq!(sh_quote("--floor-gb=150"), "--floor-gb=150");
    assert_eq!(sh_quote(""), "''");
    assert_eq!(sh_quote("a b"), "'a b'");
    assert_eq!(sh_quote("it's"), r"'it'\''s'");
    assert_eq!(sh_quote("$(rm -rf ~)"), "'$(rm -rf ~)'");
    assert_eq!(sh_quote("~/lanes/build/eidetic/debug/house"), "~/lanes/build/eidetic/debug/house");
    assert_eq!(sh_quote("~/a b"), "~/'a b'");
    assert_eq!(sh_quote("~user"), "'~user'");
}

#[test]
fn the_receive_command_carries_the_commit_bundle_size_floor_and_command() {
    let s = parse(&strings(&["--host", "T-PC", "--floor-gb", "150", "--interval", "5", "--", "dbus-run-session", "--", "cargo", "test"])).unwrap();
    let words = receive_words(&s, "murm", "l4/probe", "0123abcd", 2048);
    assert_eq!(
        words,
        strings(&[
            "house", "remote", "receive", "--repo", "murm", "--branch", "l4/probe", "--commit", "0123abcd", "--bundle-bytes",
            "2048", "--floor-gb", "150", "--interval", "5", "--", "dbus-run-session", "--", "cargo", "test",
        ])
    );
    let args = ssh_args("T-PC", &strings(&["house", "remote", "heads", "--repo", "murm", "x y"]));
    assert_eq!(args, strings(&["-o", "BatchMode=yes", "T-PC", "house remote heads --repo murm 'x y'"]));
}

#[test]
fn first_contact_bundles_in_full_and_later_runs_less_what_the_host_has() {
    let heads = strings(&["aaa", "bbb", "ccc"]);
    assert_eq!(select("new", &[], &[]), Bundle::Create { not: vec![] });
    assert_eq!(select("bbb", &heads, &[]), Bundle::None, "the host already has the commit");
    assert_eq!(select("new", &heads, &strings(&["aaa", "ccc"])), Bundle::Create { not: strings(&["aaa", "ccc"]) });
    assert_eq!(select("new", &heads, &strings(&["zzz"])), Bundle::Create { not: vec![] }, "only host heads are excluded");
    assert_eq!(bundle_args("/t/x.bundle", "b", &[]), strings(&["bundle", "create", "-q", "/t/x.bundle", "refs/heads/b"]));
    assert_eq!(
        bundle_args("x", "b", &strings(&["aaa"])),
        strings(&["bundle", "create", "-q", "x", "refs/heads/b", "--not", "aaa"])
    );
}

#[test]
fn batch_check_keeps_only_present_commits() {
    let out = "aaa commit 250\nbbb missing\nccc tree 40\nddd commit 12\n";
    assert_eq!(present(out), strings(&["aaa", "ddd"]));
}

#[test]
fn worktrees_holding_a_branch_are_found() {
    let porcelain = "worktree /r/main\nHEAD 111\nbranch refs/heads/main\n\nworktree /t/lane\nHEAD 222\nbranch refs/heads/l4\n\nworktree /t/det\nHEAD 333\ndetached\n";
    assert_eq!(worktrees_on(porcelain, "l4"), [PathBuf::from("/t/lane")]);
    assert!(worktrees_on(porcelain, "l").is_empty());
    assert_eq!(worktrees_on(porcelain, "main"), [PathBuf::from("/r/main")]);
}

#[test]
fn the_repository_is_named_by_origin_else_the_directory() {
    let top = Path::new("/t/lr4/murm-lane");
    assert_eq!(repo_name(Some("https://github.com/merely-made/murm.git"), top).as_deref(), Some("murm"));
    assert_eq!(repo_name(Some("git@github.com:merely-made/murm"), top).as_deref(), Some("murm"));
    assert_eq!(repo_name(Some("/srv/git/eidetic/"), top).as_deref(), Some("eidetic"));
    assert_eq!(repo_name(None, top).as_deref(), Some("murm-lane"));
    assert!(checked_name("murm").is_ok() && checked_name("wgpu-graft.2").is_ok());
    for bad in ["", ".", "..", "a/b", "a b", "~x", "a;b"] {
        assert!(checked_name(bad).is_err(), "{bad:?}");
    }
}

const LOG: &str = "   Compiling murm v0.1.0
    Finished `test` profile [unoptimized] target(s) in 1m 02s
     Running unittests src/lib.rs (/home/m/lanes/build/murm/debug/deps/murm_transport-0a1b2c3d4e5f6a7b)

running 3 tests
test p2panda_transport::tests::mdns_binds ... ok
test p2panda_transport::tests::a_default_bind_listens_on_every_interface ... ignored, needs a LAN
test slow::one ... FAILED

failures:

---- slow::one stdout ----
thread panicked

test result: FAILED. 1 passed; 1 failed; 1 ignored; 0 measured; 2 filtered out; finished in 0.31s

     Running tests/seed_residue.rs (C:\\t\\build\\lr4-murm\\debug\\deps\\seed_residue-00ff00ff00ff00ff.exe)

running 1 test
test seed_residue_mdns_shape ... ok

test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.01s

   Doc-tests murm_transport

running 1 test
test crates/transport/src/lib.rs - Builder::loopback (line 40) ... ok

test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.20s
";

#[test]
fn cargo_test_output_reads_as_results_under_their_binaries_and_sums() {
    let (counts, results) = record::parse_tests(LOG);
    assert_eq!(counts, Counts { suites: 3, passed: 3, failed: 1, ignored: 1, measured: 0, filtered_out: 2 });
    let got: Vec<(&str, &str, &str)> = results.iter().map(|t| (t.binary.as_str(), t.name.as_str(), t.outcome.as_str())).collect();
    assert_eq!(
        got,
        [
            ("murm_transport", "p2panda_transport::tests::mdns_binds", "ok"),
            ("murm_transport", "p2panda_transport::tests::a_default_bind_listens_on_every_interface", "ignored"),
            ("murm_transport", "slow::one", "FAILED"),
            ("seed_residue", "seed_residue_mdns_shape", "ok"),
            ("doc-tests murm_transport", "crates/transport/src/lib.rs - Builder::loopback (line 40)", "ok"),
        ]
    );
}

#[test]
fn bundle_headers_name_their_prerequisites() {
    let full = b"# v2 git bundle\n1111 refs/heads/l4\n\nPACK....";
    let h = record::parse_bundle_header(full).unwrap();
    assert!(h.prerequisites.is_empty());
    assert_eq!(h.refs, [("1111".to_string(), "refs/heads/l4".to_string())]);
    let inc = b"# v3 git bundle\n@object-format=sha1\n-aaaa an old commit\n-bbbb\n2222 refs/heads/l4\n\nPACK";
    let h = record::parse_bundle_header(inc).unwrap();
    assert_eq!(h.prerequisites, ["aaaa", "bbbb"]);
    assert!(record::parse_bundle_header(b"PK\x03\x04\n\n").is_err());
    assert!(record::parse_bundle_header(b"# v2 git bundle\n1111 refs/heads/l4").is_err());
}

fn sample(ending: Ending) -> Record {
    Record {
        host: "T-PC".into(),
        started_unix: 1_764_500_000,
        repos: vec![RepoEntry {
            name: "murm".into(),
            branch: "l4/probe".into(),
            commit: "0123456789abcdef0123456789abcdef01234567".into(),
            bundle: "full".into(),
            bundle_bytes: 4096,
            dirty_before: 0,
            dirty_after: 2,
        }],
        worktree: "/home/m/lanes/murm".into(),
        build_dir: "/home/m/lanes/build/murm".into(),
        command: strings(&["cargo", "test"]),
        floor_gb: 150.0,
        ending,
        wall_s: 61.234,
        build_dir_bytes: 3 * 1_073_741_824,
        free_before: Some(10),
        free_after: None,
        counts: Counts { suites: 2, passed: 5, failed: 0, ignored: 1, measured: 0, filtered_out: 0 },
        results: vec![TestResult { binary: "b".into(), name: "n".into(), outcome: "ok".into() }],
        log: "/home/m/lanes/logs/murm-1.log".into(),
    }
}

#[test]
fn a_record_round_trips_through_its_summary() {
    let text = sample(Ending::Exited(Some(0))).to_json().pretty();
    let json = crate::json::parse(&text).unwrap();
    assert_eq!(json.get("schema").and_then(crate::json::Json::as_str), Some(record::SCHEMA));
    assert_eq!(json.get("wall_s"), Some(&crate::json::Json::Float(61.2)));
    assert_eq!(json.get("free_bytes_after"), Some(&crate::json::Json::Null));
    let s = record::summarize(&text).unwrap();
    assert_eq!(s.exit, 0);
    assert_eq!(
        s.line,
        "T-PC murm at 0123456789ab: exited 0, 5 passed, 0 failed, 1 ignored in 2 suites, dirty 0 then 2, 61.2 s, build dir 3.00 GB"
    );
    assert_eq!(record::summarize(&sample(Ending::Exited(Some(101))).to_json().pretty()).unwrap().exit, 101);
    assert_eq!(record::summarize(&sample(Ending::Stopped).to_json().pretty()).unwrap().exit, crate::watch::FLOOR_EXIT);
    assert_eq!(record::summarize(&sample(Ending::Exited(None)).to_json().pretty()).unwrap().exit, 1);
}

#[test]
fn a_record_of_another_schema_or_shape_is_refused() {
    let other = sample(Ending::Exited(Some(0))).to_json().pretty().replace(record::SCHEMA, "house-remote-v0");
    assert!(record::summarize(&other).unwrap_err().contains("house-remote-v0"));
    assert!(record::summarize("not json").is_err());
    assert!(record::summarize(r#"{"schema": "house-remote-v1", "repos": []}"#).is_err());
}

#[test]
fn a_directory_sums_its_files() {
    let dir = std::env::temp_dir().join(format!("house-remote-size-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("a/b")).unwrap();
    std::fs::write(dir.join("x"), [0u8; 10]).unwrap();
    std::fs::write(dir.join("a/b/y"), [0u8; 32]).unwrap();
    assert_eq!(record::dir_bytes(&dir), 42);
    assert_eq!(record::dir_bytes(&dir.join("missing")), 0);
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn a_reply_reads_as_a_record_a_run_still_going_or_a_partial_one() {
    let rec = sample(Ending::Exited(Some(0))).to_json().pretty();
    let both = format!("house-remote-run murm-1764500000\nhouse-remote-run murm-1764500000\n{rec}\n");
    assert_eq!(parse_reply(&both), Reply::Done { id: "murm-1764500000".into(), record: format!("{rec}\n") });
    assert_eq!(parse_reply("house-remote-running murm-1764500000-2\n"), Reply::Running { id: "murm-1764500000-2".into() });
    assert_eq!(parse_reply("house-remote-run murm-1\n"), Reply::Partial { id: Some("murm-1".into()) }, "the connection dropped");
    assert_eq!(parse_reply(""), Reply::Partial { id: None });
    assert_eq!(tagged_id("house-remote-running murm-1\n", "house-remote-run"), None, "the tag is a whole word");
    assert_eq!(tagged_id("house-remote-run murm-1\n", "house-remote-run"), Some("murm-1"));
    assert_eq!(tagged_id("house-remote-run \n", "house-remote-run"), None);
}

#[test]
fn run_ids_carry_the_repository_and_start_and_the_latest_is_found() {
    use super::host::{id_parts, latest_of};
    assert_eq!(id_parts("murm", "murm-1764500000"), Some((1_764_500_000, 1)));
    assert_eq!(id_parts("murm", "murm-1764500000-3"), Some((1_764_500_000, 3)));
    assert_eq!(id_parts("lr4-probe", "lr4-probe-17"), Some((17, 1)));
    assert_eq!(id_parts("murm", "murmur-17"), None);
    assert_eq!(id_parts("murm", "murm-x"), None);
    let names = ["murm-100.log", "murm-200.log", "murm-200-2.log", "murm-99999.json", "lr4-probe-900.log", "murm-30.log"];
    assert_eq!(latest_of("murm", names).as_deref(), Some("murm-200-2"));
    assert_eq!(latest_of("lr4-probe", names).as_deref(), Some("lr4-probe-900"));
    assert_eq!(latest_of("knot", names), None);
}

#[test]
fn the_detached_run_gets_the_job_its_id_and_its_bundle() {
    let args = strings(&[
        "--root", "/l", "--repo", "murm", "--branch", "l4", "--commit", "0123456789abcdef0123456789abcdef01234567", "--bundle-bytes", "9",
        "--floor-gb", "150", "--interval", "5", "--", "cargo", "test",
    ]);
    let job = super::runner::parse(&args).unwrap();
    let run = super::runner::run_args(&job, "murm-17", Some(Path::new("/l/inbox/murm-17.bundle")));
    let root = job.layout.root.to_string_lossy().into_owned();
    let want = [
        "remote", "run", "--id", "murm-17", "--repo", "murm", "--branch", "l4", "--commit", "0123456789abcdef0123456789abcdef01234567",
        "--root", &root, "--floor-gb", "150", "--bundle", "/l/inbox/murm-17.bundle", "--interval", "5", "--", "cargo", "test",
    ];
    assert_eq!(run, strings(&want));
    let back = super::runner::parse(&run[2..]).unwrap();
    assert_eq!((back.id.as_deref(), back.bundle.as_deref()), (Some("murm-17"), Some(Path::new("/l/inbox/murm-17.bundle"))));
    assert_eq!(back.plan, job.plan);
    assert!(super::runner::parse(&strings(&["--root", "/l", "--repo", "m", "--branch", "b", "--commit", "abc", "--floor-gb", "1", "--", "x"])).is_err());
}
