use super::*;

fn args(a: &[&str]) -> Vec<String> {
    a.iter().map(|s| s.to_string()).collect()
}

fn options(a: &[&str]) -> Options {
    let (o, check) = Options::parse(&args(a)).unwrap();
    assert!(!check);
    o
}

fn diff(base: &str, with: &str) -> (Vec<String>, Vec<String>) {
    let mut removed: Vec<String> = base.lines().map(String::from).collect();
    let mut added = Vec::new();
    for l in with.lines() {
        match removed.iter().position(|r| r == l) {
            Some(i) => {
                removed.remove(i);
            }
            None => added.push(l.to_string()),
        }
    }
    (added, removed)
}

#[test]
fn default_carries_every_fixed_hook() {
    let out = render(&Options::default());
    assert!(out.starts_with("# house hooks\n"));
    for want in [
        "fail_fast: true",
        "default_install_hook_types: [pre-commit, post-commit, pre-push]",
        "        entry: house line-ceiling",
        "        types: [text]",
        "        entry: house decisions check",
        "        entry: cargo clippy --all-targets",
        r"        files: '(^|/)(Cargo\.toml|rust-toolchain\.toml|[^/]+\.rs)$'",
        "        entry: house resolved record",
        "        stages: [post-commit]",
        "        entry: house cycles --pushed",
        "        entry: house resolved push",
        "        stages: [pre-push]",
    ] {
        assert!(out.lines().any(|l| l == want), "missing {want:?}");
    }
    assert!(!out.contains("#{") && !out.contains("#}") && !out.contains("{{"));
    assert!(!out.contains("cargo deny"));
    assert!(!out.contains("additional_dependencies") && !out.contains("language: rust"));
    assert_eq!(out.matches("        entry: house ").count(), 5);
}

#[test]
fn only_the_resolved_and_cycle_hooks_leave_the_default_stage() {
    let every = options(&["--deny", "--clippy", "-p a"]);
    for o in [Options::default(), every] {
        let out = render(&o);
        assert!(out.lines().any(|l| l == "default_stages: [pre-commit]"));
        let staged: Vec<(&str, &str)> = out
            .split("      - id: ")
            .skip(1)
            .filter_map(|hook| {
                let id = hook.lines().next().unwrap();
                hook.lines().find_map(|l| l.trim().strip_prefix("stages: ")).map(|s| (id, s))
            })
            .collect();
        assert_eq!(staged, [("record-resolved", "[post-commit]"), ("cycles", "[pre-push]"), ("push-resolved", "[pre-push]")]);
    }
}

#[test]
fn no_decisions_drops_only_that_hook() {
    let base = render(&Options::default());
    let (added, removed) = diff(&base, &render(&options(&["--no-decisions"])));
    assert_eq!(added, ["# house hooks --no-decisions"]);
    assert_eq!(removed[0], "# house hooks");
    assert!(removed.iter().any(|l| l == "        entry: house decisions check"));
    assert!(removed.iter().any(|l| l == "      - id: decisions"));
    assert_eq!(removed.len(), 1 + 6);
}

#[test]
fn deny_adds_only_the_bans_hook() {
    let base = render(&Options::default());
    let (added, removed) = diff(&base, &render(&options(&["--deny"])));
    assert_eq!(removed, ["# house hooks"]);
    assert_eq!(added[0], "# house hooks --deny");
    assert_eq!(
        &added[1..],
        [
            "      - id: dependency-bans",
            "        name: dependency bans",
            "        entry: cargo deny check bans",
            r"        files: '(^|/)(Cargo\.toml|rust-toolchain(\.toml)?|deny\.toml|duplicates\.toml|\.pre-commit-config\.yaml|\.cargo/.*|[^/]+\.rs)$'",
            "        language: system",
            "        pass_filenames: false",
        ]
    );
}

#[test]
fn each_clippy_adds_one_pass_after_the_first() {
    let extra = "--all-targets -p mere-rdf --features mere-rdf/query";
    let out = render(&options(&["--clippy", extra, "--clippy", "-p x"]));
    let first = out.lines().next().unwrap();
    assert_eq!(first, format!("# house hooks --clippy '{extra}' --clippy '-p x'"));
    let base = render(&Options::default());
    let (added, removed) = diff(&base, &out);
    assert_eq!(removed, ["# house hooks"]);
    assert_eq!(added.len(), 1 + 2 * 6);
    assert!(out.contains(&format!("      - id: clippy-2\n        name: clippy {extra}\n        entry: cargo clippy {extra}\n")));
    assert!(out.contains("      - id: clippy-3\n        name: clippy -p x\n        entry: cargo clippy -p x\n"));
    let at = |s: &str| out.find(s).unwrap();
    assert!(at("id: clippy\n") < at("id: clippy-2") && at("id: clippy-2") < at("id: clippy-3"));
}

