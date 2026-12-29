# Eidetic documentation

Stickleback's network-session extraction (2026-11-03) is tracked by
`retinue/design_docs/2026-10-28_transport_consolidation_plan.md`, T7. The core keeps
validated storage, causal processing, group encryption and admission; Murm
receives live joining/sync and transport address books.

Preserve host-owned authority, existing formats and independent crate feature boundaries. Read [documentation policy](DOC_POLICY.md) before editing. The maintainer-owned `PROJECT_DESCRIPTION.md` is absent from this checkout.

`eidetic-search` keeps only the `GoalEmbedder` trait (2026-11-06, Mere `design_docs/mere_docs/implementation_strategy/2026-11-06_cycle_breaks_plan.md` P4, D2): the ESP adapter, the MiniLM calibration test and the `eidetic-recall` example live in ESP (`distillery/crates/esp`), and Eidetic's manifests and lock name no `esp`.

Supplier receiving audits compare complete locked dependency edges as well as package identities; preserve unrelated selections when updating a source revision.

Registry release work (2026-11-03) is tracked in
`mere/design_docs/mere_docs/implementation_strategy/2026-10-28_workspace_hygiene_plan.md`:
Muniment's atomic-file API, the carried Fjall and LSM-tree forks required by its
optional backend, and aligned Chartulary and Eidetic releases for custody and
Pandect consumers. Existing persistence formats and owner policies remain in
their owning plans.

Canonical migration and current receipts: `mere/design_docs/mere_docs/implementation_strategy/2026-10-28_family_promotion_plan.md`. The plan it was cut from, `2026-10-19_family_promotion_plan.md`, is archived at `mere/design_docs/archive_docs/2026-10-28/2026-10-19_family_promotion_plan.md`.

## Family documents

- [Common authoring protocol](eidetic_docs/implementation_strategy/2026-12-29_authoring_plan.md): owners admit typed proposals and issue outcomes. Selections are private; exact references and continuity evidence stay outside the authored bytes.

