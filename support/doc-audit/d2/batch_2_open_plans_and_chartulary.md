# Batch 2 - open plans and chartulary

Written 2026-12-08 against Eidetic `main` `2c393e1` and live sibling checkouts under `Code/repos`. Protocol: `mere/support/doc-audit/d2/PROTOCOL.md`.

| doc | disposition | status accurate | claims | holds | stale | unverifiable |
| --- | --- | --- | --- | --- | --- | --- |
| eidetic_docs/implementation_strategy/2026-11-12_portolan_plan | current | no | 17 | 14 | 3 | 0 |
| eidetic_docs/implementation_strategy/2026-11-30_convergence_plan | current | no | 17 | 14 | 1 | 2 |
| eidetic_docs/implementation_strategy/2026-12-02_fleet_facts_plan | current | yes | 14 | 12 | 2 | 0 |
| eidetic_docs/research/2026-11-05_browser_storage_posture_brief | historical-unmarked | no | 14 | 7 | 6 | 1 |
| eidetic_docs/technical_architecture/2026-07-08_chartulary_g0 | historical-marked | yes | 9 | 8 | 1 | 0 |
| eidetic_docs/technical_architecture/2026-07-08_chartulary_g1 | historical-marked | yes | 8 | 7 | 1 | 0 |
| eidetic_docs/technical_architecture/2026-07-08_chartulary_g2 | historical-marked | yes | 10 | 7 | 3 | 0 |
| eidetic_docs/technical_architecture/2026-11-09_chartulary_g3_quads | historical-unmarked | no | 13 | 9 | 4 | 0 |

## eidetic_docs/implementation_strategy/2026-11-12_portolan_plan.md

- disposition: current
- status line: "in progress. The twelve forks are answered (D3 to D15); P0 is done; P1 is built in the `eidetic-portolan` worktree, unpushed. P2 (land on main, then Mark publishes) is next." - accurate: no
- claims checked: 17 - holds: 14, stale: 3, unverifiable: 0

### Stale claims

- Status (line 4) says P1 is built in a worktree, unpushed. The split landed on main as `6596eea` (2026-11-12, "Split chartulary into portolan, hodograph, quadstore and fieldbook"); `crates/portolan`, `crates/hodograph`, `crates/quadstore` and `crates/fieldbook` are workspace members and `crates/chartulary/src/lib.rs` is the shim.
- Status (lines 4-5) says P2 is next. P2's publish is done: the local crates.io index cache lists `portolan` 0.1.0 and 0.2.0, `hodograph` 0.1.0 and 0.1.1, `quadstore` 0.1.0, `fieldbook` 0.1.0. P3 is also mostly done: `mere/Cargo.toml:52-54` takes hodograph, portolan and quadstore; across the 13 consumer repos only `cleromancy/core/Cargo.toml:84` and `woodshed/validation/relationship-recipe/Cargo.toml:41` still name `chartulary` as a dependency (the git shim, for registry eidetic 0.0.3).
- Progress (line 585) ends at "P1 built, unpushed". It records nothing for the landing, the publishes, the P3 consumer commits, or portolan's later move to 0.2.0 and its `rpds` dependency (`crates/portolan/Cargo.toml`, `102c1cd`, `4f3fc7f`).

### Contradictions

- Cross-doc: `design_docs/DOC_README.md:29` describes this plan as "a draft awaiting review; nothing built" with "twelve forks open". The plan says the forks were answered and P1 was built, and the tree shows P1 to P3 landed.

### Recommended action

- update-status (P1 landed at `6596eea`; P2 published; P3 done apart from the two shim rows named above; P4 to P6 open) and add Progress entries for them; fix the `DOC_README.md:29` entry.

### Notes