#[test]
fn risky_scalars_are_quoted() {
    assert_eq!(yaml_scalar("cargo clippy -p a"), "cargo clippy -p a");
    assert_eq!(yaml_scalar("cargo clippy -- -D x: y"), "'cargo clippy -- -D x: y'");
    assert_eq!(yaml_scalar("a #b's"), "'a #b''s'");
}

#[test]
fn check_passes_on_its_own_output() {
    for a in [&[][..], &["--no-decisions"], &["--deny", "--clippy", "--all-targets -p a --features a/q"]] {
        let text = render(&options(a));
        assert_eq!(check_text(&text), Ok(()), "{a:?}");
        assert_eq!(check_text(&text.replace('\n', "\r\n")), Ok(()));
    }
}

#[test]
fn check_fails_on_an_edited_file() {
    let text = render(&options(&["--deny"]));
    let edited = text.replace("cargo deny check bans", "cargo deny check");
    let err = check_text(&edited).unwrap_err();
    assert!(err.contains("house hooks --deny") && !err.contains('\n'), "{err}");
    let options_changed = text.replacen("# house hooks --deny", "# house hooks", 1);
    assert!(check_text(&options_changed).is_err());
    assert!(check_text("fail_fast: true\n").unwrap_err().contains("does not start with"));
    assert!(check_text("# house hooks --check\n").is_err());
    assert!(check_text("# house hookss\n").is_err());
}

#[test]
fn bad_options_are_refused() {
    assert!(Options::parse(&args(&["--clippy"])).is_err());
    assert!(Options::parse(&args(&["--clippy", " "])).is_err());
    assert!(Options::parse(&args(&["--frob"])).is_err());
    assert!(Options::parse(&args(&["--check"])).unwrap().1);
}

#[test]
fn base_regen_and_local_change_only_their_parts() {
    let base = render(&Options::default());
    let (added, removed) = diff(&base, &render(&options(&["--clippy-base", "-p a -p b --all-targets"])));
    assert_eq!(added.len(), 2);
    assert!(added.iter().any(|l| l == "        entry: cargo clippy -p a -p b --all-targets"));
    assert!(removed.iter().any(|l| l == "        entry: cargo clippy --all-targets"));

    let (added, removed) = diff(&base, &render(&options(&["--regen"])));
    assert_eq!(removed, ["# house hooks"]);
    assert!(added.iter().any(|l| l == "        entry: house decisions regen --stage"));
    assert_eq!(added.len(), 1 + 6);
    assert!(!render(&options(&["--no-decisions", "--regen"])).contains("decisions regen"));

    let with_local = Options { local: Some(("hooks.local.yaml".into(), "- id: pack-json\n  language: fail\n".into())), ..Options::default() };
    let out = render(&with_local);
    assert!(out.starts_with("# house hooks --local hooks.local.yaml\n"));
    let lines: Vec<&str> = out.lines().collect();
    let at = lines.iter().position(|l| *l == "      - id: pack-json").expect("the local block");
    assert_eq!(lines[at + 1], "        language: fail");
    assert!(lines[at..].iter().any(|l| l.contains("id: record-resolved")));
}

#[test]
fn deny_args_sit_before_check_bans() {
    let out = render(&options(&["--deny-args", "--manifest-path host/Cargo.toml"]));
    assert!(out.starts_with("# house hooks --deny-args '--manifest-path host/Cargo.toml'\n"));
    assert!(out.lines().any(|l| l == "        entry: cargo deny --manifest-path host/Cargo.toml check bans"));
    assert!(render(&options(&["--deny"])).lines().any(|l| l == "        entry: cargo deny check bans"));
}


#[test]
fn bans_adds_a_pass_per_workspace() {
    let base = render(&Options::default());
    let out = render(&options(&["--bans", ".", "--bans", "native", "--bans", "apps/signalman-desktop"]));
    let (added, removed) = diff(&base, &out);
    assert_eq!(removed, ["# house hooks"]);
    assert_eq!(added[0], "# house hooks --bans . --bans native --bans apps/signalman-desktop");
    for want in [
        "      - id: convergence",
        "        name: convergence",
        "        entry: house convergence",
        "      - id: convergence-native",
        "        name: convergence native",
        "        entry: house convergence --manifest native/Cargo.toml",
        "      - id: convergence-apps-signalman-desktop",
        "        entry: house convergence --manifest apps/signalman-desktop/Cargo.toml",
    ] {
        assert!(added.iter().any(|l| l == want), "missing {want:?}");
    }
    assert_eq!(added.len(), 1 + 3 * 6);
    assert!(check_text(&out).is_ok());
}