- [2026-11-01_memory_gates_plan](eidetic_docs/implementation_strategy/2026-11-01_memory_gates_plan.md): in progress (2026-12-13); cut from the Eidetic development plan (D1), with D1 to D26 answered. Landed: P4's S1, S3 and S4, S5's lexical goal surface and its model path in Mere, S6a's promoted capture core (Turnstone runs on it), D6's follower queue and D8 phase 1; `b793dd1` (redb 4, redb 2 files refused) overtakes D8, with the ruling pending with Mark. Open: the P0 capability ledger and owner inventory, the encounter, admission, capture and sealed-custody gates (P1-P3, with the HTTP pooled-cancellation race gate), the rest of P4 (proposals through Alembic's workshop, S6 past S6a), headed Chrome and Firefox qualification (P5), and storage, custody, retention and exchange (P6, with the `Backend::transact` checkpoint). The run outputs it cites left the repository for `Code/testing/eidetic/` (D3).
- [2026-12-24_shared_test_suites_plan](eidetic_docs/implementation_strategy/2026-12-24_shared_test_suites_plan.md): in progress (2026-12-24); one crate (`paredros`) and `house suites` that find the outside standards tests, one results file, a record for tests that vary, and a monthly refresh; D1 to D8 ruled; the crate and `house suites` are built.
- [2026-12-02_fleet_facts_plan](eidetic_docs/implementation_strategy/2026-12-02_fleet_facts_plan.md): a draft, nothing built, cut back 2026-12-04 (`fleet-facts D7`: Luggage deleted, P5 and the restricted accounts withdrawn; not scheduled; `fleet-facts D8`, 2026-12-08: SSH pull plus a Murm holder on T-PC, no push). Host records joining the device roster to SSH aliases, signed `FactReportV1` reports with OS patch state, a cohort file with drift, and read-only projections for Ansible, OpenMetrics and OpenSSH; a fleet bump through Luggage (discharging `dramatis:fleet_custody_rollout D10`). OS updates are observed and never run, the code is a `fleet-facts` crate in the main workspace, and reports travel over SSH and Murm behind one trait, with SSH pushes going to a receivers list that starts with T-PC and the loaned M4 pulled only (`D1` to `D6`); no fork open.
- [2026-11-30_convergence_plan](eidetic_docs/implementation_strategy/2026-11-30_convergence_plan.md): in progress (2026-12-08); P0 to P3 are done (`house convergence`, the hook pass and `house duplicates`, adopted in all 25 family repositories), and P4's weekly watch-list runs pushed on 2026-11-30 (`3258726`) and 2026-12-06 (`b3476fc`). `house` checks a compiled-in convergence set and the family one-source rule in the commit hook, and writes each workspace's watch list (`duplicates.toml`) for a weekly sweep that also brings the fleet's `house` installs current; carries out Mere's one-version D10 to D16. Forks answered: D1 to D24.
- [2026-11-12_portolan_plan](eidetic_docs/implementation_strategy/2026-11-12_portolan_plan.md): in progress (2026-12-08); the core crate is renamed `periplus` and `portolan` released (D16). Splits `chartulary` into `periplus` (the core), `hodograph` (the `stemma` lineage layer), `quadstore` and `fieldbook` (D1, D2), with the measured seams, every consumer's imports, publish state and persisted names. The twelve forks are answered; P1 landed as `6596eea`, the four crates are published, `crates/chartulary` is a re-export shim, and P3 is done apart from two consumer manifests still on the shim (Cleromancy, Woodshed). P4 to P6 are open.
- [2026-10-23_responsa_plan](eidetic_docs/implementation_strategy/2026-10-23_responsa_plan.md): active; fading of doctrine statements and the answer-key rerun on each stable release (`responsa D2`), both owed by isocosm's decision-links plan; nothing built.
- [2026-05-09_eidetic_design_pass](eidetic_docs/research/2026-05-09_eidetic_design_pass.md): historical. Research synthesis (2026-05-09) proposing the four-layer private-memory stack Eidetic grew into; largely built, with former crate names and donor paths historical.
- [2026-07-08_muniment_founding_proposal](eidetic_docs/research/2026-07-08_muniment_founding_proposal.md): historical. Founding proposal for muniment, the portable persistence store and the access patterns over it; muniment is now `crates/muniment`.
- [2026-07-08_scholia_founding_proposal](eidetic_docs/research/2026-07-08_scholia_founding_proposal.md): historical. Founding proposal for scholia, the RDF projection over a chartulary graph; its export half is now `periplus::rdf` (`crates/periplus/src/rdf.rs`).
- [2026-09-04_eidetic_review_brief](eidetic_docs/research/2026-09-04_eidetic_review_brief.md): historical. Review brief (2026-09-04), written inside Mere: what the family held, what search cost and what nothing used; findings, with questions for Mark.
- [2026-09-07_lighter_recall_and_standards_ledger_brief](eidetic_docs/research/2026-09-07_lighter_recall_and_standards_ledger_brief.md): historical. Brainstorm brief (2026-09-07) on a lighter recall approach than Tantivy and a standards-to-features ledger; its ruled directions have landed.
- [2026-11-05_browser_storage_posture_brief](eidetic_docs/research/2026-11-05_browser_storage_posture_brief.md): historical. Brief (2026-11-05): who writes the browser mere (Graphshell extension pages under its existing Web Lock), the read-only follower handle, and the redb-over-OPFS adoption question; recommends IndexedDB now and OPFS only behind a named gate. Its decisions 1, 2 and 7 were answered as memory_gates D7, D6 and D8.
- [2026-07-08_chartulary_g0](eidetic_docs/technical_architecture/2026-07-08_chartulary_g0.md): G0 of the generic graph substrate: the generic graph, capability traits, default payloads and two-ring taxonomy.
- [2026-07-08_chartulary_g1](eidetic_docs/technical_architecture/2026-07-08_chartulary_g1.md): G1: the edit spine, an event-sourced graph where mutations are logged edits and replay rebuilds the graph.
- [2026-07-08_chartulary_g2](eidetic_docs/technical_architecture/2026-07-08_chartulary_g2.md): G2: fork and lineage, self-contained graph forks and per-node derivation records.
- [2026-11-09_chartulary_g3_quads](eidetic_docs/technical_architecture/2026-11-09_chartulary_g3_quads.md): G3, now the crate `quadstore`: a quad index over dense term ids, sorted for every pattern and packed in small blocks (0.3.0, 2026-12-26), with cheap copies, in-place edits, derived quads, and live and history views; P1 of Mere's quad index plan.

## Evidence archive

- [2026-12-02_house_fleet_and_resolved_plan](archive_docs/2026-12-08/2026-12-02_house_fleet_and_resolved_plan.md): archived 2026-12-08; landed 2026-12-02 (`76194c5`); `house fleet` bundle-based SSH updater with `HostKeyAlias` fallback routing, `house --version`, `house resolved` `-s ours` merge + fetch-on-miss + parent-note reuse on doc commits, file-filtered pre-commit hooks, and `house hooks --sync` (`D1` to `D4`).
- [2026-10-30_line_ceiling_plan](archive_docs/2026-12-08/2026-10-30_line_ceiling_plan.md): archived 2026-12-08; landed 2026-11-02; the shared 600-line binary, standalone tagged tool installs on Windows and Linux, and adoption in isocosm and eidetic. Eidetic's adoption baseline listed 20 owned exceptions; H6 and H8 retired all twenty, and `0227a74` (2026-11-12) added four for `crates/muniment-opfs-probe`. Imported patches remain excluded by path; commit and full-tree rejection controls pass. Eidetic's hook now runs `house line-ceiling`. Stack-wide adoption remained in Mere's house-style plan, archived 2026-12-08.
- [2026-07-08_codicil_founding_proposal](archive_docs/2026-12-08/2026-07-08_codicil_founding_proposal.md): archived 2026-12-08; historical. Founding proposal for codicil, the append-only replayable log over muniment persistence. The log is now muniment's `Journal<T>` (`crates/muniment/src/journal/`), and the name `Codicil` belongs to eidetic-core's schema-typed envelope (`crates/eidetic-core/src/codicil.rs`).
- [Source splits, H6 and H8](archive_docs/2026-12-08/2026-11-03_source_splits_plan.md): archived 2026-12-08; fifteen earlier and five additional originals landed (2026-11-04), leaving zero owned exceptions that day; `0227a74` (2026-11-12) later added four for `crates/muniment-opfs-probe`. Mere owns the aggregate; source notices, public paths, authority and existing acceptance boundaries stay intact.
- [Eidetic development plan (archived 2026-11-01)](archive_docs/2026-11-01/2026-10-11_eidetic_development_plan.md): superseded; cut into the memory gates plan and archived whole. P4a (M1-M5) landed for the recorded Linux cohort: the W intact plus W3 missing-source collection passed all 12 structured operations, 62 frames were reviewed, the 1,403/0/21 host suite is software evidence, and model semantics remain 8/15. The M1-M5 run outputs and the frozen M5 harness live under `Code/testing/eidetic/`.
- [Eidetic development plan receipts](archive_docs/receipts/2026-10-11_eidetic_development_plan_receipts.md): consolidated M1-M5 receipts for the recorded Linux source cohort (Turnstone `554f323f`, Mere `845fe1c4`, Genet `b7c0bef`), including the M5 final W3 receipt and its independent receipt verifier and audit, and the supplier, helper and failed-attempt records. The run outputs they cite are at `Code/testing/eidetic/` (path cites, not links). Non-Linux, hardware, personal-custody, power-loss and general-accessibility qualification remain open.

Distillery receiving (2026-11-03): ESP keeps its crate name and now comes from
`distillery.git`, after the history-preserving repository move. The canonical
cutover plan and run receipts are in
`distillery/design_docs/implementation_strategy/2026-10-31_distillery_extraction_plan.md`.


State witness and framing receiving (2026-11-07): `state-witness` and `mere-framing`
are workspace members at `crates/state-witness` and `crates/framing`, copied byte for
byte from Mere `0adc6b1dc` (`crates/system/`), so Seiche's replay and Isocosm take them
from `eidetic.git` without a Mere edge. Package names, versions and the separate
framing crate are kept. The ruling and cutover are Mere's:
`mere/design_docs/mere_docs/implementation_strategy/2026-11-07_engine_split_plan.md`, D12.

Pack header and envelope (2026-11-13; the only format since 2026-12-22): `eidetic::pack`
carries `mere.pack/2`, landing L1 of
`mere/design_docs/mere_docs/implementation_strategy/2026-11-12_declared_lens_plan.md`
(its D3 to D6 and D10). The header's CDDL is `crates/eidetic-core/src/pack/mere-pack-2.cddl`;
its canonical bytes are RFC 8949 §4.2.1 CBOR, decoded strictly by re-encoding; its digest is
a BLAKE3 or SHA-256 multihash beside the document; its signatures are detached COSE_Sign1
(Ed25519, `alg` -19, `kid` a `did:key`) carried as `cose-sign1:` bindings, with release-key
and per-pack review acceptance. The vector suite is the cose-wg Examples at
`Code/crates/cose-examples` (`53c9d634`). A signed participant pack travels as one
`mere.signed-pack/1` file (`SignedPack`), addressed by the digest of its canonical pack. The
first format was deleted when the plan's L6 had moved its consumers; the plan, its decisions and its receipts are Mere's.

