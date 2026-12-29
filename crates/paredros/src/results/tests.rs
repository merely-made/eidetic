use super::*;

const FILE: &str = r#"# Two standards.
#
# Written by a test.
schema = "merely.spec-results/v1"

[[result]]
spec = "webgl"
measured = { on = "2026-12-24", scope = "all of it", engine = "vano", suite = "wpt/webgl/tests", commit = "eeeb", tree = "ab12", system = "Linux", graphics = "Vulkan, AMD Radeon Graphics (RADV RENOIR), Mesa 26.3.2", wpt_pass = 6681, wpt_vary = 2, wpt_total = 6684 }

[[result]]
spec = "html"
measured = { on = "2026-12-24", scope = 'the "html" folder', files_all_pass = 3, files = 9 }
"#;
const ABOUT: &str = "Two standards.\n\nWritten by a test.";

fn row(spec: &str, engine: &str, graphics: Option<&str>) -> Row {
    let measured = Measured {
        on: "2026-12-24".to_owned(),
        scope: "a test".to_owned(),
        engine: Some(engine.to_owned()),
        graphics: graphics.map(str::to_owned),
        wpt_pass: Some(1),
        wpt_total: Some(2),
        ..Measured::default()
    };
    Row {
        spec: spec.to_owned(),
        measured,
    }
}

#[test]
fn a_file_comes_back_as_it_was() {
    let results = Results::read(FILE).unwrap();
    assert_eq!(results.write(ABOUT), FILE);
    assert_eq!(results.result[0].measured.wpt_vary, Some(2));
}

#[test]
fn each_mistake_is_named() {
    let mistake = |old: &str, new: &str, why: &str| {
        assert!(FILE.contains(old), "{old}");
        let error = Results::read(&FILE.replacen(old, new, 1)).unwrap_err();
        assert!(error.0.contains(why), "{new}: {error}");
    };
    mistake("results/v1", "results/v9", "schema must be");
    mistake("on = \"2026-12-24\"", "on = \"24 Dec\"", "must be a date");
    mistake("scope = \"all of it\"", "scope = \" \"", "one line");
    mistake("wpt_vary = 2", "wpt_vary = 9", "6690 of 6684");
    mistake("files_all_pass = 3, ", "", "both its count and its total");
    mistake(
        "files_all_pass = 3, files = 9",
        "reftests_skipped = 1",
        "no counts",
    );
    mistake("wpt_pass", "wpt_passed", "wpt_passed");
}

#[test]
fn rows_of_one_standard_differ_in_engine_or_graphics() {
    let vulkan = row("webgl", "vano", Some("Vulkan"));
    let rows = vec![
        vulkan.clone(),
        row("webgl", "vano", Some("DX12")),
        row("webgl", "bole", None),
    ];
    let results = Results::new(rows);
    assert_eq!(results.check(), Vec::<String>::new());
    assert_eq!(
        results.row("webgl", Some("vano"), Some("Vulkan")),
        Ok(&vulkan)
    );
    assert_eq!(
        results.row("webgl", Some("bole"), None).unwrap().name(),
        "webgl / bole"
    );
    let several = results.row("webgl", None, None).unwrap_err();
    assert!(
        several
            .0
            .contains("webgl / vano / Vulkan and webgl / vano / DX12"),
        "{several}"
    );
    assert!(results.row("webgl", None, Some("Metal")).is_err());

    let twice = Results::new(vec![vulkan.clone(), vulkan]);
    assert_eq!(
        twice.check(),
        ["webgl / vano / Vulkan: there are two rows for it"]
    );
}

#[test]
fn a_difference_is_anything_but_the_date_and_the_system() {
    let file = Results::new(vec![
        row("a", "x", None),
        row("b", "x", None),
        row("c", "x", None),
    ]);
    let mut run = Results::new(vec![
        row("a", "x", None),
        row("b", "x", None),
        row("d", "x", None),
    ]);
    run.result[0].measured.on = "2027-01-01".to_owned();
    run.result[0].measured.system = Some("Linux".to_owned());
    run.result[1].measured.tree = Some("ab12".to_owned());
    let lines = file.differences(&run);
    assert_eq!(lines.len(), 3, "{lines:?}");
    assert!(lines[0].starts_with("b / x: the file has {"), "{lines:?}");
    assert!(
        lines[0].contains("the run {") && lines[0].contains("ab12"),
        "{lines:?}"
    );
    assert_eq!(
        lines[1..],
        ["c / x: only in the file", "d / x: only in the run"]
    );
    assert!(file.differences(&file).is_empty());
}