Holds: 10,190 source lines plus a 157-line example at `1371574` (10,347 `.rs` lines under `crates/chartulary` at that commit, the example included); Eidetic `1371574` and Mere `fa938d92c` both exist; `coupling.rs:51` at `1371574` names the nonexistent `REL_VOCAB`; `quads/index.rs:177` was `QuadIndex::apply` at `1371574` and still is in `crates/quadstore/src/index.rs:177`; `CLASS_FACET = "chartulary.class"` at `crates/portolan/src/content_class.rs:33` (D12 held), with `"chartulary.class/v1"` still at `knot-editor/crates/knot-editor/src/content_classes.rs:57` and `turnstone/src/content_classes.rs:97`; the shim is 0.3.2 with exactly the four `pub use` lines in the plan; hodograph depends on serde, rkyv and slotmap only; quadstore has no dependencies; fieldbook takes serde and uuid only; portolan has no rkyv or slotmap; the quads rdf test moved to `crates/portolan/tests/quadstore_rdf.rs` with quadstore as a path dev-dependency (D7); `TransitionKind` has ten variants in `crates/hodograph/src/lib.rs:138`; `eidetic-core` and `servitor` depend on portolan; the first versions were 0.1.0 (D13). P4 is open as it should be: Eidetic's `Cargo.toml:11,111,144` still carry the shim and its patch rows. P5 is open: the G0 to G3 docs still describe chartulary (see their records). P6 was not checked against crates.io. Outside the repo: the naming ledger memory (`reference_naming_ledger.md:1060-1061`) still calls the four names "unclaimed until published", though P2's done-condition asks for the ledger to record them. Line refs in the dated Findings (e.g. Mere `engine/src/dataset/refresh.rs:141`, now `:202`) have drifted, which is expected for a dated measurement and is not counted.

## eidetic_docs/implementation_strategy/2026-11-30_convergence_plan.md

- disposition: current
- status line: "in progress (Mark: "We can do the plan"). Nine forks are answered (D1 to D9). P0 to P3 are done: every family repository runs the convergence hook and carries its watch list (see Progress). P4's weekly session is scheduled and its first run is next." - accurate: no
- claims checked: 17 - holds: 14, stale: 1, unverifiable: 2

### Stale claims

- Status (line 4) says P4's first run is next. The scheduled sweep has already run and pushed: "duplicates: the weekly watch list" commits on 2026-11-30 20:54 (Eidetic `3258726`, the inaugural run D9 asked for) and on Sunday 2026-12-06 at 06:08 and 06:10 Eastern (Eidetic `b3476fc`, Genet `244a7bc27f7`). Progress has no P4 entry.

### Contradictions

- Status says "Nine forks are answered (D1 to D9)", but the Decisions section runs to D24 (D24 dated 2026-12-04). The status was not refreshed as decisions were added.

### Recommended action

