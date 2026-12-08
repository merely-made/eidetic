# Batch 1 - root docs and landed plans

Written 2026-12-08 against Eidetic `main` `2c393e1` and live sibling checkouts under `Code/repos`. Protocol: `mere/support/doc-audit/d2/PROTOCOL.md`.

| doc | disposition | status accurate | claims | holds | stale | unverifiable |
| --- | --- | --- | --- | --- | --- | --- |
| DOC_POLICY | current | yes | 7 | 6 | 1 | 0 |
| DOC_README | current | n/a | 17 | 11 | 6 | 0 |
| eidetic_docs/implementation_strategy/2026-10-23_responsa_plan | current | yes | 12 | 10 | 2 | 0 |
| eidetic_docs/implementation_strategy/2026-10-30_line_ceiling_plan | historical-marked | yes | 11 | 11 | 0 | 0 |
| eidetic_docs/implementation_strategy/2026-11-01_memory_gates_plan | current | no | 19 | 13 | 6 | 0 |
| eidetic_docs/implementation_strategy/2026-11-03_source_splits_plan | historical-marked | yes | 7 | 6 | 1 | 0 |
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
- claims checked: 17 - holds: 11, stale: 6, unverifiable: 0

### Stale claims

- Line 4 cites `murm/design_docs/2026-10-28_transport_consolidation_plan.md`, T7; that path is absent, and the plan (with T7 landed) is `retinue/design_docs/2026-10-28_transport_consolidation_plan.md:3,147`.
- Line 52 cites `mere/design_docs/mere_docs/implementation_strategy/2026-10-31_distillery_extraction_plan.md`; absent in Mere, the plan is `distillery/design_docs/implementation_strategy/2026-10-31_distillery_extraction_plan.md` (Mere keeps only `archive_docs/receipts/2026-10-31_distillery_extraction_plan_receipts.md`).
- Line 25 describes the memory gates plan as "a draft awaiting review" with P4's remainder "next"; the plan's own Progress records S1, S3, S4's Eidetic half, S5's lexical path, S6a and D8 phase 1 landed and D1 to D24 answered (see that record).
- Line 28 says convergence "P0 to P2 are built ... adoption elsewhere is next"; `2026-11-30_convergence_plan.md:3-5` says P0 to P3 are done (adopted in all 25 repositories) and P4's weekly run is next.
- Line 29 says the portolan plan is "a draft awaiting review; nothing built ... twelve forks open"; `crates/portolan`, `crates/hodograph`, `crates/quadstore` and `crates/fieldbook` exist since `6596eea` (2026-11-12), `crates/chartulary/src/lib.rs` is a re-export shim, and `2026-11-12_portolan_plan.md:3-5` says the forks are answered and P1 is built.
- Line 73 says "zero owned exceptions remain"; `line-ceiling.toml` holds four owned exceptions (`crates/muniment-opfs-probe/src/fault.rs`, `opfs_backend.rs`, `worker.rs`, `web/probe.js`, 633 to 1,385 lines) added by `0227a74` (2026-11-12).

### Contradictions

- Line 31 (line-ceiling: "H6 retires fifteen") and line 73 (source splits: "zero owned exceptions remain") are consistent with each other but both predate `0227a74`; neither mentions the probe exceptions.

### Recommended action

