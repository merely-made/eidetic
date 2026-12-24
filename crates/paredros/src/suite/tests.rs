use std::process::Command;

use super::*;

const LISTED: &str = r#"
[[suite]]
name = "Small suite"
path = "small/tests"
upstream = "https://example.org/small"
commit = "1111111111111111111111111111111111111111"
date = "2026-12-24"
licence = "MIT"
run_by = ["genet"]

[[suite]]
name = "No licence"
path = "plain"
upstream = "https://example.org/plain"
commit = "2222222222222222222222222222222222222222"
date = "2026-12-24"
kept = "crates"

[[suite]]
name = "One file"
path = "one"
upstream = "https://example.org/one.rdf"
commit = "78981922613b2afb6025042ff6bd878ac1994e85"
date = "2009-10-27"
kept = "crates"
file = "one.rdf"
"#;

/// Code/repos/{genet,paredros}, Code/worktrees/lane and Code/crates.
struct Code(PathBuf);

impl Code {
    fn new(name: &str) -> Self {
        let root = env::temp_dir().join(format!("paredros-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        let code = Self(root);
        code.file("repos/genet/.git/worktrees/lane/HEAD", "");
        code.file("repos/genet/support/tool/Cargo.toml", "");
        let git_dir = code.path("repos/genet/.git/worktrees/lane");
        code.file(
            "worktrees/lane/.git",
            &format!("gitdir: {}\n", git_dir.display()),
        );
        code.file("worktrees/lane/support/tool/Cargo.toml", "");
        code
    }

    fn with_paredros(self) -> Self {
        self.file("repos/paredros/suites.toml", LISTED);
        self.file("repos/paredros/README.md", "one");
        self.file("repos/paredros/small/tests/a.html", "a");
        self.file("repos/paredros/small/tests/b/b.html", "b");
        let paredros = self.path("repos/paredros");
        git(&paredros, &["init", "-q"]).unwrap();
        self.commit("repos/paredros");
        self
    }

    fn commit(&self, repository: &str) {
        git(&self.path(repository), &["add", "-A"]).unwrap();
        let committed = Command::new("git")
            .arg("-C")
            .arg(self.path(repository))
            .args(["-c", "user.name=t", "-c", "user.email=t@example.org"])
            .args(["-c", "core.hooksPath=", "-c", "commit.gpgsign=false"])
            .args(["commit", "-q", "--allow-empty", "-m", "t"])
            .env_remove("GIT_DIR")
            .env_remove("GIT_WORK_TREE")
            .env_remove("GIT_INDEX_FILE")
            .status()
            .unwrap();
        assert!(committed.success());
    }

    fn path(&self, relative: &str) -> PathBuf {
        self.0.join(relative).components().collect()
    }

    fn file(&self, relative: &str, text: &str) {
        let path = self.path(relative);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }
}

impl Drop for Code {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn a_main_checkout_and_its_worktree_find_the_same_copy() {
    let code = Code::new("beside").with_paredros();
    for inside in [
        "repos/genet",
        "repos/genet/support/tool",
        "worktrees/lane/support/tool",
    ] {
        let suites = Suites::find(None, &code.path(inside)).unwrap();
        assert_eq!(suites.root(), code.path("repos/paredros"), "{inside}");
        let suite = suites.suite("small/tests").unwrap();
        assert_eq!(suite.folder(), code.path("repos/paredros/small/tests"));
        assert_eq!(suite.commit(), "1".repeat(40));
    }
}

#[test]
fn a_missing_copy_is_an_error_with_the_command_that_gets_it() {
    let code = Code::new("missing");
    let error = Suites::find(None, &code.path("worktrees/lane")).unwrap_err();
    let clone = format!(
        "git clone {REPOSITORY} \"{}\"",
        code.path("repos/paredros").display()
    );
    assert!(error.0.contains(&clone), "{error}");
    let error = Suites::find(None, &env::temp_dir().join("paredros-no-checkout")).unwrap_err();
    assert!(error.0.contains("not in a git checkout"), "{error}");
}

#[test]
fn a_missing_suite_is_an_error_with_the_command_that_gets_it() {
    let code = Code::new("sparse").with_paredros();
    fs::remove_dir_all(code.path("repos/paredros/small")).unwrap();
    let suites = Suites::find(None, &code.path("repos/genet")).unwrap();
    let error = suites.suite("small/tests").unwrap_err();
    assert!(
        error.0.contains("sparse-checkout add small/tests"),
        "{error}"
    );
    let error = suites.suite("plain").unwrap_err();
    assert!(
        error
            .0
            .contains("git clone -c core.autocrlf=false https://example.org/plain"),
        "{error}"
    );
    let error = suites.suite("other").unwrap_err();
    assert!(
        error
            .0
            .contains("has no other. It has small/tests, plain, one"),
        "{error}"
    );
}

#[test]
fn a_named_copy_wins_and_must_be_one() {
    let code = Code::new("named").with_paredros();
    let (named, inside) = (code.path("repos/paredros"), code.path("worktrees/lane"));
    let suites = Suites::find(Some(named.clone()), Path::new("nowhere")).unwrap();
    assert_eq!(suites.root(), named);
    code.file("elsewhere/deep/copy/suites.toml", LISTED);
    code.file("crates/plain/a.ttl", "a");
    let moved = Suites::find(Some(code.path("elsewhere/deep/copy")), &inside).unwrap();
    let plain = moved.suite("plain").unwrap();
    assert_eq!(plain.folder(), code.path("crates/plain"));
    let error = Suites::find(Some(code.path("worktrees")), &inside).unwrap_err();
    assert!(error.0.contains(DIR_VARIABLE), "{error}");
}

#[test]
fn a_suite_without_a_licence_is_a_plain_clone_at_the_listed_commit() {
    let code = Code::new("plain").with_paredros();
    code.file("crates/plain/a.ttl", "a");
    git(&code.path("crates/plain"), &["init", "-q"]).unwrap();
    code.commit("crates/plain");
    let suite = Suites::at(code.path("repos/paredros"))
        .unwrap()
        .suite("plain")
        .unwrap();
    assert_eq!(suite.folder(), code.path("crates/plain"));
    assert_eq!(suite.tree().unwrap().len(), 40);
    let error = suite.check("").unwrap_err();
    assert!(error.0.contains("suites.toml says 2222"), "{error}");
}

#[test]
fn a_suite_of_one_file_is_known_by_the_files_id() {
    let code = Code::new("file").with_paredros();
    let suites = Suites::at(code.path("repos/paredros")).unwrap();
    let missing = suites.suite("one").unwrap_err();
    assert!(
        missing.0.contains("one.rdf\" https://example.org/one.rdf"),
        "{missing}"
    );
    code.file("crates/one/one.rdf", "a\n");
    let suite = suites.suite("one").unwrap();
    suite.check("").unwrap();
    assert_eq!(suite.tree().unwrap(), suite.commit());
    code.file("crates/one/one.rdf", "b\n");
    assert!(suite.check("").is_err());
}

#[test]
fn the_tree_follows_the_suites_files_and_nothing_else() {
    let code = Code::new("tree").with_paredros();
    let suite = Suites::at(code.path("repos/paredros"))
        .unwrap()
        .suite("small/tests")
        .unwrap();
    let before = suite.tree().unwrap();
    code.file("repos/paredros/README.md", "two");
    code.commit("repos/paredros");
    assert_eq!(suite.tree().unwrap(), before);
    suite.check("").unwrap();

    code.file("repos/paredros/small/tests/b/b.html", "changed");
    code.file("repos/paredros/small/tests/b/c.html", "extra");
    suite.check_at(&"1".repeat(40), "a.html").unwrap();
    let other = suite.check_at(&"3".repeat(40), "a.html").unwrap_err();
    assert!(other.0.contains("not 3333"), "{other}");
    let gone = suite.check_at(&"1".repeat(40), "gone").unwrap_err();
    assert!(gone.0.contains("has no gone"), "{gone}");
    let error = suite.check("b").unwrap_err();
    assert!(error.0.starts_with("2 files differ"), "{error}");
    assert_eq!(suite.tree().unwrap(), before);
    code.commit("repos/paredros");
    assert_ne!(suite.tree().unwrap(), before);
}