/// `PAREDROS_RESULTS` names results files, separated like a search path.
#[test]
#[ignore = "reads the files that PAREDROS_RESULTS names"]
fn the_familys_files_keep_every_value() {
    let files = std::env::var_os("PAREDROS_RESULTS").expect("PAREDROS_RESULTS names files");
    for file in std::env::split_paths(&files) {
        let text = std::fs::read_to_string(&file).unwrap();
        let results =
            Scorecard::read(&text).unwrap_or_else(|why| panic!("{}: {why}", file.display()));
        assert!(results.rows().len() > 0, "{}", file.display());
        assert_eq!(
            Scorecard::read(&results.write("again")).unwrap(),
            results,
            "{}",
            file.display()
        );
        println!("{}: {} rows", file.display(), results.rows().len());
    }
}

const DETAIL: &str =
    "outcomes = { failed = 0, unsupported = 1, outside_profile = 0, untested = 0 }";

#[test]
fn old_and_detailed_rows_round_trip_together() {
    assert_eq!(Scorecard::read(FILE).unwrap().write(ABOUT), FILE);
    let mixed = FILE.replace(
        "\n\n[[result]]\nspec = \"html\"",
        &format!("\n{DETAIL}\n\n[[result]]\nspec = \"html\""),
    );
    let file = Scorecard::read(&mixed).unwrap();
    assert_eq!(file.write(ABOUT), mixed);
    assert_eq!(file.row("html", None, None).unwrap().1, None);
    assert_eq!(
        file.row("webgl", Some("vano"), None)
            .unwrap()
            .1
            .unwrap()
            .unsupported,
        1
    );
    assert!(Results::read(&mixed).is_err()); // never drop details on a legacy rewrite
    let changed = mixed.replace("failed = 0, unsupported = 1", "failed = 1, unsupported = 0");
    assert_eq!(
        file.differences(&Scorecard::read(&changed).unwrap()).len(),
        1
    );
}

#[test]
fn counts_stay_with_the_driver() {
    let base = Results::new(vec![row("a", "x", Some("vk")), row("a", "x", Some("gl"))]);
    let detail = Outcomes {
        failed: 0,
        unsupported: 0,
        outside_profile: 1,
        untested: 0,
    };
    assert!(Scorecard::new(base.clone(), vec![None]).is_err());
    let file = Scorecard::new(base, vec![None, Some(detail)]).unwrap();
    assert!(file.row("a", None, None).is_err());
    assert_eq!(file.row("a", None, Some("vk")).unwrap().1, None);
    assert_eq!(file.row("a", None, Some("gl")).unwrap().1, Some(detail));
}

#[test]
fn incomplete_unknown_double_counted_or_overflowing_outcomes_are_errors() {
    let mixed = FILE.replace("6684 }", &format!("6684 }}\n{DETAIL}"));
    for bad in [
        "unsupported = 0",
        "unsupported = 2",
        "unsupported = -1",
        "unreported = 1",
        "unsupported = 1, more = 0",
        "unsupported = 9223372036854775807, extra = 1",
    ] {
        assert!(
            Scorecard::read(&mixed.replace("unsupported = 1", bad)).is_err(),
            "{bad}"
        );
    }
    assert!(Scorecard::read(&mixed.replace(", untested = 0", "")).is_err());
    assert!(Scorecard::read(&format!("{FILE}{DETAIL}\n")).is_err());
    assert!(Scorecard::read(&mixed.replace("wpt_vary = 2", "wpt_vary = 1")).is_err());
    assert!(Scorecard::read(&mixed.replace("scope =", "typo =")).is_err());
    let large = Outcomes {
        failed: u64::MAX,
        unsupported: 2,
        outside_profile: 0,
        untested: 0,
    };
    assert!(Scorecard::new(Results::new(vec![row("a", "x", None)]), vec![Some(large)]).is_err());
}
