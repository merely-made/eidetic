// Copyright 2026 Mark Alan Boykin
// SPDX-License-Identifier: MPL-2.0

use super::*;

const CRATES_IO: &str = "registry+https://github.com/rust-lang/crates.io-index";

fn index_line(vers: &str, yanked: bool, deps: &[(&str, &str, &str)]) -> String {
    let deps: Vec<String> = deps
        .iter()
        .map(|(name, req, kind)| format!(r#"{{"name":"{name}","req":"{req}","kind":"{kind}","optional":false,"target":null}}"#))
        .collect();
    format!(r#"{{"name":"holder","vers":"{vers}","deps":[{}],"yanked":{yanked}}}"#, deps.join(","))
}

fn copy(version: &str, source: Option<&str>, holders: &[&str]) -> Copy {
    Copy { version: version.into(), source: source.map(str::to_string), holders: holders.iter().map(|h| (*h).to_string()).collect() }
}

#[test]
fn index_files_read_versions_yanks_and_non_dev_requirements() {
    let text = [
        index_line("0.8.3", false, &[("hashbrown", "^0.15", "normal"), ("bincode", "^1", "dev")]),
        index_line("0.9.0", true, &[]),
        r#"{"name":"holder","vers":"1.0.0","deps":[{"name":"hb","package":"hashbrown","req":"^0.17","kind":"build"}]}"#.to_string(),
    ]
    .join("\n");
    let r = releases(&text).unwrap();
    assert_eq!(r.len(), 3);
    assert_eq!(r[0].requires, [("hashbrown".to_string(), "^0.15".to_string())]);
    assert!(r[1].yanked);
    assert_eq!(r[2].requires, [("hashbrown".to_string(), "^0.17".to_string())], "a renamed dependency reads by package");
    assert!(releases("not json").is_err());
}

#[test]
fn a_holder_is_latest_drops_it_or_still_needs_it() {
    let r = releases(
        &[
            index_line("0.8.3", false, &[("hashbrown", "^0.15", "normal")]),
            index_line("0.9.0", false, &[("hashbrown", "^0.17", "normal")]),
            index_line("0.10.0", true, &[("hashbrown", "^0.15", "normal")]),
            index_line("0.11.0-rc.1", false, &[("hashbrown", "^0.15", "normal")]),
        ]
        .join("\n"),
    )
    .unwrap();
    assert_eq!(classify("hashbrown", "0.15.5", "0.8.3", &r), Class::DropsIt("0.9.0".into()), "yanked and pre-releases are passed over");
    assert_eq!(classify("hashbrown", "0.15.5", "0.9.0", &r), Class::Latest);
    assert_eq!(classify("hashbrown", "0.15.5", "0.11.0-rc.0", &r), Class::StillNeeds("0.11.0-rc.1".into()), "a pre-release holder may move to a newer one");
    let dropped = releases(&[index_line("1.0.0", false, &[]), index_line("2.0.0", false, &[])].join("\n")).unwrap();
    assert_eq!(classify("hashbrown", "0.15.5", "1.0.0", &dropped), Class::DropsIt("2.0.0".into()), "no longer a dependency at all");
    assert_eq!(classify("hashbrown", "x", "1.0.0", &dropped), Class::Unknown);
}

#[test]
fn the_watch_list_classes_holders_of_older_copies_and_leaves_failing_crates_out() {
    let graph: BTreeMap<String, Vec<Copy>> = [
        ("hashbrown", vec![copy("0.14.5", Some(CRATES_IO), &["dashmap 6.2.1"]), copy("0.15.5", Some(CRATES_IO), &["petgraph 0.8.3", "cambium 0.3.0"]), copy("0.17.2", Some(CRATES_IO), &["indexmap 2.12.0"])]),
        ("dashmap", vec![copy("6.2.1", Some(CRATES_IO), &["app 0.1.0"])]),
        ("petgraph", vec![copy("0.8.3", Some(CRATES_IO), &["app 0.1.0"])]),
        ("cambium", vec![copy("0.3.0", Some("git+https://github.com/merely-made/graphshell.git?branch=main"), &["app 0.1.0"])]),
        ("indexmap", vec![copy("2.12.0", Some(CRATES_IO), &["app 0.1.0"])]),
        ("uuid", vec![copy("0.8.2", Some(CRATES_IO), &["app 0.1.0"]), copy("1.29.3", Some(CRATES_IO), &["app 0.1.0"])]),
        ("foldhash", vec![copy("0.1.5", Some(CRATES_IO), &["hashbrown 0.15.5"]), copy("0.2.0", Some(CRATES_IO), &["hashbrown 0.17.2"])]),
        ("app", vec![copy("0.1.0", None, &[])]),
    ]
    .into_iter()
    .map(|(n, c)| (n.to_string(), c))
    .collect();
    let list = List::shipped();
    assert_eq!(registry_holders(&graph), BTreeSet::from(["cambium".into(), "dashmap".into(), "hashbrown".into(), "indexmap".into(), "petgraph".into()]));
    let index: BTreeMap<String, Vec<Release>> = [
        ("dashmap".to_string(), releases(&index_line("6.2.1", false, &[("hashbrown", "^0.14", "normal")])).unwrap()),
        ("petgraph".to_string(), releases(&[index_line("0.8.3", false, &[]), index_line("0.9.0", false, &[("hashbrown", "^0.17", "normal")])].join("\n")).unwrap()),
    ]
    .into_iter()
    .collect();
    let w = watch_list(&list, "app", ".", &graph, &index);
    assert_eq!(w.iter().map(|d| d.name.as_str()).collect::<Vec<_>>(), ["foldhash", "hashbrown"], "uuid is in the set and fails the check");
    assert_eq!(w[0].holders[0].class, Class::Follows, "hashbrown 0.15.5 is itself an older copy");
    let w = &w[1..];
    let classes: Vec<(&str, &str, Class)> = w[0].holders.iter().map(|h| (h.holds.as_str(), h.holder.as_str(), h.class.clone())).collect();
    assert_eq!(
        classes,
        [
            ("0.14.5", "dashmap 6.2.1", Class::Latest),
            ("0.15.5", "cambium 0.3.0", Class::Family),
            ("0.15.5", "petgraph 0.8.3", Class::DropsIt("0.9.0".into())),
        ],
        "indexmap holds the newest copy and is not listed"
    );
    let text = render(w);
    assert!(text.starts_with("# The watch list"));
    assert!(text.contains("crate = \"hashbrown\"\ncopies = [\"0.14.5 from crates.io\", \"0.15.5 from crates.io\", \"0.17.2 from crates.io\"]\n"), "{text}");
    assert!(text.contains("  { holds = \"0.15.5\", holder = \"petgraph 0.8.3\", class = \"drops it\", newer = \"0.9.0\" },\n"), "{text}");
    let parsed: toml::Table = text.parse().unwrap();
    assert_eq!(parsed["duplicate"].as_array().unwrap().len(), 1);
    assert_eq!(render(&watch_list(&list, "app", ".", &graph, &index)[1..]), text, "the same graph writes the same bytes");
}

#[test]
fn index_paths_follow_the_sparse_layout() {
    assert_eq!(index_path("a"), "1/a");
    assert_eq!(index_path("cc"), "2/cc");
    assert_eq!(index_path("syn"), "3/s/syn");
    assert_eq!(index_path("Petgraph"), "pe/tg/petgraph");
}

#[test]
fn curl_config_values_escape_backslashes_and_quotes() {
    assert_eq!(curl_quoted(r#"C:\t\a"b"#), r#""C:\\t\\a\"b""#);
    assert_eq!(curl_quoted("https://index.crates.io/3/s/syn"), "\"https://index.crates.io/3/s/syn\"");
}