- fix-refs (line 4 -> `retinue/design_docs/2026-10-28_transport_consolidation_plan.md`; line 52 -> `distillery/design_docs/implementation_strategy/2026-10-31_distillery_extraction_plan.md`)
- update-status (lines 25, 28, 29 to match their plans' Status and Progress; line 73 to name the four `muniment-opfs-probe` exceptions)

### Notes

Holds: the index lists all 19 active docs under `eidetic_docs/` plus a pointer to `DOC_POLICY.md`; `PROJECT_DESCRIPTION.md` is absent as line 8 says; `eidetic-search` keeps only `GoalEmbedder` (`crates/eidetic-search/src/goal_model.rs:50`) and no Eidetic manifest names `esp`; `distillery/crates/esp` exists; Mere's `2026-10-28_workspace_hygiene_plan.md`, `2026-10-28_family_promotion_plan.md`, archived `2026-10-19_family_promotion_plan.md`, `2026-11-06_cycle_breaks_plan.md`, `2026-11-07_engine_split_plan.md` and `2026-11-12_declared_lens_plan.md` exist; `crates/state-witness` and `crates/framing` exist and Mere `0adc6b1dc` resolves; `crates/eidetic-core/src/pack/mere-pack-2.cddl` exists and `Code/crates/cose-examples` resolves `53c9d634`; house fleet `76194c5` resolves; the responsa entry's "nothing built" holds; the fleet-facts entry's "nothing built" and "Luggage deleted" hold (`crates/luggage` absent, no fleet-facts crate). Both archive entries exist. The convergence and portolan plans are judged in other batches; only this index's summaries of them are judged here.

## eidetic_docs/implementation_strategy/2026-10-23_responsa_plan.md

- disposition: current
- status line: "plan; nothing built. Opened when isocosm's decision-links plan was archived, to hold the two points it left owed to this tool. responsa 0.0.1 (eidetic `4210cec`) does neither." - accurate: yes
- claims checked: 12 - holds: 10, stale: 2, unverifiable: 0

### Stale claims

- Line 66 says "Isocosm's pin is `1.99.1` (`rust-toolchain.toml`)"; `isocosm/rust-toolchain.toml` now reads `channel = "stable"`, changed by isocosm `ea43506f` (2026-11-12).
- Line 96 says isocosm's doctrine "holds 133 statements across 17 areas"; `isocosm/design_docs/doctrine.md` now has 145 `###` statements under 17 `##` areas.

### Contradictions

- A1 (lines 66-68) says the first answer-key rerun is "the next bump of any consumer's pin". Isocosm's pin moved from `1.99.1` to `stable` on 2026-11-12 (`ea43506f`) and the Progress log (lines 116-119) records no rerun and no finding.

### Recommended action

- update-status (line 66: record isocosm's move to the stable channel)
- escalate (whether tracking `stable` counts as A1's toolchain bump, so the owed answer-key rerun is due now, or A1's trigger needs restating for repositories on a floating channel)

### Notes

Holds: `4210cec` resolves in Eidetic; `crates/responsa` and `crates/responsa/examples/answer_key.rs` exist; `isocosm/design_docs/archive_docs/2026-10-22/2026-10-20_decision_links_plan.md` exists; `Code/testing/isocosm/anchor-probe-2026-10-20/` holds `isocosm.scip`, `report.md` and score files; `decay_per_tick` and `legend_floor` are in `isocosm/shared/cosmograph/src/reach.rs:75,86,127`; `crates/hagiograph/src/reckoning.rs` exists; subcommands `regen`, `check`, `lookup`, `anchors` at `crates/responsa/src/cli.rs:41-44`; no fade, fading, standing, renew or candidate in responsa's `src/`, README or examples, so "nothing built" holds; no `responsa D1` is recorded anywhere. The dated Finding "1,999 lines in `src/`" is now 2,208 at responsa 0.0.4; dated, so not counted. Last touched 2026-11-01 (a mechanical commit); opened 2026-10-23.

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
- status line: "2026-11-01: plan, a draft awaiting review. Cut from `2026-10-11_eidetic_development_plan.md`, archived whole in `../../archive_docs/2026-11-01/` (D1). ... Open: the capability ledger (P0), the encounter, admission and capture gates ... (P1, P2, P3), P4's remainder, which is next (D2), headed browser qualification (P5) and storage, custody, retention and exchange (P6)." - accurate: no
- claims checked: 19 - holds: 13, stale: 6, unverifiable: 0

### Stale claims

- Status (lines 3-16) says "plan, a draft awaiting review" with P4's remainder next; Progress records S1 (`496ad9d`), S4's Eidetic half (`c96092d`), D8 phase 1 (`26c5efa`, `0cd9047`), S3 (`365f569`, `067e295`), S5's lexical path, S6a (`9dcb2c8` and three more) and the ESP move landed, D1 to D24 answered, last on 2026-11-15 (lines 472-652, 848-1092); all cited Eidetic commits resolve.
- Line 48 names `archive_docs/receipts/2026-11-01_memory_gates_plan_receipts.md` as this plan's receipt file; it does not exist, though Progress records runs (the MiniLM run, `067e295`, line 915).
- Lines 100 and 676 cite `esp/crates/esp/src/embed/provider.rs:75,117,156`; no `esp` repository exists, and `compatibility_space()` is at `distillery/crates/esp/src/embed/provider.rs:75,117,156`.
- Line 119 cites `mere/crates/distillery/alembic/src/workshop.rs`; absent, the workshop is `distillery/crates/athanor/src/alembic/workshop.rs`.
- Lines 37-38 cite `mere/design_docs/mere_docs/implementation_strategy/2026-10-28_resident_inference_plan.md` and `2026-10-28_distillery_models_plan.md` there; both absent in Mere, now `graphshell/design_docs/graphshell_docs/implementation_strategy/2026-10-28_resident_inference_plan.md` and `distillery/design_docs/implementation_strategy/2026-10-28_distillery_models_plan.md`.
- D8 (lines 524-531) rules upgrade-on-open to redb v3 before a bump past 2.x, and Progress (lines 861-867) says `RedbBackend::open` upgrades v2 files and `open_reporting` returns `RedbOpenOutcome`; Eidetic `b793dd1` (2026-11-13, "No migration, new format only", Mark) moved muniment to redb 4 (`crates/muniment/Cargo.toml:45`), removed the upgrade module, `RedbOpenOutcome` and `open_reporting`, and refuses a redb 2 file (`crates/muniment/src/redb_backend.rs:80`).

### Contradictions

- The Status block (lines 3-16, "draft awaiting review") contradicts the Decisions (D1 to D24, all answered) and Progress sections of the same plan.
- D8 and its phase 2 plan contradict the later ruling carried in `b793dd1`'s commit message; the plan records neither the ruling nor the change.

### Recommended action

- update-status (to in progress, naming what landed in P4 and D8 phase 1, and what remains open in P0 to P3, P5, P6 and P4's done clause)
- fix-refs (lines 100 and 676 -> `distillery/crates/esp/src/embed/provider.rs`; line 119 -> `distillery/crates/athanor/src/alembic/workshop.rs`; lines 37-38 -> the graphshell and distillery plan paths above)
- escalate (record the redb 4 "No migration, new format only" ruling as a memory_gates decision replacing D8, or say where it lives; create the named receipt file or drop the reference; and at 1,092 lines, DOC_POLICY §8 suggests cutting a new plan from the open items)

### Notes

Holds: `archive_docs/2026-11-01/2026-10-11_eidetic_development_plan.md` exists; `Code/testing/eidetic/` exists; `EmbeddingEnvelopeV1::ensure_compatible` is at `crates/eidetic-core/src/models/embedding.rs:126` and `937d777` resolves; `mere/support/receipts/resident-embedding-20261020/qualification.json` exists; `mere/design_docs/2026-10-06_data_formats_brief.md` and `gemot/design_docs/moothold_docs/implementation_strategy/2026-11-01_moot_publication_plan.md` exist; `GoalRecord` at `crates/eidetic-search/src/goal.rs:163`; `suggest_tags` at `crates/eidetic-search/src/tag_suggest.rs:102`; `KeepingTier` and `PersonalTagAssertionDraftV1` at `crates/eidetic-core/src/records/suggestions.rs:24,109`; Eidetic names no `esp` dependency; `MINILM_L6_V2_MATCH_SIMILARITY_MILLI = 220` at `distillery/crates/esp/src/embed/goal_model.rs:75`; `run_traversal` exists at `inker/crates/fleece/src/traversal.rs:139` (the plan calls Fleece Mere's; it now lives in Inker); `8c490e23` resolves in Mere, not Eidetic (the plan does not name its repository); `4aaa64d` resolves. Not judged line by line: P0 to P3, P5 and P6 bodies and the Findings section. Whether P4's done clause (headed native receipt) is met was not settled; no headed receipt was located.

## eidetic_docs/implementation_strategy/2026-11-03_source_splits_plan.md

- disposition: historical-marked
- status line: "landed; H6 fifteen and H8 five additional originals qualified; zero owned exceptions remain." - accurate: yes
- claims checked: 7 - holds: 6, stale: 1, unverifiable: 0

### Stale claims

- Line 3, "zero owned exceptions remain", held on 2026-11-04 (`171f789` emptied the list) but `0227a74` (2026-11-12) added four owned exceptions for `crates/muniment-opfs-probe` to `line-ceiling.toml`.

### Contradictions

- Lines 44, 72 and 75 say fifteen paths form the H6 batch and fifteen exceptions retired, but "Selected original paths" (lines 56-68) lists 13; `5b805a1` also retired `crates/luggage/src/install.rs` and `crates/luggage/src/updater.rs`, which the list omits (Luggage has since been deleted).

### Recommended action

- archive (open points: none; the four probe exceptions belong to whoever next splits `muniment-opfs-probe`)

### Notes

Holds: `archive_docs/receipts/2026-11-03_source_splits_plan_receipts.md` exists; `5b805a1` removed 15 exception entries and `171f789` the remaining 5; every listed original still in place fits the ceiling (largest `crates/stickleback/src/drop.rs` at 592); moved originals fit too (`crates/portolan/src/commit.rs` 392, `spine.rs` 389, after the chartulary split); `eidetic-recall.rs` and `lexical_ngram_recall.rs` left for ESP, as DOC_README line 10 records; the five H8 originals are 473 to 546 lines; Mere's house-style plan is archived at `mere/design_docs/archive_docs/2026-12-08/2026-10-30_house_style_plan.md`. The status is dated 2026-11-04 and its "landed" holds; the exception count is the one drift.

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
