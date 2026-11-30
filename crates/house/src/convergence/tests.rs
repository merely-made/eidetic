// Copyright 2026 Mark Alan Boykin
// SPDX-License-Identifier: MPL-2.0

use super::*;

const CRATES_IO: &str = "registry+https://github.com/rust-lang/crates.io-index";
const GRAPHSHELL: &str = "git+https://github.com/merely-made/graphshell.git?branch=main#0123abc";
const FORK: &str = "git+https://github.com/mark-ik/oxigraph?branch=mark-ik/0.5#4567def";

/// Metadata in cargo's shape: packages as (name, version, source), and
/// (holder index, held index) dependency edges.
fn metadata_of(packages: &[(&str, &str, Option<&str>)], edges: &[(usize, usize)]) -> String {
    let id = |i: usize| format!("pkg{i}");
    let package = |(i, (name, version, source)): (usize, &(&str, &str, Option<&str>))| {
        let source = source.map_or("null".to_string(), |s| format!("\"{s}\""));
        format!(r#"{{"id":"{}","name":"{name}","version":"{version}","source":{source}}}"#, id(i))
    };
    let node = |i: usize| {
        let deps: Vec<String> = edges.iter().filter(|(from, _)| *from == i).map(|(_, to)| format!("\"{}\"", id(*to))).collect();
        format!(r#"{{"id":"{}","dependencies":[{}]}}"#, id(i), deps.join(","))
    };
    let packages_json: Vec<String> = packages.iter().enumerate().map(package).collect();
    let nodes: Vec<String> = (0..packages.len()).map(node).collect();
    format!(r#"{{"packages":[{}],"resolve":{{"nodes":[{}]}}}}"#, packages_json.join(","), nodes.join(","))
}

fn findings(list: &List, repo: &str, packages: &[(&str, &str, Option<&str>)], edges: &[(usize, usize)]) -> (Vec<Finding>, BTreeSet<usize>) {
    check(list, repo, &graph(&metadata_of(packages, edges)).unwrap())
}

fn granting(repo: &str, krate: &str, version: &str) -> List {
    let mut list = List::shipped();
    list.grants.push(Grant { repo: repo.into(), krate: krate.into(), version: version.into() });
    list
}

#[test]
fn the_shipped_list_reads_and_its_rows_match_by_name_or_prefix() {
    let list = List::shipped();
    assert!(list.grants.is_empty() || list.grants.iter().all(|g| !g.repo.is_empty()));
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
    assert!(text.contains("27.0.1 from crates.io, held by old-ui"), "{text}");
    assert!(text.contains("30.0.0 from crates.io, held by app"), "{text}");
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
    assert_eq!(stale(&list, "turnstone", &unused).len(), 1, "it fails the repository it names");
    assert!(stale(&list, "genet", &unused).is_empty(), "and no other");
    let third = [("accesskit", "0.24.1", Some(CRATES_IO)), ("accesskit", "0.25.2", Some(CRATES_IO)), ("accesskit", "0.26.0", Some(CRATES_IO))];
    let (found, used) = findings(&list, "turnstone", &third, &[]);
    assert_eq!(used.len(), 1);
    assert!(stale(&list, "turnstone", &used).is_empty());
    assert_eq!(found[0].copies.len(), 2, "the granted version is let through, the other two still fail");
}

/// A workspace member `app` (features `on`) that declares `uuid` 0.8 as
/// `dep_decl` and holds uuid 1 outright, in cargo's detailed shape.
fn optional_case(on: &str, dep_decl: &str, edge_kind: &str) -> String {
    format!(
        r#"{{"packages":[
          {{"id":"app","name":"app","version":"0.1.0","source":null,
            "dependencies":[{{"name":"uuid","rename":"old-uuid",{dep_decl}}},{{"name":"uuid","rename":null,"optional":false,"kind":null}}],
            "features":{{"legacy":["dep:old-uuid"],"strong":["old-uuid/v4"],"weak":["old-uuid?/v4"]}}}},
          {{"id":"u0","name":"uuid","version":"0.8.2","source":"{CRATES_IO}","dependencies":[],"features":{{}}}},
          {{"id":"u1","name":"uuid","version":"1.29.3","source":"{CRATES_IO}","dependencies":[],"features":{{}}}},
          {{"id":"stray","name":"wgpu","version":"27.0.1","source":"{CRATES_IO}","dependencies":[],"features":{{}}}},
          {{"id":"w","name":"wgpu","version":"30.0.2","source":"{CRATES_IO}","dependencies":[],"features":{{}}}}],
        "workspace_members":["app"],
        "resolve":{{"nodes":[
          {{"id":"app","features":[{on}],"deps":[
            {{"name":"old_uuid","pkg":"u0","dep_kinds":[{{"kind":{edge_kind},"target":null}}]}},
            {{"name":"uuid","pkg":"u1","dep_kinds":[{{"kind":null,"target":null}}]}},
            {{"name":"wgpu","pkg":"w","dep_kinds":[{{"kind":null,"target":null}}]}}]}},
          {{"id":"u0","features":[],"deps":[]}},{{"id":"u1","features":[],"deps":[]}},
          {{"id":"stray","features":[],"deps":[]}},{{"id":"w","features":[],"deps":[]}}]}}}}"#
    )
}

#[test]
fn an_optional_dependency_counts_only_when_a_feature_switches_it_on() {
    let optional = r#""optional":true,"kind":null"#;
    let found = |on: &str, decl: &str, kind: &str| check(&List::shipped(), "app", &graph(&optional_case(on, decl, kind)).unwrap()).0;
    assert!(found("", optional, "null").is_empty(), "listed by cargo metadata, not built");
    assert!(found(r#""weak""#, optional, "null").is_empty(), "a weak reference does not switch it on");
    assert_eq!(found(r#""legacy""#, optional, "null")[0].name, "uuid");
    assert_eq!(found(r#""strong""#, optional, "null")[0].name, "uuid");
    assert_eq!(found("", r#""optional":false,"kind":null"#, "null")[0].name, "uuid");
}

#[test]
fn dev_only_and_unreached_packages_do_not_count() {
    let required = r#""optional":false,"kind":"dev""#;
    let graph = graph(&optional_case("", required, r#""dev""#)).unwrap();
    assert_eq!(graph["uuid"].len(), 1, "the dev-only copy is left out");
    assert_eq!(graph["wgpu"].len(), 1, "a package no member reaches is left out");
    assert!(check(&List::shipped(), "app", &graph).0.is_empty());
}

#[test]
fn a_grant_carries_who_and_until() {
    let base = "family = []\n[[grant]]\nrepo = \"turnstone\"\ncrate = \"accesskit\"\nversion = \"0.24.1\"\n";
    assert!(List::parse(base).unwrap_err().contains("`by`"));
    assert!(List::parse(&format!("{base}by = \"Mark\"\n")).unwrap_err().contains("`until`"));
    let list = List::parse(&format!("{base}by = \"Mark\"\nuntil = \"servo moves\"\n")).unwrap();
    assert_eq!(list.grants, [Grant { repo: "turnstone".into(), krate: "accesskit".into(), version: "0.24.1".into() }]);
    assert!(List::parse("family = []\n[[group]]\nname = \"empty\"\ncrates = []\n").is_err());
    assert!(graph("{}").is_err());
}
