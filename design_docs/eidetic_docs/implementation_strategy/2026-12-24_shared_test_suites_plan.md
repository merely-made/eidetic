# Shared test suites plan: one lookup, one results file, one monthly refresh

**Status (2026-12-29):** in progress (Mark: "go ahead and start on unifying those three
things"). D1 to D9 are settled. P0 shipped as 0.1.0. See Progress for the compatible results extension and the P1 installs.

Outside standards tests live in `paredros` (`merely-made/paredros`), cloned beside the
repositories that run them. Each of those repositories still finds the tests, records its counts
and names its test commit in its own way. This plan gives them one way: a small crate, `paredros`,
that finds a suite and reads and writes the results file; a `house suites` command for scripts and
for the monthly refresh; and two facts that no result carries today, that a test varies and which
system and graphics it ran on.

How the tests came to `paredros` is in `genet/design_docs/2026-12-23_web_tests_move_plan.md`. The
standards registry's own rules are in
`merelyllc.com/docs/2026-10-18_family_spec_registry_plan.md`.

## Decisions

- **shared-suites D1, a crate plus house (Mark, 2026-12-24):** "A paredros crate plus house
  (Recommended)". One small crate, kept beside `house` in Eidetic and published as `paredros`, a
  crates.io name the family already holds. Rust tests depend on it. `house suites` offers the same
  lookup to scripts, and the refresh. Against a house command only, which every machine that runs a
  test would need, and a written rule that each repository implements for itself.

  Links: plans shared-suites P0, P1 · summary The shared suite lookup is a published crate named paredros, beside house in Eidetic.

- **shared-suites D2, the registry reads files only (Mark, 2026-12-24):** "Read files only
  (Recommended)". Genet gets a results file, and its 161 typed measurements move into it. Mere's 26
  rows get connected, which adds the standards the registry does not list. Nobody copies a count by
  hand. Against files for new counts only.

  Links: plans shared-suites P2, P3, P4 · summary Every count in the standards registry comes from a results file in the repository that ran the tests.

- **shared-suites D3, a test varies when a rerun says so (Mark, 2026-12-24):** "Rerun surprises
  (Recommended)". A test that differs from its recorded result runs again, up to 5 times in total.
  If the outcomes differ it is recorded as varying, with every outcome seen. It counts as neither
  pass nor fail and has its own number in the row. Against rerunning everything at each refresh, and
  marking by hand.

  Links: plans shared-suites P4 · summary A web test whose reruns disagree is recorded as varying, with every outcome seen, and counts as neither pass nor fail.

- **shared-suites D4, a row names its system and graphics (Mark, 2026-12-24):** "System and
  graphics (Recommended)". What the program itself reports, for example "Linux, Vulkan, AMD Radeon
  Graphics (RADV RENOIR), Mesa 26.3.2". No machine name is published. Against adding the fleet name.

  Links: plans shared-suites P0, P4 · summary A result row names the operating system and the graphics backend, adapter and driver, and no machine name.

- **shared-suites D5, the forks run paredros's test262 (Mark, 2026-12-24):** "Yes, at the first
  refresh (Recommended)". Boa's fork, Vano and Genet's own `test262` command read one copy at one
  commit. Vano's submodule goes away. Against leaving each fork its own copy.

  Links: plans shared-suites P5 · summary Boa's fork and Vano run test262 from paredros from the first refresh on.

- **shared-suites D6, a monthly refresh (Mark, 2026-12-24):** "We should refresh the tests monthly
  and freeze them in the interim." It refines his answer earlier that day, "Update, then freeze".
  The first refresh comes after the performance run then going on.

  Links: plans shared-suites P1, P5 · summary The suites in paredros move to a new upstream commit once a month and stay put in between.

- **shared-suites D7, straight from upstream (Mark, 2026-12-24):** "Upstream directly
  (Recommended)". The web platform tests come from their own repository at one commit, unmodified.
  Against Servo's copy, through which the present files came.

  Links: plans shared-suites P1, P5 · summary The web platform tests in paredros are upstream's files at one commit, unmodified.

- **shared-suites D8, all web suites move together (Mark, 2026-12-24):** "WebGL and WebGPU too
  (Recommended)". Servo's import patches for WebGL have to be applied again. Against the web
  platform tests only.

  Links: plans shared-suites P5 · summary The WebGL and WebGPU suites refresh and freeze with the web platform tests.

- **shared-suites D9, account for the remaining tests (Mark, 2026-12-29):** "A. Include Eidetic and authorize a compatible paredros release after checks, then update the site before Mere writes the new fields. (Recommended)" This refines D1 to D3. The v1 scorecard can report failures, unsupported features, cases outside the profile and tests not run separately. Keep legacy rows readable and varying tests separate.

  Links: plans shared-suites P0, P3 · summary A compatible results reader precedes registry support and then new counts from Mere.

## Findings (2026-12-24)

At Genet `3cfa35775e7`, Mere `81c4624b6`, merelyllc.com `cb41395`, Eidetic `8431580` and paredros
`d077c3f31`.

- **F1. Six ways to find a suite.** Mere has a crate (`crates/graph/test-suites`) and a copy of it
  in `scripts/spec_results.py`. Genet has a crate (`support/web-tests`) and a copy of it in
  `web_tests.py`. Bole's tester clones test262 at the commit in `test262_config.toml`. Vano has a
  submodule. Both crates carry the same function for a worktree's main checkout.
- **F2. Three test262 commits.** Bole `d86b2294`, Vano `e4a5a93b`, paredros `b66872a9`.
- **F3. Two meanings of "test commit".** Mere writes the upstream commit that `suites.toml` lists.
  Genet writes paredros's `HEAD`, and its runner refuses a set of result files whose commits differ.
  So a commit to paredros's README splits a run that is going on.
- **F4. The shared results file exists.** `merely.spec-results/v1` is read by the site
  (`src/spec_results.rs`) through a claim's `measured_from`. Bole and Didgeridoo write it, and Vano
  a second format, `test262-metrics`. Five claims use it.
- **F5. Mere writes it and nobody reads it.** Its 26 rows name 7 specifications that the registry
  has and 19 that it does not. No claim of Mere reads the file.
- **F6. Genet's counts are typed.** 161 `measured` blocks: 129 with test counts from the census of
  2026-12-01, joined to specifications by `scripts/wpt-spec-counts.py`, and 32 with interface or
  property names only, of 2026-10-18.
- **F7. No graphics in any record.** Genet's result files name the engine and the renderer
  (`livery`), not the adapter. The WebGL census prints it to the console. The fleet has at least
  three graphics chips in use: a Radeon 780M and an RTX 4060 on Windows, a Radeon (RADV RENOIR) on
  Fedora, and Mesa's software driver beside it.
- **F8. Three web tests are known to vary.** `css-text/line-breaking/line-breaking-021` and
  `css-grid/nested-grid-item-block-size-001` flip by a few edge pixels.
  `css/mediaqueries/media-query-matches-in-iframe.html` takes about the runner's limit of 30 s.
- **F9. The ten worker tests are outside this plan.** The ten tests that failed under load after
  the move are cargo tests of Genet that wait on real time, not web tests. `genet-wpt` never runs
  them, so D3 does not reach them.
- **F10. A dependency on paredros by git is ruled out.** Cargo would copy its 199,581 files for each
  new commit while it holds its package lock. A crate from crates.io brings only its own source, and
  adds no edge to the repository graph that `house cycles` checks.
- **F11. The web platform tests' copy of test262 is enough for the forks.** It holds `harness` and
  `test`, and neither Bole's tester nor Vano's reads anything else.
- **F12. Servo stopped committing `MANIFEST.json`** on 2026-11-11, so a refresh has to make it.

## Target shape

**`suites.toml` in paredros** stays the list of suites, with new optional fields: `kept = "crates"`
for a suite that states no licence, whose files are a plain clone in `Code/crates` (`microdata-rdf`
and `owl-test`, so Mere's `ELSEWHERE` list goes); `file`, for a suite that is one file with no
repository upstream, where `commit` is the file's Git blob id (`owl-test`); `only`, the parts of upstream that the copy holds;
`make` and `finish`, scripts in paredros for a refresh; and `held`, why a refresh of everything
leaves a suite alone.

**The crate `paredros`** (`crates/paredros`, its own workspace like `house`):

- `Suites::beside(checkout)` finds paredros beside the main checkout of a worktree or clone.
  `PAREDROS_DIR` names another copy and replaces `GENET_WPT_TESTS_ROOT`, `W3C_SUITES_DIR` and
  `MERE_DATA_SHAPES_DIR`.
- `suite(path)` gives the folder and the entry of the list. A missing copy is an error with the
  command that gets it, either a clone or a sparse checkout. `paredros::suite!(path)` is the same
  for a test, which panics with that command.
- `Suite::tree()` is the Git id of the suite's files. It says exactly which files ran, and a README
  commit does not move it (F3). `Suite::check(within)` fails if files there differ from what Git
  has, and `check_at(commit, within)` also if the suite is at another upstream commit.
- `results` holds the types of the results file, with reading, writing and comparing. The site and
  the runners use the same types, so the format is defined once.
- `system()` and `graphics(backend, adapter, driver)` give D4's names.

**The results file** keeps the schema `merely.spec-results/v1`. New fields are optional, so the
files of Bole and Didgeridoo stay as they are:

```toml
# Illustrative.
[[result]]
spec = "webgl"
measured = { on = "2027-01-05", scope = "…", engine = "vano", suite = "wpt/webgl/tests", commit = "2b9666b8a8", tree = "…", system = "Linux", graphics = "Vulkan, AMD Radeon Graphics (RADV RENOIR), Mesa 26.3.2", wpt_pass = 6681, wpt_vary = 2, wpt_total = 6684 }
```

A file may hold several rows for one specification if they differ in engine or graphics. A claim
then says which row it shows (`measured_from.engine`, `measured_from.graphics`).

Invariants:

- D9: `outcomes` is optional beside `measured`. Where reported, `failed`, `unsupported`,
  `outside_profile` and `untested` partition the remainder of `wpt_total` after `wpt_pass`
  and `wpt_vary`. Missing detail never means four zeroes. `Scorecard` reads and writes
  mixed files. `Results` retains its original Rust struct literals and strict reader.
- A varying test is in its total and not among the passes: `wpt_vary` with `wpt_total`,
  `files_vary` with `files`, `reftests_vary` with `reftests_run`.
- A row with `graphics` came from a program that drew. Counts from different graphics never add up
  to one row.
- A run compares only against records of the same suite tree.

**`house suites`**: `list`, `path SUITE`, `state SUITE`, `check` (every suite is clean and matches
the list) and `refresh [SUITE...] [--to COMMIT]`, which makes one commit for each suite and does not
push.

**Genet's runner** reruns a test that differs from its record, up to 5 times in total. An
expectation holds either `status` or `varies`, the list of outcomes seen. A varying record matches
any outcome in its list, and an outcome outside it is a surprise again.

## Phases

- **P0. The crate.** Done when `paredros` finds a suite from a main checkout, a worktree and
  `PAREDROS_DIR`, with a test for each error; reads and writes every results file the family has
  without changing a value; and is published.
- **P1. `house suites`.** Done when the five subcommands work on Windows and Linux, `refresh`
  brings a small suite to a named commit in a scratch copy of paredros with a test, and each fleet
  machine has that `house`.
- **P2. Mere.** Done when `crates/graph/test-suites` and the lookup in `spec_results.py` are gone,
  `--check` still fails on a changed count, commit or tree, and all rows have the counts they had.
- **P3. The site.** Done when the registry parses results through the crate, Mere's rows reach it by
  `measured_from` with a specification and claim for each, and a row chosen by engine or graphics
  has a test.
- **P4. Genet.** Done when `support/web-tests` is gone, a run records suite tree, system and
  graphics, D3's reruns are in the runner with the three tests of F8 recorded by it, the 161 typed
  blocks come from Genet's results file with the same values, and a sample of test folders gives the
  counts it gave before. It lands in one push, after the performance run.
- **P5. The first refresh.** Done when the four web suites are at one upstream commit each, the
  manifest and the 47 expectation files tied to it are made again, Bole and Vano run test262 from
  paredros with their counts measured again, and a scheduled monthly refresh exists that Mark has
  approved. It starts after the performance run.

## What could invalidate this plan

- Upstream's web platform tests may need files that Servo added. Genet serves its own
  `testdriver-vendor.js`; the other 24 files that differ are unread as far as F1's search shows.
- WebGPU's files are generated from TypeScript and need Node on the machine that refreshes.

## Progress

- 2026-12-24: plan written, D1 to D8 ruled.
- 2026-12-24: P0. The crate reads Mere's 26 rows, Bole's 2 and Didgeridoo's 1 and writes them back
  with every value the same. Published as 0.1.0 the same day.
- 2026-12-24: P1. `house suites` 0.0.20. In a scratch copy of paredros it moved the RDF tests from
  `3cbb83bd6d` to `d50a26826f` as one commit of 32 files in 47 s. Checking that the web platform
  tests are unchanged takes under a second on the laptop, so each run can do it.
- 2026-12-24: P2 is ready on Mere's branch `suites` and waits for two entries in paredros. All 26
  rows have the counts they had. The two entries are for the suites that state no licence,
  `microdata-rdf` and `owl-test`.
- 2026-12-24: P3 is on the site's `main` (`2ef3167`). The registry has 19 more standards and a
  claim for each of Mere's 26 rows. `scripts/wpt-spec-counts.py` now writes Genet's results file.
  From the September census it gives the same counts for all 39 standards as the old one.
- 2026-12-24: P4 is built on Genet's branch `suites`. The site shows the same 161 rows from
  Genet's file as from its typed blocks. On T-PC the runners before and after the change gave the
  same result for every file in 11 runs: `dom/abort`, `html/webappapis/timers`, `css/mediaqueries`
  and `css/css-position` as script tests on both engines, and `css/mediaqueries`,
  `css/css-position` and `css/css-text/line-breaking` as screenshot tests.
- 2026-12-24: of F8's three tests the runner has recorded one as varying.
  `media-query-matches-in-iframe.html` takes 6 s on an idle T-PC. With a limit of 6 s and the
  machine busy for the first run, it was killed once and failed four times. The other two passed
  in three runs each of all of `css/css-grid` and `css/css-text` on T-PC. They were seen to flip on
  the M4 iMac, which could not be reached.
- 2026-12-24: `house` 0.0.20 is on O-PC, T-PC, Y-PC, Q-PC and X-PC. The M4 iMac could not be
  reached.
- 2026-12-29: D9. The 0.1.1 candidate read and rewrote Mere's 28 rows and 31 rows
  from the registry cache unchanged. Tests cover mixed files, changing the breakdown alone,
  missing fields, incorrect totals, overflow and selection by graphics.
