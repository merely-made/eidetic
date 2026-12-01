// Copyright 2026 Mark Alan Boykin
// SPDX-License-Identifier: MPL-2.0

use super::*;

const CRATES_IO: &str = "registry+https://github.com/rust-lang/crates.io-index";
const GRAPHSHELL: &str = "git+https://github.com/merely-made/graphshell.git?branch=main#0123abc";
const FORK: &str = "git+https://github.com/mark-ik/oxigraph?branch=mark-ik/0.5#4567def";

/// `cargo tree --prefix depth --format {p}` output: packages as (name,
/// version, source in metadata's spelling), and (holder index, held index)
/// edges; a package nobody holds is a root.
fn tree_of(packages: &[(&str, &str, Option<&str>)], edges: &[(usize, usize)]) -> String {
    fn line(out: &mut String, depth: usize, (name, version, source): (&str, &str, Option<&str>)) {
        let group = match source {
            None => format!(r" (C:\work\{name})"),
            Some(CRATES_IO) => String::new(),
            Some(git) => format!(" ({})", git.trim_start_matches("git+")),
        };
        out.push_str(&format!("{depth}{name} v{version}{group}\n"));
    }
    fn walk(out: &mut String, at: usize, depth: usize, packages: &[(&str, &str, Option<&str>)], edges: &[(usize, usize)]) {
        line(out, depth, packages[at]);
        for (_, to) in edges.iter().filter(|(from, _)| *from == at) {
            walk(out, *to, depth + 1, packages, edges);
        }
    }
    let mut out = String::new();
    for root in (0..packages.len()).filter(|i| !edges.iter().any(|(_, to)| to == i)) {
        walk(&mut out, root, 0, packages, edges);
    }
    out
}

fn findings(list: &List, repo: &str, packages: &[(&str, &str, Option<&str>)], edges: &[(usize, usize)]) -> (Vec<Finding>, BTreeSet<usize>) {
    check(list, repo, ".", &graph(&tree_of(packages, edges)).unwrap())
}

fn granting(repo: &str, krate: &str, version: &str) -> List {
    let mut list = List::shipped();
    list.grants.clear();
    list.grants.push(Grant { repo: repo.into(), krate: krate.into(), version: version.into(), workspaces: vec![".".into()] });
    list
}

#[test]
fn the_shipped_list_reads_and_its_rows_match_by_name_or_prefix() {
    let list = List::shipped();
    assert!(list.grants.iter().all(|g| !g.repo.is_empty()));
    // A grant names a set crate, or a crate that fails as family (a path or
    // family git copy beside another source), such as freetype-sys's patch.
    const FAMILY_GRANTS: [&str; 1] = ["freetype-sys"];
    for g in &list.grants {
        assert!(list.group_of(&g.krate).is_some() || FAMILY_GRANTS.contains(&g.krate.as_str()), "a grant names a set crate: {}", g.krate);
    }
    assert_eq!(list.group_of("wgpu-core"), Some("wgpu and naga"));
    assert_eq!(list.group_of("naga"), Some("wgpu and naga"));
    assert_eq!(list.group_of("stylo_dom"), Some("taffy and stylo"));
    assert_eq!(list.group_of("oxrdf"), Some("the ox crates"));
    assert_eq!(list.group_of("uuid"), Some("identifiers"));
    for outside in ["oxc_ast", "oxipng", "uuid-simd", "hashbrown", "winitx"] {
        assert_eq!(list.group_of(outside), None, "{outside}");
    }
    assert!(list.family_source(None));
    assert!(list.family_source(Some(GRAPHSHELL)));
    assert!(!list.family_source(Some(FORK)));
    assert!(!list.family_source(Some(CRATES_IO)));
}

#[test]
fn a_second_version_of_a_set_crate_fails_and_names_its_holders() {
    let packages = [("app", "0.1.0", None), ("wgpu", "27.0.1", Some(CRATES_IO)), ("wgpu", "30.0.0", Some(CRATES_IO)), ("old-ui", "1.0.0", Some(CRATES_IO))];
    let (found, used) = findings(&List::shipped(), "app", &packages, &[(0, 2), (0, 3), (3, 1)]);
    assert!(used.is_empty());
    assert_eq!(found.len(), 1);
    assert_eq!((found[0].name.as_str(), found[0].group.as_str(), found[0].kind), ("wgpu", "wgpu and naga", Kind::Versions));
    let text = report("Cargo.toml", &found[0]);
    assert!(text.contains("wgpu (wgpu and naga) has 2 versions"), "{text}");
    assert!(text.contains("27.0.1 from crates.io, held by old-ui 1.0.0"), "{text}");
    assert!(text.contains("30.0.0 from crates.io, held by app 0.1.0"), "{text}");
}

