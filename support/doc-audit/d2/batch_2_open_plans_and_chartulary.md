# Batch 2 - open plans and chartulary

Written 2026-12-08 against Eidetic `main` `2c393e1` and live sibling checkouts under `Code/repos`. Protocol: `mere/support/doc-audit/d2/PROTOCOL.md`. The mechanical fixes were applied to the docs the same day (Mark's approval, relayed by the coordinator), and the records below describe the docs as they now stand. Each record's "Fixed 2026-12-08" note lists what changed.

| doc | disposition | status accurate | claims | holds | stale | unverifiable |
| --- | --- | --- | --- | --- | --- | --- |
| eidetic_docs/implementation_strategy/2026-11-12_portolan_plan | current | yes | 17 | 17 | 0 | 0 |
| eidetic_docs/implementation_strategy/2026-11-30_convergence_plan | current | yes | 17 | 15 | 0 | 2 |
| eidetic_docs/implementation_strategy/2026-12-02_fleet_facts_plan | current | yes | 14 | 14 | 0 | 0 |
| eidetic_docs/research/2026-11-05_browser_storage_posture_brief | historical-marked | yes | 15 | 14 | 0 | 1 |
| eidetic_docs/technical_architecture/2026-07-08_chartulary_g0 | historical-marked | yes | 9 | 9 | 0 | 0 |
| eidetic_docs/technical_architecture/2026-07-08_chartulary_g1 | historical-marked | yes | 8 | 8 | 0 | 0 |
| eidetic_docs/technical_architecture/2026-07-08_chartulary_g2 | historical-marked | yes | 10 | 10 | 0 | 0 |
| eidetic_docs/technical_architecture/2026-11-09_chartulary_g3_quads | historical-marked | yes | 13 | 13 | 0 | 0 |

## eidetic_docs/implementation_strategy/2026-11-12_portolan_plan.md

- disposition: current
- status line: "Status (2026-12-08): in progress. The twelve forks are answered (D3 to D15); P0 is done; P1 landed on main as `6596eea` (2026-11-12); P2's publishes are done (portolan 0.1.0 and 0.2.0, hodograph 0.1.0 and 0.1.1, quadstore 0.1.0, fieldbook 0.1.0). P3 is done apart from two manifests that still take the git shim for registry eidetic 0.0.3: `cleromancy/core/Cargo.toml` and `woodshed/validation/relationship-recipe/Cargo.toml`. P4 to P6 are open." - accurate: yes
- claims checked: 17 - holds: 17, stale: 0, unverifiable: 0

### Stale claims

- none

### Contradictions

- Cross-doc, still open: `design_docs/DOC_README.md:29` describes this plan as "a draft awaiting review; nothing built" with "twelve forks open". DOC_README is batch 1's to fix.

### Recommended action

- fix-refs (`DOC_README.md:29`, owned by batch 1)

### Notes

Fixed 2026-12-08: the status now records P1 landed at `6596eea`, the four crates published at the versions the crates.io index lists, P3 done apart from the two shim rows, and P4 to P6 open. Progress gained a P1-landed entry and a 2026-12-08 entry for P2 and P3.

Holds: 10,190 source lines plus a 157-line example at `1371574`; Eidetic `1371574` and Mere `fa938d92c` exist; `coupling.rs:51` at `1371574` names the nonexistent `REL_VOCAB`; `QuadIndex::apply` at `quads/index.rs:177` then, `crates/quadstore/src/index.rs:177` now; `CLASS_FACET = "chartulary.class"` at `crates/portolan/src/content_class.rs:33` (D12 held), with the `"chartulary.class/v1"` schema ids at `knot-editor/crates/knot-editor/src/content_classes.rs:57` and `turnstone/src/content_classes.rs:97`; shim 0.3.2 with the four `pub use` lines; hodograph takes serde, rkyv and slotmap only; quadstore takes nothing; fieldbook takes serde and uuid only; portolan takes no rkyv or slotmap; the rdf test is at `crates/portolan/tests/quadstore_rdf.rs` (D7); `TransitionKind` has ten variants (`crates/hodograph/src/lib.rs:138`); eidetic-core and servitor take portolan; the first versions were 0.1.0 (D13); P1 landed as `6596eea`; the four registry versions are in the local crates.io index cache; the two remaining shim rows are at `cleromancy/core/Cargo.toml:84` and `woodshed/validation/relationship-recipe/Cargo.toml:41`.

P5 remains open: the G0 to G3 docs still name chartulary in their prose, and only their paths were fixed today. P6 was not checked against crates.io. Outside the repo, the naming ledger memory (`reference_naming_ledger.md:1060-1061`) still calls the four names "unclaimed until published".

## eidetic_docs/implementation_strategy/2026-11-30_convergence_plan.md

- disposition: current
- status line: "Status (2026-12-08): in progress (Mark: "We can do the plan"). The forks are answered (D1 to D24). P0 to P3 are done: every family repository runs the convergence hook and carries its watch list (see Progress). P4's weekly session has run: the inaugural run on 2026-11-30 and the first Sunday run on 2026-12-06 pushed their watch lists. Whether the device-version part of P4's done-condition was met is not recorded." - accurate: yes
- claims checked: 17 - holds: 15, stale: 0, unverifiable: 2

### Stale claims

- none

### Contradictions

- none

### Recommended action

- none

### Notes

Fixed 2026-12-08: the status now names D1 to D24 and the P4 runs, and a P4 Progress entry records the pushed commits (Eidetic `3258726` on 2026-11-30; Eidetic `b3476fc` and Genet `244a7bc27f7` on 2026-12-06).

Holds:
- the grants in `crates/house/src/convergence.toml`, with no `uuid` grant left;
- `cargo tree --prefix depth --format {p}` at `convergence.rs:238-241`;
- `-A duplicate` at `convergence.rs:401`;
- `curl` at `duplicates.rs:294`;
- `semver` in `crates/house/Cargo.toml:24`;
- the hook rendering at `hooks.rs:340-343` and Eidetic `.pre-commit-config.yaml:24-36`;
- Eidetic's four `duplicates.toml` files and no `deny.toml`;
- all 25 named repositories run `house convergence`;
- exactly seven `deny.toml` files remain;
- every cited commit resolves. `cebd868` is an Eidetic commit.
- `wgpu-cue/Cargo.toml:23` is at `30.0.2`;
- `genet/components/media/controller` exists;
- the Mere one-version plan link and the house-fleet plan link resolve;
- the P4 run commits exist with the stated times.

Unverifiable locally, because the evidence is on other fleet machines:
- the device-version part of P4's done-condition;
- the claim in the open question (line 428) about Y-PC's `gcc` and `prek` on all six machines.

## eidetic_docs/implementation_strategy/2026-12-02_fleet_facts_plan.md

- disposition: current
- status line: "a draft, nothing built, and cut back by `fleet-facts D7`: Luggage is deleted, P5 is withdrawn, and no account is made for reports or updates. Whether the rest is built is Mark's to say; it is not scheduled. Seven decisions (`fleet-facts D1` to `D7`)." - accurate: yes
- claims checked: 14 - holds: 14, stale: 0, unverifiable: 0

### Stale claims

- none

### Contradictions

- D7 (line 37) withdraws the restricted report account and actuation through restricted accounts. The plan still depends on both in five places:
  - Cohort (line 153, "Luggage is the actuator already installed");
  - Carriage SSH (line 181);
  - Invariants (line 201);
  - Edge cases (line 208);
  - P6 (lines 241-242, "the SSH adapter with its report account").
- Left as is: changing these is Mark's ruling, not a mechanical fix.

### Recommended action

- escalate (P6's SSH carriage and done-condition rest on the report account D7 withdrew; how an SSH push works without it, or whether it exists, is Mark's to rule before the Target shape, Invariants and P6 are rewritten)

### Notes

Fixed 2026-12-08:
- Line 45 now says Murm takes three crates from `eidetic.git` (`muniment`, `stickleback`, `mere-proofs`; `luggage` left with D7).
- The Finding at line 56 now cites `carry/mod.rs:403` and `:387` and `view.rs:64`, as of Dramatis `b0b2fce`.
- The dated Finding at line 92, which lists `luggage` among Murm's Eidetic crates, is history under D7 and was left.

Holds:
- no `fleet-facts` or `luggage` crate, and the tag `save-2026-12-04` exists;
- `Target` (`crates/house/src/fleet/ssh.rs:12`), `HostProbe` (`:23`) and `probe_target` (`:162`);
- `Record` (`crates/house/src/remote/record.rs:179`);
- `be8b350`, `3c38baf`, `f8e48aa`, `4601ed5` and `0bcaf2e` resolve;
- house has 8 dependencies;
- `identity` comes from Dramatis (`Cargo.toml:40`);
- `HolderNode::agree` (`murm/crates/holder/src/node.rs:105`);
- no `HostKeyAlias` in dramatis or murm `.rs`;
- `crates/house/src/watch/sys.rs` exists;
- the cited Dramatis and Mere docs exist;
- Murm takes three Eidetic crates (`murm/Cargo.toml:24-26`);
- the Dramatis line numbers as now written.

## eidetic_docs/research/2026-11-05_browser_storage_posture_brief.md

- disposition: historical-marked
- status line: "Status (2026-12-08): historical record of the 2026-11-05 posture. Decisions 1, 2 and 7 below were answered that day as memory-gates D7 (the writer lock stays in Graphshell), D6 (followers hold the read-only handle and queue edits) and D8 (migrate native redb); decisions 3 to 6 have no recorded ruling." - accurate: yes
- claims checked: 15 - holds: 14, stale: 0, unverifiable: 1

### Stale claims

- none

### Contradictions

- Cross-doc, still open: `design_docs/DOC_README.md:38` still calls the brief "brief, unreviewed". DOC_README is batch 1's to fix.

### Recommended action

- fix-refs (`DOC_README.md:38`, owned by batch 1)

### Notes

Fixed 2026-12-08:
- A dated status banner was added. It covers:
  - the memory-gates D6 to D8 answers;
  - Graphshell's move to `turnstone/ports/graphshell`;
  - the wired read-only follower (`product.rs:236`);
  - muniment's `onversionchange` and `onblocked` handlers (`indexeddb_backend.rs:149`, `:450`; this was a stale claim found while fixing);
  - redb 4 since `b793dd1`.
- The Graphshell paths and their line numbers were updated to Turnstone:
  - `extension-profile.js:29`, `:514-539`, `:394`, `:455`;
  - `loader.js:411`;
  - `app.rs:146`;
  - `product.rs:230` and `:247`;
  - `applet.rs:344,386`;
  - `blocks.rs:37`;
  - `web_capture.rs:17,262-406`.
- Muniment line numbers updated: `indexeddb_backend.rs:168-174` and `:392-413`, `redb_backend.rs:178-225`, `backend.rs:125-149` and `:146`.
- The probe path is now `eidetic/crates/muniment-opfs-probe`.
- The memory-gates line numbers were updated: `:223`, `:250`, `:331`, `:356-420`, `:358`, `:405-409`, `:406`.
- Production redb is marked as 2.6.3 on the brief's date.
- The removed Mere `pandect/tests/graph_residency.rs` is marked as removed.

Left as read on 2026-11-05, and covered by the banner:
- the Mere application experience plan line refs (`:595-650`, `:617`);
- the archived resident-host plan line refs;
- decision 7's option text.

Unverifiable offline: the MDN and redb CHANGELOG readings. Outside this record, `2026-11-01_memory_gates_plan.md:721-723` still cites `mere/ports/graphshell/web/extension-profile.js:27`; that file is batch 1's.

## eidetic_docs/technical_architecture/2026-07-08_chartulary_g0.md

- disposition: historical-marked
- status line: "G0 landed. The canonical program plan is archived in mere (path updated 2026-12-08): `design_docs/archive_docs/2026-10-28/2026-07-08_generic_graph_substrate_plan.md` (phases, decisions, the wider stack)." - accurate: yes
- claims checked: 9 - holds: 9, stale: 0, unverifiable: 0

### Stale claims

- none

### Contradictions

- none

### Recommended action

- none (portolan P5 and D14 still owe a text update naming portolan)

### Notes

Fixed 2026-12-08: the substrate plan pointer now names its archive path. The items in `crates/portolan/src` hold as listed in the original pass:
- `Graph` (`graph.rs:32-33`);
- the six traits (`caps.rs:41-138`);
- `nodes_tagged` and `out_edges_of_class` (`graph.rs:220`, `:229`);
- `Container` with default `String` identity and `Relation` (`container.rs:57`, `:235`);
- `RelationClass` (`taxonomy.rs:33-38`);
- `REL_NS` (`taxonomy.rs:29`);
- muniment with no default features.

## eidetic_docs/technical_architecture/2026-07-08_chartulary_g1.md

- disposition: historical-marked
- status line: "G1 landed. Follows G0 (`2026-07-08_chartulary_g0.md`). Canonical program plan, archived in mere (path updated 2026-12-08): `design_docs/archive_docs/2026-10-28/2026-07-08_generic_graph_substrate_plan.md`." - accurate: yes
- claims checked: 8 - holds: 8, stale: 0, unverifiable: 0

### Stale claims

- none

### Contradictions

- none

### Recommended action

- none (portolan P5 should also note the two later changes in Notes when it updates the text)

### Notes

Fixed 2026-12-08: the substrate plan pointer now names its archive path. Two later changes were not counted, since they are the G1 record:
- `EdgeId` is now `EdgeId { writer: WriterId, counter: u64 }` (`crates/portolan/src/edit.rs:63-68`).
- The spine appends to muniment's `Journal<T>` (`crates/muniment/src/journal/log.rs:30`).

## eidetic_docs/technical_architecture/2026-07-08_chartulary_g2.md

- disposition: historical-marked
- status line: "G2 landed. Follows G1 (`2026-07-08_chartulary_g1.md`). The lineage crate `stemma` was founded separately (G2a; now the crate `hodograph`, `crates/hodograph/src`, paths updated 2026-12-08)." - accurate: yes
- claims checked: 10 - holds: 10, stale: 0, unverifiable: 0

### Stale claims

- none

### Contradictions

- none

### Recommended action

- none

### Notes

Fixed 2026-12-08:
- The stemma path now names `crates/hodograph/src`.
- The codicil fork now points to `Journal::fork` (`crates/muniment/src/journal/log.rs:193`) and `Provenance` (`crates/muniment/src/journal/fork.rs:37`).
- The substrate plan pointer names its archive path.

The other holds are as in the original pass: `GraphLog::fork`, `provenance()`, `derivations()`, `GraphEdit::Derive`, `DerivationRecord` and its four kinds in `crates/portolan/src`.

## eidetic_docs/technical_architecture/2026-11-09_chartulary_g3_quads.md

- disposition: historical-marked
- status line: "Status (2026-12-08): G3 landed on main on 2026-11-10 (`60f3d60`); `QuadIndex::apply`, P4 of the plan below, reached main on 2026-11-12 (`9992ab7`, with removal in `6cdc567`). The same day the module became the crate `quadstore` (`crates/quadstore`, portolan D4, `6596eea`); `chartulary::quads` survives only as an alias in the transitional `chartulary` shim. The text below keeps the module's names from when it was written." - accurate: yes
- claims checked: 13 - holds: 13, stale: 0, unverifiable: 0

### Stale claims

- none

### Contradictions

- none

### Recommended action

- none

### Notes

Fixed 2026-12-08:
- The status records `apply` on main and the `quadstore` crate, and says the prose keeps the module's names.
- The tests path is now `crates/quadstore/src/tests.rs`.
- The rdf test is pointed at `crates/portolan/tests/quadstore_rdf.rs`.
- The example is now `crates/quadstore/examples/quads_apply.rs`.

The doc is now historical-marked, since its status names the rename. The other holds are as in the original pass: the dictionary, `TermId`, `Quad`, `QuadMeta` and `View`, the `QuadIndex` methods, and the test fixtures (3,000 rows, 60 seeds of 25 batches, 16 shapes, 80k under 10 MB).
