use std::path::{Path, PathBuf};
use std::process::{Command, Output};

struct Tree(PathBuf);

impl Tree {
    fn new(name: &str) -> Tree {
        let dir = std::env::temp_dir().join(format!("house-cycles-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("family")).unwrap();
        Tree(dir)
    }

    fn write(&self, path: &str, text: &str) {
        let full = self.0.join(path);
        std::fs::create_dir_all(full.parent().unwrap()).unwrap();
        std::fs::write(full, text).unwrap();
    }

    fn family(&self) -> String {
        self.0.join("family").display().to_string()
    }

    fn manifest(&self, repo: &str, body: &str) {
        self.write(&format!("family/{repo}/Cargo.toml"), &format!("[package]\nname = \"{repo}-crate\"\nversion = \"0.1.0\"\n{body}"));
    }
}

impl Drop for Tree {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn row(repo: &str) -> String {
    format!("{{ git = \"https://github.com/merely-made/{repo}.git\", branch = \"main\" }}")
}

fn git(dir: &Path, args: &[&str]) {
    let hooks = dir.join(".no-hooks");
    let out = Command::new("git")
        .arg("-c")
        .arg(format!("core.hooksPath={}", hooks.display()))
        .args(["-c", "user.name=house test", "-c", "user.email=house@example.invalid", "-c", "commit.gpgsign=false"])
        .args(args)
        .current_dir(dir)
        .output()
        .unwrap();
    assert!(out.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&out.stderr));
}

fn house(dir: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_house"))
        .args(args)
        .env("CARGO_HOME", dir.join("no-cargo-home"))
        .env_remove("CARGO_BUILD_BUILD_DIR")
        .current_dir(dir)
        .output()
        .unwrap()
}

fn cycles(t: &Tree, extra: &[&str]) -> (i32, String) {
    let allow = t.0.join("allowed.toml").display().to_string();
    let mut args = vec!["cycles".to_string(), "--family-dir".into(), t.family(), "--allowlist".into(), allow];
    args.extend(extra.iter().map(|s| (*s).to_string()));
    let out = Command::new(env!("CARGO_BIN_EXE_house")).args(&args).current_dir(&t.0).output().unwrap();
    (out.status.code().unwrap(), String::from_utf8(out.stdout).unwrap())
}

#[test]
fn a_two_repository_cycle_fails_and_the_allowlist_clears_it() {
    let t = Tree::new("pair");
    t.manifest("a", &format!("[dependencies]\nb-crate = {}\n", row("b")));
    t.manifest("b", &format!("[dev-dependencies]\na-crate = {}\n", row("a")));
    let (code, out) = cycles(&t, &[]);
    assert_eq!(code, 1, "{out}");
    assert!(out.contains("FAIL dev-only cycle(s) (D6: dev edges count) (2 repositories: a, b)"), "{out}");
    assert!(out.contains("    a -> b -> a"), "{out}");
    assert!(out.contains("    b -> a [dev] a-crate (b/Cargo.toml:5)"), "{out}");
    let (code, out) = cycles(&t, &["--dev-warn"]);
    assert_eq!(code, 0, "{out}");
    assert!(out.contains("warning dev-only cycle(s) (--dev-warn)"), "{out}");

    t.write("allowed.toml", "[[edge]]\nfrom = \"b\"\nto = \"a\"\ndecision = \"D9\"\nreason = \"ruled\"\n");
    let (code, out) = cycles(&t, &[]);
    assert_eq!(code, 0, "{out}");
    assert!(out.ends_with("ok: no repository cycle beyond the allowlist\n"), "{out}");
    t.write("allowed.toml", "[[edge]]\nfrom = \"b\"\n");
    let out = house(&t.0, &["cycles", "--family-dir", &t.family(), "--allowlist", &t.0.join("allowed.toml").display().to_string()]);
    assert_eq!(out.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&out.stderr).contains("each [[edge]] needs from, to, decision and reason: {'from': 'b'}"));
}

#[test]
fn locks_come_from_the_note_then_disk_and_a_missing_one_is_named() {
    let t = Tree::new("locks");
    let lock_cycle = "version = 4\n\n[[package]]\nname = \"a-crate\"\nversion = \"0.1.0\"\ndependencies = [\"b-crate\"]\n\n[[package]]\nname = \"b-crate\"\nversion = \"0.1.0\"\nsource = \"git+https://github.com/merely-made/b?branch=main#1\"\ndependencies = [\"a-crate 0.1.0 (git+https://github.com/merely-made/a?branch=main#2)\"]\n\n[[package]]\nname = \"a-crate\"\nversion = \"0.1.0\"\nsource = \"git+https://github.com/merely-made/a?branch=main#2\"\n";
    t.manifest("a", &format!("[dependencies]\nb-crate = {}\n", row("b")));
    let a = t.0.join("family/a");
    git(&a, &["init", "-q"]);
    git(&a, &["add", "Cargo.toml"]);
    git(&a, &["commit", "-q", "-m", "a"]);
    t.write("family/a/Cargo.lock", lock_cycle);
    let rec = house(&a, &["resolved", "record"]);
    assert!(rec.status.success());
    std::fs::remove_file(a.join("Cargo.lock")).unwrap();
    t.manifest("b", "");
    t.write("family/b/Cargo.lock", "version = 4\n");
    t.manifest("c", "[workspace]\n");
    let (code, out) = cycles(&t, &[]);
    assert_eq!(code, 0, "{out}");
    assert!(out.starts_with("family repositories scanned: 3; lock roots read: 2; cross-repository manifest edges: 1\n"), "{out}");
    assert!(out.contains("\nno resolved versions recorded: c/Cargo.lock\n"), "{out}");
    assert!(out.contains("\nwarning resolved cycle inside a/Cargo.lock: a, b\n"), "{out}");
    let (code, _) = cycles(&t, &["--strict-locks"]);
    assert_eq!(code, 1);
    let (_, json) = cycles(&t, &["--json"]);
    assert!(json.contains("\"unresolved_roots\": [\n    \"c/Cargo.lock\"\n  ],"), "{json}");
}

#[test]
fn doc_audit_reports_both_findings() {
    let t = Tree::new("audit");
    t.write("repo/design_docs/a.md", "# a\n");
    t.write("repo/design_docs/b.md", "# b\n");
    let rec = "## `a.md`\n\n- disposition: `current`\n- status line: \"x\" — accurate: yes\n- claims checked: 0 — holds: 0, stale: 0, unverifiable: 0\n\n### Stale claims\n### Contradictions\n### Recommended action\n### Notes\n";
    t.write("repo/support/doc-audit/d2/batch_1.md", &format!("{rec}{}", rec.replace("a.md", "gone.md")));
    let out = house(&t.0, &["doc-audit", "--root", "repo"]);
    assert_eq!(out.status.code(), Some(1));
    let text = String::from_utf8(out.stdout).unwrap();
    assert_eq!(
        text,
        "D2 coverage: 1/2 active; 0 legacy + 2 supplemental (0 superseding legacy, 0 superseding earlier batches); 0 inactive legacy, 0 inactive supplemental\nRelocated receipts unavailable locally: 0. Coverage is not artifact verification.\nerror: active document lacks D2 record: b.md\nerror: supplemental record is not active: gone.md\n"
    );
}

fn commit(t: &Tree, repo: &str) {
    let dir = t.0.join("family").join(repo);
    git(&dir, &["init", "-q", "-b", "main"]);
    git(&dir, &["remote", "add", "origin", &format!("https://github.com/merely-made/{repo}.git")]);
    git(&dir, &["add", "-A"]);
    git(&dir, &["commit", "-q", "-m", "one"]);
    git(&dir, &["update-ref", "refs/remotes/origin/main", "HEAD"]);
}

fn pushed(t: &Tree, from: &Path) -> (i32, String) {
    let allow = t.0.join("allowed.toml").display().to_string();
    let out = house(from, &["cycles", "--pushed", "--allowlist", &allow]);
    (out.status.code().unwrap(), format!("{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr)))
}

#[test]
fn a_push_is_refused_only_for_a_cycle_through_its_own_repository() {
    let t = Tree::new("pushed");
    t.manifest("a", &format!("[dependencies]\nb-crate = {}\n", row("b")));
    t.manifest("b", "");
    t.manifest("c", &format!("[dependencies]\na-crate = {}\n", row("a")));
    for repo in ["a", "b", "c"] {
        commit(&t, repo);
    }
    let b = t.0.join("family/b");
    assert_eq!(pushed(&t, &b).0, 0, "no cycle yet");

    // An edit left in the working tree is not what gets pushed.
    t.manifest("b", &format!("[dependencies]\na-crate = {}\n", row("a")));
    assert_eq!(pushed(&t, &b).0, 0, "uncommitted");
    git(&b, &["commit", "-qam", "two"]);
    let (code, out) = pushed(&t, &b);
    assert_eq!(code, 1, "{out}");
    assert!(out.contains("a -> b") || out.contains("b -> a"), "{out}");

    // Until b is on main its neighbours see no cycle; after that, only c may still push.
    assert_eq!(pushed(&t, &t.0.join("family/a")).0, 0);
    git(&b, &["update-ref", "refs/remotes/origin/main", "HEAD"]);
    assert_eq!(pushed(&t, &t.0.join("family/a")).0, 1);
    let (code, out) = pushed(&t, &t.0.join("family/c"));
    assert_eq!(code, 0, "{out}");
    assert!(out.contains("none of this runs through c"), "{out}");
}

#[test]
fn a_worktree_elsewhere_finds_the_family_by_its_main_checkout() {
    let t = Tree::new("pushed-worktree");
    t.manifest("a", &format!("[dependencies]\nb-crate = {}\n", row("b")));
    t.manifest("b", &format!("[dependencies]\na-crate = {}\n", row("a")));
    commit(&t, "a");
    commit(&t, "b");
    let tree = t.0.join("elsewhere/b-lane");
    git(&t.0.join("family/b"), &["worktree", "add", "-q", "-b", "lane", &tree.display().to_string()]);
    assert_eq!(pushed(&t, &tree).0, 1);
}

#[test]
fn of_two_checkouts_of_a_sibling_the_later_fetched_main_is_read() {
    let t = Tree::new("pushed-twice");
    t.manifest("a", &format!("[dependencies]\nb-crate = {}\n", row("b")));
    t.manifest("b", "");
    commit(&t, "a");
    commit(&t, "b");
    let (b, old, new) = (t.0.join("family/b"), t.0.join("family/a"), t.0.join("family/z-again"));
    git(&t.0, &["clone", "-q", &old.display().to_string(), &new.display().to_string()]);
    git(&new, &["remote", "set-url", "origin", "https://github.com/merely-made/a.git"]);
    git(&new, &["update-ref", "refs/remotes/origin/main", "HEAD"]);

    t.manifest("b", &format!("[dependencies]\na-crate = {}\n", row("a")));
    git(&b, &["commit", "-qam", "two"]);
    assert_eq!(pushed(&t, &b).0, 1, "both hold the edge");

    // Whichever name sorts first, the newer main decides.
    for dir in [&new, &old] {
        std::fs::write(dir.join("Cargo.toml"), "[package]\nname = \"a-crate\"\nversion = \"0.1.0\"\n").unwrap();
        git(dir, &["add", "-A"]);
        let later = Command::new("git")
            .args(["-c", "user.name=t", "-c", "user.email=t@t", "commit", "-qm", "cut"])
            .env("GIT_COMMITTER_DATE", "2090-01-01T00:00:00Z")
            .current_dir(dir)
            .status()
            .unwrap();
        assert!(later.success());
        git(dir, &["update-ref", "refs/remotes/origin/main", "HEAD"]);
        let (code, out) = pushed(&t, &b);
        assert_eq!(code, 0, "{out}");
        git(dir, &["update-ref", "refs/remotes/origin/main", "HEAD~1"]);
        assert_eq!(pushed(&t, &b).0, 1);
    }
    assert_eq!(pushed(&t, &new).0, 0, "either checkout may push; its own HEAD is what counts");

    let out = house(&t.0, &["cycles", "--family-dir", &t.family()]);
    assert!(String::from_utf8_lossy(&out.stderr).contains("two checkouts of a"), "the full check still refuses");
}