- update-status (D1 to D24 answered; P4's scheduled run has pushed on 2026-11-30 and 2026-12-06) and add a P4 Progress entry that says whether the done-condition's device-version check was met.

### Notes

Holds: `crates/house/src/convergence.toml` grants `accesskit` 0.24.1 (Turnstone), `winit` 0.30.13 (Isocosm `eponym`, `mesocosm`) and the three wgpu-graft framework grants, with no `uuid` grant left (matches the 2026-12-07 entries); `house convergence` reads `cargo tree --prefix depth --format {p}` (`convergence.rs:238-241`) and runs the other bans with `-A duplicate` (`convergence.rs:401`); `house duplicates` shells out to `curl` (`duplicates.rs:294`); `semver` is in `crates/house/Cargo.toml:24`; `house hooks` renders the convergence pass (`hooks.rs:340-343`; Eidetic `.pre-commit-config.yaml:24-36`); Eidetic carries four `duplicates.toml` files and no `deny.toml`; all 25 named repositories' `.pre-commit-config.yaml` run `house convergence`; exactly seven `deny.toml` files remain (dramatis, genet, graphshell/host, mere, murm, retinue, turnstone); every cited commit resolves (`955c134`, Mere `9a23c1e02` and `9b6e1679d`, Turnstone `5b7f32c6`, Graphshell `c7b19d2c`, Errand `237685cf`, Genet `45ba6ef587e` and `df4676d20c9`, Woodshed `f508d4aa` and `fe2dda3a`, Cleromancy `8ce98d5`, Distillery `c8a459b`, wgpu-weld `84864e6`, wgpu-graft `9863cac`; `cebd868` is an Eidetic commit, "house: retire Isocosm's winit grant"); `wgpu-cue/Cargo.toml:23` holds `wgpu = "30.0.2"` (D24); `genet/components/media/controller` exists (D15); the Mere one-version plan and the house-fleet plan links resolve. Unverifiable locally: P4's done-condition that every answering device reports the laptop's `house` version, and the open question's claim (line 428) that Y-PC has `gcc` and all six machines run `prek` 0.5.12, both on other fleet machines.

## eidetic_docs/implementation_strategy/2026-12-02_fleet_facts_plan.md

- disposition: current
- status line: "a draft, nothing built, and cut back by `fleet-facts D7`: Luggage is deleted, P5 is withdrawn, and no account is made for reports or updates. Whether the rest is built is Mark's to say; it is not scheduled. Seven decisions (`fleet-facts D1` to `D7`)." - accurate: yes
- claims checked: 14 - holds: 12, stale: 2, unverifiable: 0

### Stale claims

- Open items (line 45) says "Murm takes four crates from `eidetic.git`". `murm/Cargo.toml:24-26` takes three (`muniment`, `stickleback`, `mere-proofs`); `luggage` left with D7. The dated Finding at line 92 says the same and is history.
- Findings (line 56) cite `dramatis/crates/personae/src/carry/mod.rs:368`, `:392` and `dramatis/crates/dramatis/src/view.rs:77`. At Dramatis `b0b2fce` these are `DeviceRecord` at `carry/mod.rs:403`, `DeviceRoster.revoked` at `:387`, and `DeviceView` at `view.rs:64`.

### Contradictions

- D7 (line 37) withdraws the restricted report account and the invariant that actuation goes through fixed-verb restricted accounts. But the Target shape and phases still assume them: Cohort (line 153, "Luggage is the actuator already installed"), Carriage SSH (line 181, the push to "a restricted account whose forced command accepts exactly one size-capped frame"), Invariants (line 201, "Actuation goes through fixed-verb restricted accounts, as Luggage does today"), Edge cases (line 208), and P6 (lines 241-242, "the SSH adapter with its report account" and "the report account refuses the ordinary SSH key"). D7 marks only the Findings as history.

### Recommended action

- fix-refs (`carry/mod.rs:403`, `:387`, `view.rs:64`; Murm takes three Eidetic crates). Then escalate: P6's SSH carriage and done-condition were built on the report account that D7 withdrew, so how the SSH push works without that account (or whether there is a push at all) is Mark's to rule before the Target shape, Invariants and P6 are rewritten.

### Notes

Holds: no `fleet-facts` or `luggage` crate in `crates/`, and the tag `save-2026-12-04` exists; `Target` at `crates/house/src/fleet/ssh.rs:12`, `HostProbe` at `:23`, and `probe_target` in the same file (`:162`); `Record` at `crates/house/src/remote/record.rs:179`; `be8b350`, `3c38baf`, `f8e48aa`, `4601ed5` and `0bcaf2e` all resolve with matching subjects; `house` has 8 dependencies (`crates/house/Cargo.toml:14-24`); the workspace takes `identity` from Dramatis (`Cargo.toml:40`); `HolderNode::agree(key: [u8; 32], retention)` at `murm/crates/holder/src/node.rs:105`; `HostKeyAlias` appears in no `.rs` file in dramatis or murm; `crates/house/src/watch/sys.rs` exists; the Dramatis SSH CA and fleet custody plans, `mere/design_docs/2026-10-06_data_formats_brief.md`, and the archived device pairing plan at `mere/design_docs/archive_docs/2026-10-28/` all exist. The house line count in the 2026-12-03 Findings (9,675) is now 9,711; that is a dated measurement and is not counted.

## eidetic_docs/research/2026-11-05_browser_storage_posture_brief.md

- disposition: historical-unmarked
- status line: "brief, unreviewed. Read-only research; no repo file touched. Mere files read from fetched `merely-made/mere` main (FETCH_HEAD); Eidetic from local main (`1da8d5a`)." - accurate: no
- claims checked: 14 - holds: 7, stale: 6, unverifiable: 1

### Stale claims

- Status says "unreviewed". Decisions 1, 2 and 7 were answered the same day as memory-gates D7, D6 and D8 (`2026-11-01_memory_gates_plan.md:511-529`), and those rulings cite this brief.
- Every Graphshell path (lines 10, 15-18, 21) is under `mere/ports/graphshell`, which no longer exists. The port now lives at `turnstone/ports/graphshell`, with `WRITER_LOCK` at `web/extension-profile.js:29` (the brief says `:27`) and `observe_local` at `src/app.rs:146`.
- Line 10 says the read-only handle "is not yet wired in", and the recommendation (lines 49, 51) asks for it. `turnstone/ports/graphshell/src/web_tree/product.rs:236` passes `backend.read_only()` to the follower; memory-gates Progress (line 880) records the build on 2026-11-05.
- Line 40 says "Production is 2.6.3". `crates/muniment/Cargo.toml:44-45` takes redb `"4"` (`b793dd1`, 2026-11-13, "muniment on redb 4; a redb 2 file is refused, not migrated"). That also overtakes decision 7.
- Muniment line refs have drifted: `read_only` is at `crates/muniment/src/indexeddb_backend.rs:172` (the brief says `:91-107`), `RedbBackend::transact` at `redb_backend.rs:178` (`:150-175`), and the trait's `transact` at `backend.rs:146` (`:136`).
- The memory-gates line refs (line 6 and §B and §C: `:178`, `:205`, `:286`, `:311-373`, `:365-372`) no longer match a 1,092-line plan. P1 is at `:223`, "Concurrent independent writers" at `:250`, P5 at `:331`, and P6 at `:356`.

### Contradictions

- Cross-doc: memory-gates D6 to D8 call the brief's decisions answered, while the brief and `DOC_README.md:38` still call it "brief, unreviewed". Memory-gates D8 (migrate native redb through `upgrade()`) is itself overtaken by `b793dd1`, which refuses a redb 2 file; that belongs to the memory-gates plan's record, not this one.

### Recommended action

- mark-historical (add a banner: decisions 1, 2 and 7 answered by memory-gates D7, D6 and D8 on 2026-11-05; the follower read-only wiring was built; the Graphshell port moved to `turnstone/ports/graphshell`; muniment has been on redb 4 since `b793dd1`), and update `DOC_README.md:38` to match.

### Notes

Holds: Eidetic `1da8d5a` exists; the writer-lock constant `"graphshell.local-profile.writer.v1"` exists (now in Turnstone); `IndexedDbBackend::read_only` exists; `crates/muniment-opfs-probe` exists with `worker.rs` and has no `transact` in its backends; `mere/design_docs/archive_docs/2026-10-06_completed_plans/2026-08-22_redb_opfs_feasibility_plan.md`, `mere/design_docs/archive_docs/2026-10-28/2026-10-09_resident_host_implementation_plan.md` and `mere/design_docs/mere_docs/implementation_strategy/2026-11-04_application_experience_plan.md` exist; `observe_local` exists. Unverifiable offline: the MDN compatibility statements and the redb CHANGELOG readings in §B.4 and §C.1-2. Not settled: decisions 3 to 6 (service worker, Safari precondition, range-scan pricing, OPFS `transact`) have no ruling that cites this brief. Outside this record: `2026-11-01_memory_gates_plan.md:721-723` still cites `mere/ports/graphshell/web/extension-profile.js:27` and says followers do not yet hold `read_only()`.

## eidetic_docs/technical_architecture/2026-07-08_chartulary_g0.md

- disposition: historical-marked
- status line: "G0 landed. The canonical program plan lives in mere: `design_docs/mere_docs/technical_architecture/2026-07-08_generic_graph_substrate_plan.md` (phases, decisions, the wider stack). This doc records what the G0 cut is and the choices made in it." - accurate: yes
- claims checked: 9 - holds: 8, stale: 1, unverifiable: 0

### Stale claims

- Line 4 says the canonical program plan "lives in mere" at `design_docs/mere_docs/technical_architecture/2026-07-08_generic_graph_substrate_plan.md`. It is archived at `mere/design_docs/archive_docs/2026-10-28/2026-07-08_generic_graph_substrate_plan.md`.

### Contradictions

- none

### Recommended action

- fix-refs (substrate plan -> `mere/design_docs/archive_docs/2026-10-28/2026-07-08_generic_graph_substrate_plan.md`). Portolan P5 under portolan D14 also commits to updating this text to name `portolan`, keeping the file name.

### Notes

Holds (now in `crates/portolan/src`): `Graph<N: Identified, E>` over `StableGraph` (`graph.rs:32-33`); the six capability traits (`caps.rs:41-138`); `nodes_tagged` and `out_edges_of_class` (`graph.rs:220`, `:229`); `Container` and `Relation` (`container.rs:57`, `:235`), with `Container<Id = String, A = Address>` keeping `String` as the default identity; `RelationClass::Semantic` and `App { family: String, kind: u16 }` (`taxonomy.rs:33-38`); `REL_NS = "urn:chart:rel:"` (`taxonomy.rs:29`); muniment as a `default-features = false` workspace dependency (`Cargo.toml:38`) supplying `Hash` (`container.rs:18`). The file names `caps.rs`, `container.rs` and `taxonomy.rs` are chartulary's at G0 and portolan's now. That is expected in a dated record and is not counted. The "9 tests" figure is G0-era and was not recounted.

## eidetic_docs/technical_architecture/2026-07-08_chartulary_g1.md

- disposition: historical-marked
- status line: "G1 landed. Follows G0 (`2026-07-08_chartulary_g0.md`). Canonical program plan in mere: `design_docs/mere_docs/technical_architecture/2026-07-08_generic_graph_substrate_plan.md`." - accurate: yes
- claims checked: 8 - holds: 7, stale: 1, unverifiable: 0

### Stale claims

- Line 5's canonical program plan pointer is stale. The plan is archived at `mere/design_docs/archive_docs/2026-10-28/2026-07-08_generic_graph_substrate_plan.md`.

### Contradictions

- none

### Recommended action

- fix-refs (substrate plan archive path). When portolan P5 updates the text, also note the two later changes listed under Notes.

### Notes

Holds (in `crates/portolan/src`): the four `GraphEdit` variants with `Connect { id, from, to, edge }` (`spine/materialize.rs:14-103`); `GraphLog` (`spine.rs:53`); the single `apply_edit` (`spine/materialize.rs:12`); `snapshot`, `load_full` and `load_checkpointed` (`spine.rs:252`, `:301`, `:342`); `Graph::incident_edges` (`graph.rs:180`); `next_edge` (`spine.rs:67`). Not counted, because they are the G1 record and code moved on afterwards: `EdgeId` is no longer a bare `u64` but `EdgeId { writer: WriterId, counter: u64 }` (`edit.rs:63-68`), and the log the spine appends to is now muniment's `Journal<T>` (`crates/muniment/src/journal/log.rs:30`; `spine.rs:7-11`), not a `Codicil`. The "13 tests" figure was not recounted.

## eidetic_docs/technical_architecture/2026-07-08_chartulary_g2.md

- disposition: historical-marked
- status line: "G2 landed. Follows G1 (`2026-07-08_chartulary_g1.md`). The lineage crate `stemma` was founded separately (now `crates/eidetic/chartulary/src/stemma`, G2a). This doc records the fork-and-derivation half (G2b) that lives in chartulary and codicil." - accurate: yes
- claims checked: 10 - holds: 7, stale: 3, unverifiable: 0

### Stale claims

- Line 5 says stemma is "now `crates/eidetic/chartulary/src/stemma`". No `crates/eidetic/` exists in this repository. Stemma is the crate `crates/hodograph/src` (portolan D2), and chartulary is a re-export shim (`crates/chartulary/src/lib.rs`).
- Line 17 says the codicil fork is "now `crates/eidetic/eidetic-core/src/codicil.rs`". That prefix does not exist, and `crates/eidetic-core/src/codicil.rs:50` is a different `Codicil`, an immutable envelope. The log fork is `Journal::fork(new_id: LogId)` at `crates/muniment/src/journal/log.rs:193`, with `Provenance { source, at }` at `crates/muniment/src/journal/fork.rs:37`.
- Lines 7-8 have the same stale canonical program plan pointer as G0 and G1 (archived at `mere/design_docs/archive_docs/2026-10-28/`).

### Contradictions

- none

### Recommended action

- fix-refs (`crates/hodograph/src`; `crates/muniment/src/journal/log.rs` and `fork.rs`; substrate plan archive path), as part of portolan P5.

### Notes

The status line's "landed" holds. Its embedded "now" path is the first stale claim above. Holds: `Provenance { source, at }` and `fork(new_id)` (muniment, as above); `GraphLog::fork` (`crates/portolan/src/spine/materialize.rs:305`); `provenance()` and `derivations(node)` (`crates/portolan/src/spine.rs:192`, `:198`); `GraphEdit::Derive { node, from }` (`spine/materialize.rs:138`); `DerivationRecord` (`crates/portolan/src/edit.rs:155`) with `CopiedFrom`, `ClippedFrom`, `GeneratedFrom` and `TranslatedFrom` (`edit.rs:138-147`); `LogId` and `Provenance` re-exported from portolan (`lib.rs:93`). The "15 tests" figure was not recounted.

## eidetic_docs/technical_architecture/2026-11-09_chartulary_g3_quads.md

- disposition: historical-unmarked
- status line: "G3 landed on main on 2026-11-10 (`60f3d60`); `QuadIndex::apply`, P4 of the plan below, was added on a branch on 2026-11-12 and is not yet on main." - accurate: no
- claims checked: 13 - holds: 9, stale: 4, unverifiable: 0

### Stale claims

- Status (line 4) says `QuadIndex::apply` "is not yet on main". `9992ab7` ("chartulary 0.3.1: QuadIndex::apply maintains the quad index in place") and `6cdc567` (removed rows, tombstones) are both ancestors of `2c393e1`, and `apply` is at `crates/quadstore/src/index.rs:177`.
- Line 8 describes "the module `chartulary::quads`". It is now the crate `quadstore` (`crates/quadstore/src`, portolan D4), and `chartulary::quads` survives only as the shim alias `pub use quadstore as quads` (`crates/chartulary/src/lib.rs`).
- Line 21 cites the tests at `crates/chartulary/src/quads/tests.rs`, which is now `crates/quadstore/src/tests.rs` (with `apply_tests.rs` beside it). `examples/quads_apply.rs` is `crates/quadstore/examples/quads_apply.rs`.
- Line 21 lists "an index of `chartulary::rdf::to_quads` interned as `rdf::Term`" among the quads tests. It moved to `crates/portolan/tests/quadstore_rdf.rs:15` under portolan D7, and `rdf` is now `portolan::rdf`.

### Contradictions

- none

### Recommended action

- update-status (apply on main since 2026-11-12) and fix-refs (`quadstore` crate, its `src/tests.rs`, `examples/quads_apply.rs`, `portolan/tests/quadstore_rdf.rs`), as portolan P5 and D14 already commit to.

### Notes

Holds: `60f3d60` exists, dated 2026-11-10, and is on main; `Dictionary` with `intern`, `lookup`, `get`, `resolve` and `len` (`crates/quadstore/src/dictionary.rs:19-96`); `TermId(NonZeroU32)` with `DEFAULT_GRAPH` at `NonZeroU32::MAX` and `from_u32` (`lib.rs:58-69`); `Quad`, `QuadMeta` and `View` (`lib.rs:91`, `:117`, `:144`); `build`, `pattern`, `graph_names`, `contains_graph`, `len`, `tombstones` and `memory_bytes` (`index.rs:115-332`); the 3,000-row dataset, the 60 seeds with 25 batches each, and the 16 bound shapes (`apply_tests.rs:41`, `:117`, `:130`; `tests.rs:135`); the 80k-quad test asserting under 10 MB (`tests.rs:316-324`); the Mere quad index plan and indexed dataset brief paths exist; `rdf::Term` derives `Hash` (`crates/portolan/src/rdf.rs:39`). The timing figures were not rerun.
