use std::path::{Path, PathBuf};
use std::process::{Command, Output};

const INHERITS: &str = "\n[lints]\nworkspace = true\n";

struct Tree(PathBuf);

impl Tree {
    fn new(name: &str) -> Tree {
        let dir = std::env::temp_dir().join(format!("house-lints-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let t = Tree(dir);
        t.write("Cargo.toml", &format!("[workspace]\nmembers = [\"a\", \"b\"]\nresolver = \"2\"\n\n{}", baseline()));
        t.member("a", INHERITS);
        t.member("b", INHERITS);
        t
    }

    fn write(&self, path: &str, text: &str) {
        let full = self.0.join(path);
        std::fs::create_dir_all(full.parent().unwrap()).unwrap();
        std::fs::write(full, text).unwrap();
    }

    fn member(&self, dir: &str, lints: &str) {
        self.write(&format!("{dir}/Cargo.toml"), &format!("[package]\nname = \"{dir}\"\nversion = \"0.1.0\"\nedition = \"2024\"\n{lints}"));
        self.write(&format!("{dir}/src/lib.rs"), "");
    }

    fn check(&self, more: &[&str]) -> (Option<i32>, String) {
        answer(&house(&self.0, &[&["lints", "--check"], more].concat()))
    }
}

impl Drop for Tree {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn house(dir: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_house")).args(args).current_dir(dir).output().unwrap()
}

fn answer(o: &Output) -> (Option<i32>, String) {
    (o.status.code(), String::from_utf8_lossy(&o.stderr).into_owned())
}

fn baseline() -> String {
    let out = house(Path::new("."), &["lints"]);
    assert!(out.status.success());
    String::from_utf8(out.stdout).unwrap()
}

fn passes((code, said): (Option<i32>, String)) {
    assert_eq!((code, said.as_str()), (Some(0), ""));
}

fn fails((code, said): (Option<i32>, String), want: &str) {
    assert_eq!(code, Some(1), "{said}");
    assert!(said.contains(want), "{said}");
    assert_eq!(said.lines().count(), 1, "{said}");
}

#[test]
fn a_member_that_stops_inheriting_fails_until_it_is_excepted() {
    let t = Tree::new("member");
    passes(t.check(&[]));

    t.member("b", "");
    fails(t.check(&[]), "Cargo.toml: member b does not inherit the workspace lints");
    t.member("b", "\n[lints.clippy]\nall = \"warn\"\n");
    fails(t.check(&[]), "member b does not inherit");

    t.write("lints.toml", "[[exception]]\nmember = \"b\"\nreason = \"generated bindings\"\n");
    passes(t.check(&[]));
    t.member("b", INHERITS);
    fails(t.check(&[]), "stale exception for member b: it inherits");
    t.write("lints.toml", "[[exception]]\nmember = \"gone\"\nreason = \"generated bindings\"\n");
    fails(t.check(&[]), "stale exception for member gone: the workspace has no such member");
}

#[test]
fn a_lint_left_out_or_allowed_fails_until_it_is_excepted() {
    let t = Tree::new("lint");
    let whole = std::fs::read_to_string(t.0.join("Cargo.toml")).unwrap();
    let with = |line: &str| t.write("Cargo.toml", &whole.replace("todo = \"warn\"\n", line));

    with("");
    fails(t.check(&[]), "[workspace.lints] leaves out or allows clippy::todo\n");
    with("todo = \"allow\"\n");
    fails(t.check(&[]), "allows clippy::todo\n");
    with("todo = { level = \"allow\", priority = 1 }\n");
    fails(t.check(&[]), "allows clippy::todo\n");
    with("todo = { level = \"deny\", priority = 1 }\n");
    passes(t.check(&[]));

    with("");
    t.write("lints.toml", "[[exception]]\nlint = \"clippy::todo\"\nreason = \"upstream stubs\"\n");
    passes(t.check(&[]));
    with("todo = \"warn\"\n");
    fails(t.check(&[]), "stale exception for clippy::todo: the workspace sets it");
    t.write("lints.toml", "[[exception]]\nlint = \"clippy::pedantic\"\nreason = \"r\"\n");
    fails(t.check(&[]), "exception for clippy::pedantic: the baseline has no such lint");
}

#[test]
fn an_exception_needs_one_subject_and_a_reason() {
    let t = Tree::new("exception");
    for (text, want) in [
        ("[[exception]]\nmember = \"b\"\nreason = \" \"\n", "the exception for member b has no reason"),
        ("[[exception]]\nmember = \"b\"\n", "missing field `reason`"),
        ("[[exception]]\nreason = \"r\"\n", "one `lint` or one `member`"),
        ("[[exception]]\nlint = \"unsafe_code\"\nmember = \"b\"\nreason = \"r\"\n", "one `lint` or one `member`"),
        ("[[exception]]\nmember = \"b\"\nreason = \"r\"\n[[exception]]\nmember = \"b\"\nreason = \"s\"\n", "listed twice"),
        ("[[exeption]]\nmember = \"b\"\nreason = \"r\"\n", "unknown field"),
    ] {
        t.write("lints.toml", text);
        let (code, said) = t.check(&[]);
        assert_eq!(code, Some(2), "{said}");
        assert!(said.contains(want), "{said}");
    }
}

#[test]
fn a_nested_workspace_is_checked_when_it_is_named() {
    let t = Tree::new("nested");
    let root = std::fs::read_to_string(t.0.join("Cargo.toml")).unwrap();
    t.write("Cargo.toml", &root.replace("resolver", "exclude = [\"tool\"]\nresolver"));
    t.member("tool", "\n[workspace]\n");
    passes(t.check(&[]));

    let (code, said) = t.check(&["--manifest", "Cargo.toml", "--manifest", "tool/Cargo.toml"]);
    assert_eq!(code, Some(1));
    assert!(said.contains("tool/Cargo.toml: [workspace.lints] leaves out or allows clippy::all, "), "{said}");
    assert!(said.contains("tool/Cargo.toml: member . does not inherit"), "{said}");
    t.member("tool", &format!("{INHERITS}\n[workspace]\n\n{}", baseline()));
    passes(t.check(&["--manifest", "tool/Cargo.toml"]));

    let (code, said) = t.check(&["--manifest", "a/Cargo.toml"]);
    assert_eq!(code, Some(2));
    assert!(said.contains("name that manifest"), "{said}");
    assert_eq!(answer(&house(&t.0, &["lints", "--manifest", "Cargo.toml"])).0, Some(2));
}

#[test]
fn the_adopted_eidetic_workspaces_hold_the_baseline() {
    let args = ["lints", "--check", "--manifest", "../../Cargo.toml", "--manifest", "Cargo.toml", "--manifest", "../line-ceiling/Cargo.toml"];
    passes(answer(&house(Path::new(env!("CARGO_MANIFEST_DIR")), &args)));
}
