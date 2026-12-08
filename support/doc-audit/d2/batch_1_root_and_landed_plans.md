# Batch 1 - root docs and landed plans

Written 2026-12-08 against Eidetic `main` `2c393e1` and live sibling checkouts under `Code/repos`. Protocol: `mere/support/doc-audit/d2/PROTOCOL.md`.

| doc | disposition | status accurate | claims | holds | stale | unverifiable |
| --- | --- | --- | --- | --- | --- | --- |
| DOC_POLICY | current | yes | 7 | 6 | 1 | 0 |
| DOC_README | current | n/a | 20 | 20 | 0 | 0 |
| eidetic_docs/implementation_strategy/2026-10-23_responsa_plan | current | yes | 12 | 12 | 0 | 0 |
| eidetic_docs/implementation_strategy/2026-10-30_line_ceiling_plan | historical-marked | yes | 11 | 11 | 0 | 0 |
| eidetic_docs/implementation_strategy/2026-11-01_memory_gates_plan | current | yes | 19 | 19 | 0 | 0 |
| eidetic_docs/implementation_strategy/2026-11-03_source_splits_plan | historical-marked | yes | 7 | 7 | 0 | 0 |
| eidetic_docs/implementation_strategy/2026-12-02_house_fleet_and_resolved_plan | historical-marked | yes | 12 | 11 | 0 | 1 |

## DOC_POLICY.md

- disposition: current
- status line: "Canonical core v2 (2026-10-22; v1 2026-08-24)" - accurate: yes
- claims checked: 7 - holds: 6, stale: 1, unverifiable: 0

### Stale claims

- Lines 4-6 say the core is "copied verbatim into every repository under `Code` that keeps a `design_docs/`". Lines 1-178 are byte-identical across all 20 copies under `Code/repos`, but `emblem/design_docs/` and `wgpu-cue/design_docs/` exist with no `DOC_POLICY.md` - evidence: `ls emblem/design_docs wgpu-cue/design_docs` lists plans and no policy file.

### Contradictions

- none

### Recommended action

- escalate (whether emblem and wgpu-cue should receive the core, or the banner should name the repositories it covers; the core says to change it everywhere or nowhere, so this is not a local edit)

### Notes

Holds: `archive_docs/receipts/<stem>_receipts.md` layout exists in Eidetic (three receipt files); the "as on 2026-10-28" cut is `mere/design_docs/archive_docs/2026-10-28/2026-10-19_family_promotion_plan.md`; §11's generated-file names match responsa (`MANIFEST = "design_docs/decisions.toml"` at `crates/responsa/src/lib.rs:28`, `CONFIG` at `lib.rs:31`, `case_register.md` at `src/cli.rs:53`, `BUDGET = "design_docs/doctrine_budget.toml"` at `src/budget.rs:12`); the pre-commit decisions hook exists in `crates/house/src/template.yaml:19-32`; `responsa lookup` exists (`src/cli.rs:43`). Eidetic has no `doctrine.md`, `decisions.toml` or `PROJECT_DESCRIPTION.md`, and its hook file is generated with `--no-decisions`, which is consistent with §11's "no doctrine yet" clause. The core was edited after its v2 date without a version bump (Eidetic `7522db0` 2026-10-28, `26a178a` 2026-10-30, `6d7b73e` 2026-11-02); the banner does not claim otherwise. No Local addendum exists in Eidetic's copy.

## DOC_README.md

- disposition: current
- status line: "(none)" - accurate: n/a
- claims checked: 20 - holds: 20, stale: 0, unverifiable: 0

### Stale claims

- none

### Contradictions

- none

### Recommended action

- none

### Notes

Fixed 2026-12-08: line 4 now cites `retinue/design_docs/2026-10-28_transport_consolidation_plan.md` (T7 at its lines 3 and 147); line 52 now cites `distillery/design_docs/implementation_strategy/2026-10-31_distillery_extraction_plan.md`; the memory_gates, convergence and portolan entries now match their plans' 2026-12-08 status lines (memory_gates D1 to D24 and its landed slices; convergence P0 to P3 done and P4 runs `3258726`, `b3476fc`; portolan P1 `6596eea`, four crates published, `crates/chartulary` a shim, two consumer manifests left); the line-ceiling and source-splits entries name the four `muniment-opfs-probe` exceptions added by `0227a74`; every research and founding-proposal entry now says it is historical; the codicil entry names muniment's `Journal<T>` (`crates/muniment/src/journal/log.rs:30`) and eidetic-core's `Codicil` envelope (`crates/eidetic-core/src/codicil.rs:50`); the browser-storage entry records its decisions 1, 2 and 7 as memory_gates D7, D6 and D8. Before the fix: 17 claims, 11 holds, 6 stale.

