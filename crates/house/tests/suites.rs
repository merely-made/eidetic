use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

/// Code/repos/{app,paredros}, Code/crates/plain and two upstream repositories.
struct Code(PathBuf);

impl Code {
    fn new(name: &str) -> Code {
        let root = std::env::temp_dir().join(format!("house-suites-test-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        let code = Code(root);
        code.file("up/small/LICENSE", "MIT");
        code.file("up/small/tests/a.html", "a\r\n");
        code.file("up/small/tests/old.html", "old");
        code.file("up/small/site/index.html", "left out");
        let small = code.commit("up/small");
        code.file("up/plain/x.ttl", "x");
        let plain = code.commit("up/plain");
        git(&code.0, &["clone", "-q", &code.path("up/plain"), &code.path("crates/plain")]);

        code.file("repos/app/README.md", "");
        code.commit("repos/app");
        code.file("repos/paredros/small/LICENSE", "MIT");
        code.file("repos/paredros/small/tests/a.html", "a\r\n");
        code.file("repos/paredros/small/tests/old.html", "old");
        code.file("repos/paredros/made/files.txt", "none");
        code.file("repos/paredros/other/file", "other");
        code.file("repos/paredros/tools/finish.py", FINISH);
        code.file("repos/paredros/tools/make.py", MAKE);
        code.file(
            "repos/paredros/suites.toml",
            &LIST
                .replace("UP", &code.path("up").replace('\\', "/"))
                .replace("SMALL", &small)
                .replace("PLAIN", &plain),
        );
        code.commit("repos/paredros");
        code
    }

    /// Changes both upstream repositories and gives the new commits.
    fn move_upstream(&self) -> (String, String) {
        self.file("up/small/tests/a.html", "a2\r\n");
        self.file("up/small/tests/deep/new.html", "new");
        fs::remove_file(self.0.join("up/small/tests/old.html")).unwrap();
        self.file("up/plain/x.ttl", "x2");
        (self.commit("up/small"), self.commit("up/plain"))
    }

    fn path(&self, relative: &str) -> String {
        self.0.join(relative).components().collect::<PathBuf>().display().to_string()
    }

    fn file(&self, relative: &str, text: &str) {
        let path = self.0.join(relative);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }

    fn read(&self, relative: &str) -> String {
        fs::read_to_string(self.0.join(relative)).unwrap()
    }

    fn commit(&self, repository: &str) -> String {
        let dir = self.0.join(repository);
        if !dir.join(".git").exists() {
            git(&dir, &["init", "-q"]);
            for (key, value) in [
                ("user.name", "t"),
                ("user.email", "t@example.org"),
                ("commit.gpgsign", "false"),
                ("core.autocrlf", "false"),
                ("core.hooksPath", ""),
                ("uploadpack.allowAnySHA1InWant", "true"),
            ] {
                git(&dir, &["config", key, value]);
            }
        }
        git(&dir, &["add", "-A"]);
        git(&dir, &["commit", "-q", "-m", "t"]);
        git(&dir, &["rev-parse", "HEAD"])
    }

    fn house(&self, args: &[&str]) -> (bool, String, String) {
        let mut command = Command::new(env!("CARGO_BIN_EXE_house"));
        command.arg("suites").args(args).current_dir(self.0.join("repos/app")).env_remove("PAREDROS_DIR");
        let Output { status, stdout, stderr } = command.output().unwrap();
        let text = |bytes: Vec<u8>| String::from_utf8(bytes).unwrap().trim().to_owned();
        (status.success(), text(stdout), text(stderr))
    }
}

impl Drop for Code {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

const LIST: &str = r#"# The list.
[[suite]]
name = "Small"
path = "small"
upstream = "UP/small"
commit = "SMALL"
date = "2020-01-01"
licence_file = "small/LICENSE"
only = ["LICENSE", "tests"]
finish = "tools/finish.py"

[[suite]]
name = "Made"
path = "made"
upstream = "UP/small"
commit = "SMALL"
date = "2020-01-01"
make = "tools/make.py"

[[suite]]
name = "Plain"
path = "plain"
upstream = "UP/plain"
commit = "PLAIN"
date = "2020-01-01"
kept = "crates"

[[suite]]
name = "Other"
path = "other"
upstream = "UP/gone"
commit = "0"
date = "2020-01-01"
held = "it comes from nowhere"
"#;

const FINISH: &str = "import sys
open('finished.txt', 'w').write(sys.argv[1])
";
const MAKE: &str = "import os, sys
source, folder, commit = sys.argv[1:]
open(os.path.join(folder, 'files.txt'), 'w').write(' '.join(sorted(os.listdir(os.path.join(source, 'tests')))))
";

fn git(dir: &Path, args: &[&str]) -> String {
    let mut command = Command::new("git");
    for variable in ["GIT_DIR", "GIT_WORK_TREE", "GIT_INDEX_FILE", "GIT_PREFIX"] {
        command.env_remove(variable);
    }
    let out = command.arg("-C").arg(dir).args(args).output().unwrap();
    assert!(out.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&out.stderr));
    String::from_utf8(out.stdout).unwrap().trim().to_owned()
}

#[test]
fn a_script_gets_the_folder_and_what_to_record() {
    let code = Code::new("state");
    let (ok, folder, _) = code.house(&["path", "small"]);
    assert!(ok);
    assert_eq!(folder, code.path("repos/paredros/small"));
    let (_, state, _) = code.house(&["state", "small", "--within", "tests"]);
    let state: serde_json::Value = serde_json::from_str(&state).unwrap();
    assert_eq!(state["folder"], folder.as_str());
    assert_eq!(state["tree"], git(Path::new(&code.path("repos/paredros")), &["rev-parse", "HEAD:small"]));
    assert!(code.house(&["list"]).1.lines().count() == 4);

    code.file("repos/paredros/small/tests/a.html", "edited");
    for args in [&["state", "small"][..], &["check"], &["refresh"]] {
        let (ok, out, err) = code.house(args);
        assert!(!ok && err.contains("a.html"), "{args:?}: {out} {err}");
    }
    let (ok, _, err) = code.house(&["path", "gone"]);
    assert!(!ok && err.contains("has no gone. It has small, made, plain, other"), "{err}");
}

#[test]
fn a_refresh_makes_one_commit_for_each_suite() {
    let code = Code::new("refresh");
    let paredros = code.0.join("repos/paredros");
    let before: usize = git(&paredros, &["rev-list", "--count", "HEAD"]).parse().unwrap();
    let (small, plain) = code.move_upstream();
    let (ok, out, err) = code.house(&["refresh"]);
    assert!(ok, "{err}");
    assert!(out.contains("other: held, it comes from nowhere"), "{out}");

    assert_eq!(code.read("repos/paredros/small/tests/a.html"), "a2\r\n");
    assert_eq!(code.read("repos/paredros/small/tests/deep/new.html"), "new");
    assert!(!paredros.join("small/tests/old.html").exists());
    assert!(!paredros.join("small/site").exists());
    assert_eq!(code.read("repos/paredros/finished.txt"), small);
    assert_eq!(code.read("repos/paredros/made/files.txt"), "a.html deep");
    assert_eq!(code.read("crates/plain/x.ttl"), "x2");
    let list = code.read("repos/paredros/suites.toml");
    assert_eq!((list.matches(&small).count(), list.matches(&plain).count()), (2, 1));

    let after: usize = git(&paredros, &["rev-list", "--count", "HEAD"]).parse().unwrap();
    assert_eq!(after, before + 3);
    assert_eq!(git(&paredros, &["status", "--porcelain"]), "");
    assert!(!paredros.join(".git/shallow").exists());
    let same = git(&code.0.join("up/small"), &["rev-parse", "HEAD:tests"]);
    assert_eq!(git(&paredros, &["rev-parse", "HEAD:small/tests"]), same);
    assert!(code.house(&["check"]).0);

    let (ok, out, _) = code.house(&["refresh", "small"]);
    assert!(ok && out.contains("already at"), "{out}");
}

#[test]
fn a_named_commit_and_a_changed_licence() {
    let code = Code::new("licence");
    let first = git(&code.0.join("up/small"), &["rev-parse", "HEAD"]);
    code.file("up/small/LICENSE", "All rights reserved");
    let second = code.commit("up/small");
    code.move_upstream();
    let (ok, out, err) = code.house(&["refresh", "small", "--to", &second]);
    assert!(ok && out.contains("small/LICENSE changed: read it"), "{out} {err}");
    assert_eq!(code.read("repos/paredros/small/tests/old.html"), "old");
    assert!(code.house(&["refresh", "small", "--to", &first]).0);
    assert_eq!(code.read("repos/paredros/small/LICENSE"), "MIT");
    assert!(!code.house(&["refresh", "--to", &first]).0);
}

#[test]
fn a_failed_script_commits_nothing() {
    let code = Code::new("failed");
    code.file("repos/paredros/tools/finish.py", "raise SystemExit(3)");
    let head = code.commit("repos/paredros");
    code.move_upstream();
    let (ok, _, err) = code.house(&["refresh", "small"]);
    assert!(!ok && err.contains("tools/finish.py failed") && err.contains("git reset --hard"), "{err}");
    assert_eq!(git(&code.0.join("repos/paredros"), &["rev-parse", "HEAD"]), head);
}
