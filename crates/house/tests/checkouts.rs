use std::fs::File;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::time::{Duration, SystemTime};

const HOUR: Duration = Duration::from_secs(3600);

struct Tree(PathBuf);

impl Tree {
    fn new(name: &str) -> Tree {
        let dir = std::env::temp_dir().join(format!("house-checkouts-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        Tree(dir)
    }

    fn copy(&self, repo: &str, rev: &str, hours: u64) -> PathBuf {
        let dir = self.0.join("git").join("checkouts").join(repo).join(rev);
        std::fs::create_dir_all(dir.join(".git/objects/pack")).unwrap();
        let pack = dir.join(".git/objects/pack/pack-1.pack");
        std::fs::write(&pack, b"pack").unwrap();
        let mut perms = std::fs::metadata(&pack).unwrap().permissions();
        perms.set_readonly(true);
        std::fs::set_permissions(&pack, perms).unwrap();
        std::fs::write(dir.join("Cargo.toml"), b"").unwrap();
        std::fs::write(dir.join(".cargo-ok"), b"{\"v\":1}").unwrap();
        written(&dir, SystemTime::now() - HOUR * u32::try_from(hours).unwrap());
        dir
    }
}

impl Drop for Tree {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn written(path: &Path, when: SystemTime) {
    #[cfg(windows)]
    let file = {
        use std::os::windows::fs::OpenOptionsExt;
        std::fs::OpenOptions::new().access_mode(0x100).custom_flags(0x0200_0000).open(path).unwrap()
    };
    #[cfg(not(windows))]
    let file = File::open(path).unwrap();
    File::set_modified(&file, when).unwrap();
}

fn house(home: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_house")).args(args).env("CARGO_HOME", home).output().unwrap()
}

fn record(t: &Tree) -> Output {
    Command::new(env!("CARGO_BIN_EXE_house"))
        .args(["resolved", "record"])
        .env("GIT_DIR", t.0.join("no-such-git"))
        .env("CARGO_HOME", &t.0)
        .env_remove("CARGO_BUILD_BUILD_DIR")
        .current_dir(&t.0)
        .output()
        .unwrap()
}

fn finished(t: &Tree) -> String {
    for _ in 0..300 {
        let report = std::fs::read_to_string(t.0.join(".house-checkouts-pruned.log")).unwrap_or_default();
        if report.ends_with('\n') {
            return report;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    panic!("the background prune wrote no report in 30 seconds");
}

fn text(b: &[u8]) -> String {
    String::from_utf8_lossy(b).into_owned()
}

fn populate(t: &Tree) -> (Vec<PathBuf>, Vec<PathBuf>) {
    let gone = vec![t.copy("alpha-1111", "a3", 60), t.copy("alpha-1111", "a5", 50), t.copy("alpha-1111", "a6", 500)];
    let kept = vec![
        t.copy("alpha-1111", "a1", 1),
        t.copy("alpha-1111", "a2", 2),
        t.copy("alpha-1111", "a4", 47),
        t.copy("beta-2222", "b1", 100),
        t.copy("beta-2222", "b2", 200),
        t.copy("gamma-3333", "g1", 1),
        t.copy("gamma-3333", "g2", 10),
        t.copy("gamma-3333", "g3", 20),
        t.copy("gamma-3333", "g4", 30),
    ];
    (gone, kept)
}

#[test]
fn a_prune_takes_exactly_the_copies_d19_names() {
    let t = Tree::new("prune");
    let (gone, kept) = populate(&t);

    let dry = house(&t.0, &["checkouts", "prune", "--cargo-home", t.0.to_str().unwrap(), "--dry-run"]);
    assert!(dry.status.success(), "{}", text(&dry.stderr));
    let mut listed: Vec<String> = text(&dry.stdout).lines().map(str::to_string).collect();
    listed.sort();
    let mut expected: Vec<String> = gone.iter().map(|p| p.display().to_string()).collect();
    expected.sort();
    assert_eq!(listed, expected);
    assert!(text(&dry.stderr).contains("would delete 3 of 12 git checkouts in 3 repositories"), "{}", text(&dry.stderr));
    assert!(gone.iter().all(|p| p.exists()), "a dry run deletes nothing");

    let real = house(&t.0, &["checkouts", "prune"]);
    assert!(real.status.success(), "{}", text(&real.stderr));
    assert!(text(&real.stderr).contains("deleted 3 of 12 git checkouts in 3 repositories"), "{}", text(&real.stderr));
    for p in &gone {
        assert!(!p.exists(), "{} should be gone", p.display());
    }
    for p in &kept {
        assert!(p.join(".cargo-ok").exists(), "{} should stay", p.display());
    }
    let again = house(&t.0, &["checkouts", "prune"]);
    assert!(text(&again.stderr).contains("deleted 0 of 9"), "{}", text(&again.stderr));
    assert_eq!(house(&t.0, &["checkouts"]).status.code(), Some(2));
    assert_eq!(house(&t.0, &["checkouts", "prune", "--bogus"]).status.code(), Some(2));
}

#[test]
fn record_prunes_once_a_day_by_its_stamp() {
    let t = Tree::new("daily");
    let old = t.copy("alpha-1111", "a9", 90);
    for (rev, hours) in [("a1", 1), ("a2", 2), ("a3", 3)] {
        t.copy("alpha-1111", rev, hours);
    }
    let stamp = t.0.join(".house-checkouts-pruned");

    std::fs::write(&stamp, b"").unwrap();
    let skipped = record(&t);
    assert!(skipped.status.success() && skipped.stderr.is_empty(), "{}", text(&skipped.stderr));
    assert!(old.exists(), "a fresh stamp prunes nothing");

    written(&stamp, SystemTime::now() - 25 * HOUR);
    let pruned = record(&t);
    assert!(pruned.status.success(), "{}", text(&pruned.stderr));
    assert!(text(&pruned.stderr).contains("daily prune started"), "{}", text(&pruned.stderr));
    let report = finished(&t);
    assert!(report.contains("deleted 1 of 4"), "{report}");
    assert!(!old.exists());
    let age = SystemTime::now().duration_since(std::fs::metadata(&stamp).unwrap().modified().unwrap()).unwrap();
    assert!(age < HOUR, "the stamp was rewritten");

    let waiting = t.copy("alpha-1111", "a8", 90);
    t.copy("alpha-1111", "a0", 0);
    let next = record(&t);
    assert!(next.status.success() && next.stderr.is_empty(), "{}", text(&next.stderr));
    assert!(waiting.exists());
}

#[test]
fn a_prune_error_never_fails_the_hook() {
    let t = Tree::new("error");
    t.copy("alpha-1111", "a1", 1);
    std::fs::create_dir_all(t.0.join(".house-checkouts-pruned").join("x")).unwrap();
    written(&t.0.join(".house-checkouts-pruned"), SystemTime::now() - 100 * HOUR);
    let out = record(&t);
    assert!(out.status.success(), "{}", text(&out.stderr));
    assert!(text(&out.stderr).contains("checkout prune skipped"), "{}", text(&out.stderr));
}