Holds: the index lists all 19 active docs under `eidetic_docs/` plus a pointer to `DOC_POLICY.md`; `PROJECT_DESCRIPTION.md` is absent as line 8 says; `eidetic-search` keeps only `GoalEmbedder` (`crates/eidetic-search/src/goal_model.rs:50`) and no Eidetic manifest names `esp`; `distillery/crates/esp` exists; Mere's `2026-10-28_workspace_hygiene_plan.md`, `2026-10-28_family_promotion_plan.md`, archived `2026-10-19_family_promotion_plan.md`, `2026-11-06_cycle_breaks_plan.md`, `2026-11-07_engine_split_plan.md` and `2026-11-12_declared_lens_plan.md` exist; `crates/state-witness` and `crates/framing` exist and Mere `0adc6b1dc` resolves; `crates/eidetic-core/src/pack/mere-pack-2.cddl` exists and `Code/crates/cose-examples` resolves `53c9d634`; house fleet `76194c5` resolves; the responsa entry's "nothing built" holds; the fleet-facts entry's "nothing built" and "Luggage deleted" hold; both archive entries exist. Crates.io publishes of quadstore and fieldbook are taken from the portolan plan's 2026-12-08 entry; only portolan and hodograph were seen in the local registry cache. The entries before the line-ceiling one still use an em-dash separator from earlier edits.

## eidetic_docs/implementation_strategy/2026-10-23_responsa_plan.md

- disposition: current
- status line: "plan; nothing built. Opened when isocosm's decision-links plan was archived, to hold the two points it left owed to this tool. responsa 0.0.1 (eidetic `4210cec`) does neither." - accurate: yes
- claims checked: 12 - holds: 12, stale: 0, unverifiable: 0

### Stale claims

- none

### Contradictions

- A1 says the first answer-key rerun is "the next bump of any consumer's pin". Isocosm's pin moved from `1.99.1` to `stable` on 2026-11-12 (`ea43506f`), which the plan now records, and the Progress log records no rerun and no finding.

### Recommended action

- escalate (whether tracking `stable` counts as A1's toolchain bump, so the owed answer-key rerun is due now, or A1's trigger needs restating for repositories on a floating channel)

### Notes

Fixed 2026-12-08: the A1 pin sentence now records isocosm's move to `channel = "stable"` (`ea43506f`, 2026-11-12); the doctrine count now reads 145 statements across 17 areas, with 133 kept as the count when written, and the unverified "within its budget" was dropped. Before the fix: 12 claims, 10 holds, 2 stale.

Holds: `4210cec` resolves in Eidetic; `crates/responsa` and `crates/responsa/examples/answer_key.rs` exist; `isocosm/design_docs/archive_docs/2026-10-22/2026-10-20_decision_links_plan.md` exists; `Code/testing/isocosm/anchor-probe-2026-10-20/` holds `isocosm.scip`, `report.md` and score files; `decay_per_tick` and `legend_floor` are in `isocosm/shared/cosmograph/src/reach.rs:75,86,127`; `crates/hagiograph/src/reckoning.rs` exists; subcommands `regen`, `check`, `lookup`, `anchors` at `crates/responsa/src/cli.rs:41-44`; no fade, fading, standing, renew or candidate in responsa's `src/`, README or examples, so "nothing built" holds; no `responsa D1` is recorded anywhere; `isocosm/rust-toolchain.toml` reads `channel = "stable"`; `isocosm/design_docs/doctrine.md` has 145 `###` statements under 17 `##` areas. The dated Finding "1,999 lines in `src/`" is now 2,208 at responsa 0.0.4; dated, so not counted.

## eidetic_docs/implementation_strategy/2026-10-30_line_ceiling_plan.md

- disposition: historical-marked
- status line: "landed. E1 and E2 (Windows) landed 2026-10-30; E3 landed 2026-11-01; E4 (eidetic adopts its own tools, D8) and E2's Linux install run landed 2026-11-02." - accurate: yes
- claims checked: 11 - holds: 11, stale: 0, unverifiable: 0

### Stale claims

- none

### Contradictions

- none

### Recommended action