#[test]
fn a_family_crate_from_two_sources_at_one_version_fails() {
    let packages = [("app", "0.1.0", None), ("light-file-dialog", "3.21.3", Some(CRATES_IO)), ("light-file-dialog", "3.21.3", Some(GRAPHSHELL))];
    let (found, _) = findings(&List::shipped(), "app", &packages, &[(0, 1), (0, 2)]);
    assert_eq!(found.len(), 1);
    assert_eq!((found[0].group.as_str(), found[0].kind), (FAMILY, Kind::Sources));
    assert!(report("Cargo.toml", &found[0]).contains("from git merely-made/graphshell.git?branch=main"));
}

#[test]
fn a_path_copy_beside_a_registry_copy_is_family_and_two_refs_are_two_sources() {
    let patched = [("regress", "0.11.1", None), ("regress", "0.11.1", Some(CRATES_IO))];
    assert_eq!(findings(&List::shipped(), "genet", &patched, &[]).0[0].kind, Kind::Sources);
    let rev = "git+https://github.com/merely-made/graphshell.git?rev=0123abc#0123abc";
    let refs = [("cambium", "0.3.0", Some(GRAPHSHELL)), ("cambium", "0.3.0", Some(rev))];
    assert_eq!(findings(&List::shipped(), "knot-editor", &refs, &[]).0[0].kind, Kind::Sources);
}

#[test]
fn a_third_party_set_crate_from_two_sources_at_one_version_passes() {
    let packages = [("oxrdf", "0.3.5", Some(CRATES_IO)), ("oxrdf", "0.3.5", Some(FORK))];
    assert!(findings(&List::shipped(), "mere", &packages, &[]).0.is_empty());
    let versions = [("oxrdf", "0.3.5", Some(CRATES_IO)), ("oxrdf", "0.3.6", Some(FORK))];
    assert_eq!(findings(&List::shipped(), "mere", &versions, &[]).0[0].kind, Kind::Versions);
}

#[test]
fn a_duplicate_outside_the_set_passes() {
    let packages = [("hashbrown", "0.14.5", Some(CRATES_IO)), ("hashbrown", "0.15.5", Some(CRATES_IO)), ("syn", "2.0.119", Some(CRATES_IO)), ("syn", "3.0.1", Some(CRATES_IO))];
    assert!(findings(&List::shipped(), "app", &packages, &[]).0.is_empty());
}

#[test]
fn one_copy_recorded_twice_is_one_copy() {
    let packages = [("uuid", "1.29.1", Some(CRATES_IO)), ("uuid", "1.29.1", Some(CRATES_IO))];
    assert!(findings(&List::shipped(), "app", &packages, &[]).0.is_empty());
}

#[test]
fn a_grant_lets_its_version_through_in_its_repository_only() {
    let list = granting("turnstone", "accesskit", "0.24.1");
    let packages = [("accesskit", "0.24.1", Some(CRATES_IO)), ("accesskit", "0.25.2", Some(CRATES_IO))];
    let (found, used) = findings(&list, "turnstone", &packages, &[]);
    assert!(found.is_empty());
    assert_eq!(used.len(), 1);
    let (elsewhere, unused) = findings(&list, "genet", &packages, &[]);
    assert_eq!(elsewhere.len(), 1);
    assert!(unused.is_empty());
}

#[test]
fn a_grant_that_matches_nothing_is_not_used() {
    let list = granting("turnstone", "accesskit", "0.24.1");
    let moved = [("accesskit", "0.25.2", Some(CRATES_IO))];
    let unused = findings(&list, "turnstone", &moved, &[]).1;
    assert!(unused.is_empty());
    assert_eq!(stale(&list, "turnstone", &root(), &at_root(&unused)).len(), 1, "it fails the repository it names");
    assert!(stale(&list, "genet", &root(), &at_root(&unused)).is_empty(), "and no other");
    let third = [("accesskit", "0.24.1", Some(CRATES_IO)), ("accesskit", "0.25.2", Some(CRATES_IO)), ("accesskit", "0.26.0", Some(CRATES_IO))];
    let (found, used) = findings(&list, "turnstone", &third, &[]);
    assert_eq!(used.len(), 1);
    assert!(stale(&list, "turnstone", &root(), &at_root(&used)).is_empty());
    assert_eq!(found[0].copies.len(), 2, "the granted version is let through, the other two still fail");
}