#[test]
fn bans_refuses_bad_directories_and_the_old_form() {
    let bad: [&[&str]; 9] = [
        &["--bans"],
        &["--bans", ""],
        &["--bans", "../x"],
        &["--bans", "a//b"],
        &["--bans", "a/"],
        &["--bans", "C:/x"],
        &["--bans", "a b"],
        &["--bans", "./a"],
        &["--bans", "/a"],
    ];
    for b in bad {
        assert!(Options::parse(&args(b)).is_err(), "{b:?}");
    }
    assert!(Options::parse(&args(&["--bans", "a", "--bans", "a"])).unwrap_err().contains("twice"));
    assert!(Options::parse(&args(&["--bans", ".", "--deny"])).unwrap_err().contains("replaces"));
    assert!(Options::parse(&args(&["--deny-args", "-q", "--bans", "a"])).unwrap_err().contains("replaces"));
}

#[test]
fn lints_adds_one_hook_for_every_named_workspace() {
    let base = render(&Options::default());
    let (added, removed) = diff(&base, &render(&options(&["--lints", "."])));
    assert_eq!(removed, ["# house hooks"]);
    assert_eq!(added[0], "# house hooks --lints .");
    assert!(added.iter().any(|l| l == "        entry: house lints --check"));
    assert_eq!(added.len(), 1 + 6);

    let out = render(&options(&["--lints", ".", "--lints", "crates/house"]));
    let entry = "        entry: house lints --check --manifest Cargo.toml --manifest crates/house/Cargo.toml";
    assert_eq!(out.lines().filter(|l| *l == entry).count(), 1);
    assert!(check_text(&out).is_ok());
    assert!(check_text(&out.replace(" --manifest Cargo.toml", "")).is_err());
    for bad in [&["--lints"][..], &["--lints", "../x"], &["--lints", ".", "--lints", "."]] {
        assert!(Options::parse(&args(bad)).is_err(), "{bad:?}");
    }
}

#[test]
fn patches_adds_the_check_hook() {
    let base = render(&Options::default());
    let out = render(&options(&["--bans", ".", "--patches"]));
    let (added, removed) = diff(&base, &out);
    assert_eq!(removed, ["# house hooks"]);
    assert_eq!(added[0], "# house hooks --bans . --patches");
    for want in [
        "      - id: house-patches",
        "        entry: house patches --check",
        r"        files: '(^|/)(Cargo\.toml|rust-toolchain(\.toml)?|deny\.toml|duplicates\.toml|\.pre-commit-config\.yaml|\.cargo/.*|[^/]+\.rs)$'",
        "        pass_filenames: false",
    ] {
        assert!(added.iter().any(|l| l == want), "missing {want:?}");
    }
    assert_eq!(added.len(), 1 + 6 + 6);
    assert_eq!(check_text(&out), Ok(()));
    assert!(check_text(&out.replace(" --patches", "")).is_err());
}

#[test]
fn sync_updates_stale_repo_and_family_dir_preserving_local_hooks() {
    let tmp = std::env::temp_dir().join(format!("house-hooks-sync-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&tmp);
    let r1 = tmp.join("repo-one");
    let r2 = tmp.join("repo-two");
    let r3 = tmp.join("repo-handwritten");
    std::fs::create_dir_all(&r1).unwrap();
    std::fs::create_dir_all(&r2).unwrap();
    std::fs::create_dir_all(&r3).unwrap();

    std::fs::write(r1.join("hooks.local.yaml"), "- id: custom\n  language: fail\n").unwrap();
    std::fs::write(r1.join(FILE), "# house hooks --no-decisions --bans . --patches --local hooks.local.yaml\nstale\n")
        .unwrap();
    std::fs::write(r2.join(FILE), render(&options(&["--no-decisions"]))).unwrap();
    std::fs::write(r3.join(FILE), "repos: []\n").unwrap();

    let (updated, current, skipped) = sync_family(&tmp).unwrap();
    assert_eq!(updated, vec!["repo-one".to_string()]);
    assert_eq!(current, 1);
    assert_eq!(skipped, vec!["repo-handwritten".to_string()]);

    let synced = std::fs::read_to_string(r1.join(FILE)).unwrap();
    assert_eq!(check_text_in(&synced, &r1), Ok(()));
    assert!(synced.contains("id: custom"));
    assert!(!sync_repo(&r1).unwrap());

    let _ = std::fs::remove_dir_all(&tmp);
}