- archive (open points: none; stack-wide adoption it defers to lives in Mere's house-style plan, itself archived at `mere/design_docs/archive_docs/2026-12-08/2026-10-30_house_style_plan.md`)

### Notes

Holds: the house-style plan path at line 8 exists; `crates/line-ceiling/Cargo.toml:28` and `crates/responsa/Cargo.toml:27` declare their own `[workspace]` (D5, D7); tags `line-ceiling-v0.0.1`/`responsa-v0.0.1` resolve to `7971d14` and `line-ceiling-v0.0.2`/`responsa-v0.0.2` to `dd5c115`; `f1ada1a` resolves; isocosm `19c1b719` resolves and isocosm's `.githooks/`, `scripts/line-ceiling.ps1`, `scripts/pack-json.ps1`, `line-ceiling-exceptions.txt` and `shared/responsa` are gone (E3); isocosm's remote is `merely-made/isocosm`; `crates/line-ceiling/src/tests.rs` has 11 tests (E1); `line-ceiling.toml` excludes `support/patches/` with a reason; the 20 E4 exceptions match the 15 removed by `5b805a1` plus 5 by `171f789`; `archive_docs/receipts/2026-10-30_line_ceiling_plan_receipts.md` exists. Later drift, expected in a landed plan and not counted: Eidetic's hook is now `entry: house line-ceiling` (a local system hook generated by `house hooks`), not the tagged cli install line 40 describes; `line-ceiling.toml` holds 4 exceptions, not 20; and D11's `cargo install --locked` predates D139's no-tracked-lock rule.

## eidetic_docs/implementation_strategy/2026-11-01_memory_gates_plan.md

- disposition: current
- status line: "Status (2026-12-08): in progress. D1 to D24 are answered, the last (D24) on 2026-11-15. Landed in Eidetic: P4 S1 ... Since then `b793dd1` (2026-11-13) moved muniment to redb 4, removed upgrade-on-open and refuses redb 2 files; this overtakes D8, and the ruling is pending with Mark. Open: ... (P0) ... (P1, P2, P3), the rest of P4 ... (P5) ... (P6)." - accurate: yes
- claims checked: 19 - holds: 19, stale: 0, unverifiable: 0

### Stale claims

- none

### Contradictions

- D8 (upgrade-on-open to redb v3, then a bump past 2.x) and its Progress entry (`RedbOpenOutcome`, `open_reporting`) still describe what `b793dd1` removed. The plan now says so in its status and in a note under D8; the replacing ruling is Mark's.

### Recommended action

- escalate (record the redb 4 "No migration, new format only" ruling as a memory_gates decision replacing D8, or say where it lives; write the receipt file or drop the convention for this plan; and at 1,109 lines, DOC_POLICY §8 suggests cutting a new plan from the open items)

### Notes

Fixed 2026-12-08: the status block is rewritten as "Status (2026-12-08)" with D1 to D24 answered, the landed slices and their commits, the `b793dd1` sentence and the open phases, followed by the archived plan's landed list as it was; lines 37-38 now cite `graphshell/design_docs/graphshell_docs/implementation_strategy/2026-10-28_resident_inference_plan.md` and `distillery/design_docs/implementation_strategy/2026-10-28_distillery_models_plan.md`; both ESP citations now read `distillery/crates/esp/src/embed/provider.rs:75,117,156`; the Alembic citation now reads `distillery/crates/athanor/src/alembic/workshop.rs`; the receipt sentence says the file has not been written; D8 gains an italic "Overtaken (2026-12-08)" note. D8's text and the Progress entries are unchanged. Before the fix: 19 claims, 13 holds, 6 stale, status accurate: no.

Holds: every Eidetic commit named in the status resolves (`496ad9d`, `8960601`, `c96092d`, `365f569`, `067e295`, `9dcb2c8`, `a799cdd`, `ec516fc`, `0b615d4`, `26c5efa`, `0cd9047`, `aea66e8`, `6b4ec49`); `archive_docs/2026-11-01/2026-10-11_eidetic_development_plan.md` exists; `Code/testing/eidetic/` exists; `EmbeddingEnvelopeV1::ensure_compatible` is at `crates/eidetic-core/src/models/embedding.rs:126` and `937d777` resolves; `compatibility_space()` is at `distillery/crates/esp/src/embed/provider.rs:75,117,156`; `distillery/crates/athanor/src/alembic/workshop.rs` exists; `mere/support/receipts/resident-embedding-20261020/qualification.json` exists; `mere/design_docs/2026-10-06_data_formats_brief.md` and `gemot/design_docs/moothold_docs/implementation_strategy/2026-11-01_moot_publication_plan.md` exist; `GoalRecord` at `crates/eidetic-search/src/goal.rs:163`; `suggest_tags` at `crates/eidetic-search/src/tag_suggest.rs:102`; `KeepingTier` and `PersonalTagAssertionDraftV1` at `crates/eidetic-core/src/records/suggestions.rs:24,109`; Eidetic names no `esp` dependency; `MINILM_L6_V2_MATCH_SIMILARITY_MILLI = 220` at `distillery/crates/esp/src/embed/goal_model.rs:75`; `run_traversal` at `inker/crates/fleece/src/traversal.rs:139` (the plan calls Fleece Mere's; it now lives in Inker); `8c490e23` resolves in Mere, not Eidetic; `4aaa64d` resolves; muniment's redb row is `version = "4"` (`crates/muniment/Cargo.toml:45`) and a redb 2 file maps to `StoreError::Unsupported` (`crates/muniment/src/redb_backend.rs:80`). Mere-side commits in the status were taken from the plan's Progress, not re-resolved in Mere. Not judged line by line: P0 to P3, P5 and P6 bodies and the Findings section. Whether P4's done clause (headed native receipt) is met was not settled.

## eidetic_docs/implementation_strategy/2026-11-03_source_splits_plan.md

- disposition: historical-marked
- status line: "landed 2026-11-04; H6 fifteen and H8 five additional originals qualified, leaving zero owned exceptions that day. Four owned exceptions for `crates/muniment-opfs-probe` were added later by `0227a74` (2026-11-12), when that crate arrived from Mere." - accurate: yes
- claims checked: 7 - holds: 7, stale: 0, unverifiable: 0

### Stale claims

- none

### Contradictions

- none

### Recommended action

- archive (open points: none; the four probe exceptions belong to whoever next splits `muniment-opfs-probe`)

### Notes

Fixed 2026-12-08: the status is now dated 2026-12-08 and names the four exceptions `0227a74` added; the H6 path list now carries `crates/luggage/src/install.rs` and `crates/luggage/src/updater.rs`, which `5b805a1` retired but the list omitted, so the list (15) matches "fifteen" at lines 44, 72 and 75. The counts were left at fifteen rather than cut to thirteen, because fifteen is what `5b805a1` retired. Before the fix: 7 claims, 6 holds, 1 stale, and one internal contradiction.

Holds: `archive_docs/receipts/2026-11-03_source_splits_plan_receipts.md` exists; `5b805a1` removed 15 exception entries and `171f789` the remaining 5; every listed original still in place fits the ceiling (largest `crates/stickleback/src/drop.rs` at 592); moved originals fit too (`crates/portolan/src/commit.rs` 392, `spine.rs` 389, after the chartulary split); `eidetic-recall.rs` and `lexical_ngram_recall.rs` left for ESP, as DOC_README line 10 records; `crates/luggage` is gone; the five H8 originals are 473 to 546 lines; `line-ceiling.toml` holds exactly the four probe exceptions; Mere's house-style plan is archived at `mere/design_docs/archive_docs/2026-12-08/2026-10-30_house_style_plan.md`.

## eidetic_docs/implementation_strategy/2026-12-02_house_fleet_and_resolved_plan.md

- disposition: historical-marked
- status line: "landed (`76194c5`). Four decisions answered (`house-fleet-and-resolved D1` to `D4`)." - accurate: yes
- claims checked: 12 - holds: 11, stale: 0, unverifiable: 1

### Stale claims

- none

### Contradictions

- none

### Recommended action

- archive (open points: none)

### Notes

Holds: `76194c5` resolves and touches every file the plan names; `crates/house/build.rs` exists and `--version`/`-V`/`version` is matched at `crates/house/src/lib.rs:41`; `-s ours` note merges at `crates/house/src/resolved.rs:276,315`; `cargo generate-lockfile` at `resolved.rs:201`; `--sync [--family-dir DIR]` at `crates/house/src/hooks.rs:4`; the file filter on `dependency-bans`, `convergence{{n}}` and `house-patches` at `crates/house/src/template.yaml:53,61,69`; `HostKeyAlias` grouping, `BatchMode=yes` and `~/.cache/house-fleet/eidetic` in `crates/house/src/fleet/ssh.rs:15-176`; the Windows `house.old.exe` rename at `crates/house/src/fleet.rs:141-147`; `crates/house/Cargo.toml:4` is `0.0.13`; `crates/house/tests/resolved.rs` and `src/hooks/tests.rs` exist; `fleet.rs` 470, `resolved.rs` 402 and `hooks.rs` 513 lines, under the ceiling; line 5's "all 25 family repositories" agrees with the convergence plan's P3 roster (22 repositories carry a `# house hooks` header; Emblem, Genet and Rtc carry hand-written files with a `house` convergence entry). Unverifiable locally: the live fleet run results (which hosts updated to `house 0.0.13 (76194c5)`), since they are on other machines. The `resolved.rs:153` reference in Findings is the pre-change line, as the dated finding implies.