#[test]
fn cargo_tree_lines_read_with_their_sources_and_holders() {
    let text = r"0app v0.1.0 (C:\work\app)
1async-trait v0.1.92 (proc-macro)
2syn v2.0.119
1cambium v0.3.0 (https://github.com/merely-made/graphshell.git?branch=main#5b9ae8cd)
2syn v2.0.119 (*)
1inhouse v1.0.0 (registry `mirror`)
0tool v0.2.0 (/home/me/tool)
1cambium v0.3.0 (https://github.com/merely-made/graphshell.git?branch=main#5b9ae8cd) (*)
";
    let g = graph(text).unwrap();
    assert_eq!(g["app"][0].source, None);
    assert_eq!(g["tool"][0].source, None);
    assert_eq!(g["async-trait"][0].source.as_deref(), Some(CRATES_IO));
    assert_eq!(g["inhouse"][0].source.as_deref(), Some("registry+mirror"));
    let cambium = &g["cambium"];
    assert_eq!(cambium.len(), 1, "one copy, seen twice");
    assert_eq!(cambium[0].source.as_deref(), Some("git+https://github.com/merely-made/graphshell.git?branch=main"));
    assert_eq!(cambium[0].holders, BTreeSet::from(["app 0.1.0".to_string(), "tool 0.2.0".to_string()]));
    assert_eq!(g["syn"][0].holders, BTreeSet::from(["async-trait 0.1.92".to_string(), "cambium 0.3.0".to_string()]));
    assert!(g["app"][0].holders.is_empty());
    assert!(graph("0app 0.1.0\n").is_err());
    assert!(graph("warning: nothing\n").unwrap().is_empty());
}

#[test]
fn a_grant_carries_who_and_until() {
    let base = "family = []\n[[grant]]\nrepo = \"turnstone\"\ncrate = \"accesskit\"\nversion = \"0.24.1\"\n";
    assert!(List::parse(base).unwrap_err().contains("`by`"));
    assert!(List::parse(&format!("{base}by = \"Mark\"\n")).unwrap_err().contains("`until`"));
    let list = List::parse(&format!("{base}by = \"Mark\"\nuntil = \"servo moves\"\n")).unwrap();
    assert_eq!(list.grants, [Grant { repo: "turnstone".into(), krate: "accesskit".into(), version: "0.24.1".into(), workspaces: vec![".".into()] }]);
    let nested = List::parse(&format!("{base}by = \"Mark\"\nuntil = \"x\"\nworkspaces = [\"eponym\", \"mesocosm\"]\n")).unwrap();
    assert_eq!(nested.grants[0].workspaces, ["eponym", "mesocosm"]);
    assert!(List::parse("family = []\n[[group]]\nname = \"empty\"\ncrates = []\n").is_err());
}

fn root() -> BTreeSet<String> {
    BTreeSet::from([".".to_string()])
}

#[test]
fn a_grant_applies_only_in_its_workspaces_and_is_stale_only_where_checked() {
    let mut list = List::shipped();
    list.grants.clear();
    list.grants.push(Grant {
        repo: "isocosm".into(),
        krate: "winit".into(),
        version: "0.30.13".into(),
        workspaces: vec!["eponym".into(), "mesocosm".into()],
    });
    let two = [("winit", "0.30.13", Some(CRATES_IO)), ("winit", "0.31.0-beta.4", Some(CRATES_IO))];
    let g = graph(&tree_of(&two, &[])).unwrap();
    let (found, used) = check(&list, "isocosm", "eponym", &g);
    assert!(found.is_empty());
    assert_eq!(used.len(), 1);
    assert_eq!(check(&list, "isocosm", ".", &g).0.len(), 1, "not granted at the root");
    let none = BTreeSet::new();
    assert!(stale(&list, "isocosm", &root(), &none).is_empty(), "a root-only run does not judge it");
    assert_eq!(stale(&list, "isocosm", &BTreeSet::from(["eponym".to_string()]), &none).len(), 1);
    // eponym has converged and mesocosm has not: only eponym is named.
    let both = BTreeSet::from(["eponym".to_string(), "mesocosm".to_string()]);
    let used_in_mesocosm = BTreeSet::from([(0, "mesocosm".to_string())]);
    let left = stale(&list, "isocosm", &both, &used_in_mesocosm);
    assert_eq!(left.iter().map(|(_, w)| w.as_str()).collect::<Vec<_>>(), ["eponym"]);
    assert_eq!(workspace_of("Cargo.toml"), ".");
    assert_eq!(workspace_of("./Cargo.toml"), ".");
    assert_eq!(workspace_of("eponym/Cargo.toml"), "eponym");
    assert_eq!(workspace_of("shared\\wing-integration\\Cargo.toml"), "shared/wing-integration");
}

fn at_root(used: &BTreeSet<usize>) -> BTreeSet<(usize, String)> {
    used.iter().map(|i| (*i, ".".to_string())).collect()
}

#[test]
fn every_spelling_of_a_family_url_is_family() {
    let list = List::shipped();
    for s in [
        "git+https://github.com/merely-made/genet.git?branch=main",
        "git+https://github.com/Merely-Made/genet?branch=main",
        "git+ssh://git@github.com/merely-made/genet.git?branch=main",
        "git+http://github.com/merely-made/genet.git",
        "git+git@github.com:merely-made/genet.git",
    ] {
        assert!(list.family_source(Some(s)), "{s}");
    }
    for s in ["git+https://github.com/merely-made-fork/genet.git", "git+https://github.com/mark-ik/oxigraph?branch=mark-ik/0.5", CRATES_IO] {
        assert!(!list.family_source(Some(s)), "{s}");
    }
    assert_eq!(url_key("ssh://git@github.com/Merely-Made/genet.git/"), "github.com/merely-made/genet/");
}

#[test]
fn a_family_crate_from_two_spellings_of_two_refs_fails_and_an_unknown_note_is_not_a_path() {
    // cargo tree's output for `branch = "main"` beside the default ref: one
    // commit, two sources, two copies (both are real; Cargo builds both).
    let text = "0app v0.1.0 (/w/app)\n1cambium v0.3.0 (ssh://git@github.com/merely-made/graphshell.git?branch=main#bd5025ad)\n1x v0.1.0 (/w/x)\n2cambium v0.3.0 (ssh://git@github.com/merely-made/graphshell.git#bd5025ad)\n";
    let found = check(&List::shipped(), "app", ".", &graph(text).unwrap()).0;
    assert_eq!((found.len(), found[0].kind), (1, Kind::Sources));
    // One source and ref at two commits cannot come out of one resolve; if it
    // did, it would read as one copy.
    let text = "0app v0.1.0 (/w/app)\n1cambium v0.3.0 (https://github.com/merely-made/graphshell.git?branch=main#aaaa)\n1x v0.1.0 (/w/x)\n2cambium v0.3.0 (https://github.com/merely-made/graphshell.git?branch=main#bbbb)\n";
    assert_eq!(graph(text).unwrap()["cambium"].len(), 1);
    // An annotation cargo may add later is not read as a path, so it is not family.
    let g = graph("0app v0.1.0 (D:\\w\\app)\n1foo v1.0.0 (something-new)\n1bar v1.0.0 (\\\\server\\share\\bar)\n").unwrap();
    assert_eq!(g["foo"][0].source.as_deref(), Some(CRATES_IO));
    assert_eq!(g["bar"][0].source, None);
    assert_eq!(g["app"][0].source, None);
}

#[test]
fn notes_name_a_patching_local_config_and_an_old_lock() {
    let dir = std::env::temp_dir().join(format!("house-notes-{}", std::process::id()));
    let ws = dir.join("ws");
    std::fs::create_dir_all(dir.join(".cargo")).unwrap();
    std::fs::create_dir_all(&ws).unwrap();
    assert!(notes(&ws).iter().all(|n| !n.contains("patches or replaces")));
    std::fs::write(dir.join(".cargo").join("config.toml"), "[patch.\"https://github.com/merely-made/x.git\"]\nx = { path = \"../x\" }\n").unwrap();
    std::fs::write(ws.join("Cargo.lock"), "").unwrap();
    let old = std::time::SystemTime::now() - std::time::Duration::from_secs(3 * 86400);
    std::fs::File::options().write(true).open(ws.join("Cargo.lock")).unwrap().set_modified(old).unwrap();
    let n = notes(&ws);
    let _ = std::fs::remove_dir_all(&dir);
    assert!(n.iter().any(|n| n.contains("patches or replaces sources")), "{n:?}");
    assert!(n.iter().any(|n| n.contains("written 3 days ago")), "{n:?}");
}

