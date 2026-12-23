pub mod discover;
pub mod graph;
pub mod judge;
pub mod locks;
pub mod pushed;
pub mod report;
pub mod scan;
pub mod tree;

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use crate::args::Options;

const USAGE: &str = "usage: house cycles [--family-dir DIR] [--remote | --pushed] [--repo NAME]... [--allowlist PATH] [--dev-warn] [--strict-locks] [--verbose] [--json]";
const FLAGS: [&str; 6] = ["remote", "pushed", "dev-warn", "strict-locks", "verbose", "json"];
const VALUED: [&str; 3] = ["family-dir", "repo", "allowlist"];

pub fn run(args: &[String]) -> ExitCode {
    let opts = match Options::parse(args, &FLAGS, &VALUED) {
        Ok(o) => o,
        Err(e) => {
            eprintln!("{USAGE}\nhouse cycles: error: {e}");
            return ExitCode::from(2);
        }
    };
    if opts.flag("pushed") {
        return pushed(&opts);
    }
    let base = crate::resolved::toplevel().or_else(|| std::env::current_dir().ok()).unwrap_or_default();
    let allowlist_path =
        opts.value("allowlist").map_or_else(|| base.join("support/family-cycles/allowed.toml"), PathBuf::from);
    let allowlist = match judge::load_allowlist(&allowlist_path) {
        Ok(a) => a,
        Err(e) => return fail(&e),
    };
    let only: BTreeSet<String> = opts.all("repo").iter().cloned().collect();
    let mut temp = None;
    let repos = if opts.flag("remote") {
        let dir = std::env::temp_dir().join(format!("family-cycles-{}-{}", std::process::id(), nanos()));
        if let Err(e) = std::fs::create_dir_all(&dir) {
            return fail(&format!("{}: {e}", dir.display()));
        }
        temp = Some(dir.clone());
        match discover::remote(&dir, &only) {
            Ok(r) => r,
            Err(e) => {
                let _ = std::fs::remove_dir_all(&dir);
                return fail(&e);
            }
        }
    } else {
        let given = opts.value("family-dir").map(PathBuf::from);
        let family = given.unwrap_or_else(|| base.parent().map(Path::to_path_buf).unwrap_or_default());
        let family = std::path::absolute(&family).unwrap_or(family);
        let mut repos = match discover::local(&family) {
            Ok(r) => r,
            Err(e) => return fail(&e),
        };
        if !only.is_empty() {
            repos.retain(|n, _| only.contains(n));
        }
        if repos.is_empty() {
            eprintln!("no family checkouts under {}; skipping the family-wide scope", crate::text::py_path(&family));
            return ExitCode::SUCCESS;
        }
        repos
    };
    let heads: BTreeMap<String, Option<String>> = repos.iter().map(|(n, p)| (n.clone(), discover::head(p))).collect();
    let mut findings = analyse(&repos, &allowlist, opts.flag("dev-warn"));
    findings.strict_locks = opts.flag("strict-locks");
    if opts.flag("json") {
        println!("{}", report::json(&findings));
    } else {
        println!("{}", report::text(&findings, &heads, opts.flag("verbose")));
    }
    if let Some(dir) = temp {
        let _ = std::fs::remove_dir_all(dir);
    }
    ExitCode::from(report::exit_code(&findings))
}

/// `--pushed`: fails only for a cycle through this repository; any other is a warning here.
fn pushed(opts: &Options) -> ExitCode {
    if opts.flag("remote") || opts.flag("strict-locks") || !opts.all("repo").is_empty() {
        eprintln!("{USAGE}\nhouse cycles: error: --pushed takes no --remote, --strict-locks or --repo");
        return ExitCode::from(2);
    }
    let Some(top) = crate::resolved::toplevel() else { return fail("house cycles --pushed: not in a git repository") };
    let Some(own) = discover::identify(&top) else {
        println!("not a family repository; skipping");
        return ExitCode::SUCCESS;
    };
    let family = opts.value("family-dir").map(PathBuf::from).or_else(|| discover::family_of(&top)).unwrap_or_default();
    let family = std::path::absolute(&family).unwrap_or(family);
    let mut repos = match discover::latest(&family) {
        Ok(r) => r,
        Err(e) => return fail(&e),
    };
    // Mere holds the family's one allowlist.
    let allowlist_path = opts.value("allowlist").map(PathBuf::from).or_else(|| {
        let mere = if own == "mere" { Some(&top) } else { repos.get("mere") };
        mere.map(|m| m.join("support/family-cycles/allowed.toml"))
    });
    let allowlist = match judge::load_allowlist(&allowlist_path.unwrap_or_default()) {
        Ok(a) => a,
        Err(e) => return fail(&e),
    };
    repos.insert(own.clone(), top);
    let findings = match pushed::analyse(&repos, &own, &allowlist, opts.flag("dev-warn")) {
        Ok(f) => f,
        Err(e) => return fail(&e),
    };
    if opts.flag("json") {
        println!("{}", report::json(&findings));
    } else {
        println!("{}", report::text(&findings, &BTreeMap::new(), opts.flag("verbose")));
    }
    if pushed::runs_through(&findings, &own) {
        eprintln!("house cycles: siblings are judged as last fetched; if one has moved, `git fetch` it and push again");
        return ExitCode::FAILURE;
    }
    if report::exit_code(&findings) != 0 {
        eprintln!("house cycles: none of this runs through {own}, so its push may go on");
    }
    ExitCode::SUCCESS
}

fn fail(message: &str) -> ExitCode {
    eprintln!("{message}");
    ExitCode::FAILURE
}

fn nanos() -> u128 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_nanos())
}

pub fn analyse(repos: &BTreeMap<String, PathBuf>, allowlist: &judge::Allowlist, dev_warn: bool) -> judge::Findings {
    let mut walked = BTreeMap::new();
    let mut scanned = BTreeMap::new();
    for (name, path) in repos {
        let w = scan::walk(path);
        scanned.insert(name.clone(), scan::manifests(path, &w));
        walked.insert(name.clone(), w);
    }
    let roots = scan::Roots::new(&scanned);
    let (mut edges, mut lock_graphs, mut unresolved) = (Vec::new(), BTreeMap::new(), Vec::new());
    for (name, path) in repos {
        edges.extend(scan::manifest_edges(name, &scanned[name], &roots));
        let expected = locks::expected(&scanned[name], &roots, name);
        let found = locks::choose(locks::head_note(path).as_deref(), locks::on_disk(path, &walked[name]), &expected);
        for (rel, text, source) in found.locks {
            let shown = match source {
                locks::Source::Disk => crate::text::py_path(&scan::on_disk(path, &rel)),
                locks::Source::Note => format!("{name}/{rel} (refs/notes/{} on HEAD)", crate::resolved::REF),
            };
            if let Some(found) = locks::lock_edges(name, &shown, &text, &roots) {
                lock_graphs.insert(format!("{name}/{rel}"), found);
            }
        }
        unresolved.extend(found.missing.into_iter().map(|m| format!("{name}/{m}")));
    }
    let mut findings = judge::judge(repos.keys().cloned().collect(), edges, &lock_graphs, allowlist, dev_warn);
    findings.unresolved = unresolved;
    findings
}
