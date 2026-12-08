# Batch 3 - research briefs and founding proposals

Written 2026-12-08 against Eidetic `main` `2c393e1` and live sibling checkouts under `Code/repos`. Protocol: `mere/support/doc-audit/d2/PROTOCOL.md`.

Updated 2026-12-08 after Mark approved the mechanical fixes: every doc below now carries a dated historical banner and the reference fixes listed in its record. Verdicts and counts describe the docs as they now stand; the findings that prompted each fix are kept under Notes. At audit the six docs counted 37 stale claims and 2 contradictions.

| doc | disposition | status accurate | claims | holds | stale | unverifiable |
| --- | --- | --- | --- | --- | --- | --- |
| eidetic_docs/research/2026-05-09_eidetic_design_pass | historical-marked | yes | 12 | 12 | 0 | 0 |
| eidetic_docs/research/2026-07-08_codicil_founding_proposal | historical-marked | yes | 11 | 10 | 0 | 1 |
| eidetic_docs/research/2026-07-08_muniment_founding_proposal | historical-marked | yes | 13 | 13 | 0 | 0 |
| eidetic_docs/research/2026-07-08_scholia_founding_proposal | historical-marked | yes | 12 | 12 | 0 | 0 |
| eidetic_docs/research/2026-09-04_eidetic_review_brief | historical-marked | yes | 16 | 16 | 0 | 0 |
| eidetic_docs/research/2026-09-07_lighter_recall_and_standards_ledger_brief | historical-marked | yes | 15 | 15 | 0 | 0 |

## eidetic_docs/research/2026-05-09_eidetic_design_pass.md

- disposition: historical-marked
- status line: "Research synthesis with recommendations" - accurate: yes
- claims checked: 12 - holds: 12, stale: 0, unverifiable: 0

### Stale claims

- none

### Contradictions

- none

### Recommended action

- none

### Notes

- Fixed 2026-12-08: extended the line 5 banner to cover the Engram-to-Codicil rename, the browser lane shipping as IndexedDB (no `eidetic-opfs`), and the multihash `Hash` closing resolution 1's gap and the Remaining multihash item; removed the duplicated `repos/mere/crates/eidetic/src/lib.rs` bullet (old lines 14-15).
- Stale at audit, now marked by the banner: the `Engram` envelope (old lines 412-423) is `Codicil` at `crates/eidetic-core/src/codicil.rs:50`, renamed in `370d96f` (2026-08-31); the "OPFS, not IndexedDB" choice and `eidetic-opfs` (old lines 278-298, 598) did not land, since the browser lane is `muniment::IndexedDbBackend` (`crates/muniment/src/lib.rs:76`, `backend.rs:68-70`) and only `crates/muniment-opfs-probe` exists; the raw-BLAKE3 gap (old line 595) and multihash item (old line 609) are closed by `crates/eidetic-core/src/schema.rs:103-109`.
- Holds: the banner's links resolve (`design_docs/archive_docs/2026-11-01/2026-10-11_eidetic_development_plan.md`, `eidetic_docs/implementation_strategy/2026-11-01_memory_gates_plan.md`); the four layers exist as `BlobManifest` (`eidetic-core/src/manifest.rs:75`), `TypedPayload` (`typed.rs:48`), `ModelManifest` (`models/mod.rs:58`) and `browsing/`; `BlobSource`'s six variants (`manifest.rs:43-55`, `Embedded` now carries the bytes); `PrivacyClass` (`schema.rs:360-365`) and `TrustLevel` (`schema.rs:433-438`) match the four variants each; Layer 2 ops at `manifest.rs:176-259`; Layer 3 ops at `typed.rs:75-146`; the async Store (`eidetic-core/src/lib.rs:15`, `:227`, now muniment's `Backend`).
- Left as written: the body cites "section 4.5" (five places) but has no numbered 4.5; the backend discussion is an unnumbered subsection of section 4.
- `intelligence-embeddings`, `BertEmbeddingProvider` and the graphshell-era sources are covered by the banner's historical clause and were not counted.

## eidetic_docs/research/2026-07-08_codicil_founding_proposal.md

- disposition: historical-marked
- status line: "founding proposal. This repo's first doc. codicil is a fresh build, founded alongside muniment from the same four-consumer survey. The append-only log and its muniment persistence are ported to code and green in this commit." - accurate: yes
- claims checked: 11 - holds: 10, stale: 0, unverifiable: 1

### Stale claims

- none

### Contradictions

- Cross-doc, owned by batch 1: `design_docs/DOC_README.md:33` describes codicil as "the append-only replayable log over muniment persistence", while `crates/eidetic-core/src/codicil.rs:7` uses codicil for the immutable schema-typed envelope and the log is `muniment::Journal`. Batch 1 is fixing that entry.

### Recommended action

- escalate (whether to archive this proposal instead of keeping it bannered is Mark's call)

### Notes

- Fixed 2026-12-08: added a dated historical banner under the status line: the log is muniment's `Journal<T>` since `370d96f`, the name `Codicil` is eidetic-core's envelope, and Isometry's consumer is now Isocosm's `isonetry::HostSession`. The status line is accurate as the dated founding record the banner now frames.
- Stale at audit, now marked by the banner: no `crates/codicil` exists and the log is `muniment::journal` (`crates/muniment/src/lib.rs:58`, `:72`); `Codicil<T>` is `Journal<T>` (`journal/log.rs:30`); "separate crate from muniment" (old lines 38-41); "linear, not a tree" (old lines 52-56) against causal links and forks (`journal/log.rs:31-55`, `causal.rs`, `fork.rs`); P1 per-entry storage landed (`journal/entries.rs:7-15`); P3's `isometry-net::HostSession` with `Codicil<GameEvent>` is `isocosm/crates/isonetry/src/session/host.rs:19` with `Journal<GameEvent>`.
- Holds: `Seq` (`crates/muniment/src/journal/seq.rs:20`); `append` / `get` / `from` / `replay` / `replay_from` (`journal/log.rs:129-180`); whole-slot `save` / `load` (`journal/persist.rs:29`, `:40`); MPL-2.0 (`eidetic/Cargo.toml:29`).
- Unverifiable: strophe's `History` as the next consumer; no strophe checkout exists under `Code/repos` and no manifest there names it.
- Eidetic's own history starts the docs at `73c9707` (2026-10-19, "Establish independent eidetic family"), so the standalone-repo era these founding docs describe is not in local history.

## eidetic_docs/research/2026-07-08_muniment_founding_proposal.md

- disposition: historical-marked
- status line: "founding proposal. This repo's first doc. Unlike vates, sibylla, and armillary (promoted from mere), muniment is a fresh build designed from a survey of four consumers that were each hand-rolling the same seam. The store, the two access patterns, and the codec are ported to code and green in this commit." - accurate: yes
- claims checked: 13 - holds: 13, stale: 0, unverifiable: 0

### Stale claims

- none

### Contradictions

- none

### Recommended action

- none

### Notes

- Fixed 2026-12-08: added a dated historical banner under the status line: muniment is `crates/muniment` in this repo, the backends it ships, IndexedDB as the browser lane with OPFS a probe, the platform-split `Send` bound, `scan` / `apply` / `transact`, the folded-in journal, and its consumers.
- Stale at audit, now marked by the banner: own-repo status (`crates/muniment/Cargo.toml` repository is eidetic); "`async` and `?Send`" against `backend.rs:72-83`; OPFS as the browser host against `backend.rs:68-70`; "ships only `MemoryBackend`" against `lib.rs:48`, `:70-82`; "not the log ... codicil" against `lib.rs:58`, `:72`; "no transactions" against `backend.rs:109`, `:124`, `:146`; P3 as roadmap against `woodshed/crates/woodshed-core/Cargo.toml:40`, `isocosm/Cargo.toml:86` and mere's pandect.
- Holds: `Backend` as a host-supplied key/value byte store (`backend.rs:84`); `SlotStore` over a pluggable `Codec` with JSON and postcard (`slot.rs:28`, `codec.rs:22`, `lib.rs:85-87`); `JsonSlots` / `PostcardSlots` (`lib.rs:91`, `:95`); `BlobStore::put` returning a blake3 `Hash` (`blob.rs:68`, `:85`); `MemoryBackend` as an `Arc`-backed cheap clone (`backend.rs:253-260`); MPL-2.0 (`eidetic/Cargo.toml:29`).
- P1 is half met (`DirectoryBackend` exists, no `OpfsBackend`) and P2's `SyncBackend` is absent; both counted as holds since the doc lists them as open.

## eidetic_docs/research/2026-07-08_scholia_founding_proposal.md

- disposition: historical-marked
- status line: "founded. G4 of the generic graph substrate program (canonical plan: mere's design_docs/archive_docs/2026-10-28/2026-07-08_generic_graph_substrate_plan.md, archived). The export half of the RDF projection is built and green (5 tests)." - accurate: yes
- claims checked: 12 - holds: 12, stale: 0, unverifiable: 0

### Stale claims

- none

### Contradictions

- none

### Recommended action

- none

### Notes

- Fixed 2026-12-08: added a dated historical banner under the status line (scholia folded into `portolan::rdf` at `crates/portolan/src/rdf.rs`, chartulary a re-export); pointed the canonical plan at `mere/design_docs/archive_docs/2026-10-28/2026-07-08_generic_graph_substrate_plan.md`; noted `linked-data` as part of `mere/crates/graph/engine` in the roadmap and provenance; renamed stemma to hodograph in the name and provenance sections.
- Stale at audit, now fixed or marked: no `crates/scholia` (`portolan/src/rdf.rs:7-12` records the fold); the live plan path; chartulary as the graph (`crates/chartulary/Cargo.toml` description); mere's `linked-data` (`mere/crates/graph/engine/Cargo.toml:8`); stemma (`crates/hodograph/Cargo.toml:6`).
- Holds: `Addressed` to subject with `urn:chart:` skolem IRIs (`portolan/src/rdf.rs:15-17`); `schema:name` / `schema:keywords` (`rdf.rs:34`, `:36`); predicate-less edges not projected (`rdf.rs:19-21`, test `app_private_edges_do_not_project` at `:282`); `to_quads` / `to_jsonld` / `to_nquads` (`rdf.rs:120`, `:144`, `:188`); the roadmap items are still future (`rdf.rs:23-25`); its own small `Term` model (`rdf.rs:40`).
- Left as instructed: `portolan/src/rdf.rs:11-12` still tells consumers to use `chartulary::rdf`, now a re-export path (code, outside this audit). The "(5 tests)" count is the founding-time figure; `rdf.rs` holds 6 today.

## eidetic_docs/research/2026-09-04_eidetic_review_brief.md

- disposition: historical-marked
- status line: "Review brief. Findings only; every recommendation ends in a question for Mark rather than a change." - accurate: yes
- claims checked: 16 - holds: 16, stale: 0, unverifiable: 0

### Stale claims

- none

### Contradictions

- none

### Recommended action

- none

### Notes

- Fixed 2026-12-08: added a dated historical banner under the status line: mere-era paths and package names, the crates now under this repo's `crates/`, the questions ruled in the lighter-recall brief (linked), tantivy retired for in-tree BM25, chartulary as a re-export over portolan and hodograph, hagiograph implemented, and `linked-data` in `mere/crates/graph/engine`. The banner's forward link resolves the audit's cross-doc contradiction with `2026-09-07_lighter_recall_and_standards_ledger_brief.md` (rulings at its end).
- Stale at audit, now marked by the banner: `crates/intel/eidetic-search` (mere has no `crates/intel`); the mere-era crate table; tantivy (`crates/eidetic-search/Cargo.toml`, `src/bm25.rs`); hagiograph at 26 lines (831 today); chartulary with `stemma/` and `rdf.rs`; mere's `identity` (dramatis `personae`, `eidetic/Cargo.toml:40-43`); turnstone's `trail_memory.rs` at 784 lines using `TrailIndex` (406 lines, no `TrailIndex` use); `chartulary::stemma::TransitionKind` (`crates/hodograph/src/lib.rs:138`); `crates/graph/linked-data` (absent in mere); `ZipBackend` with zero consumers (`woodshed/ports/hocket/crates/hocket-genet/Cargo.toml:71` enables `zip`; this one is not named in the banner but falls under its dated-record framing).
- Holds: muniment's four pieces and feature-gated backends (`crates/muniment/src/lib.rs:66-82`); `TraceTransition`'s ten variants (`crates/eidetic-core/src/browsing/mod.rs:112-125`); the `lineage` feature still enabled by no manifest across the checked repos (`crates/eidetic-core/Cargo.toml:103`); byte dedup by blake3 (`muniment/src/blob.rs:85`) and content-derived manifest ids (now at `eidetic-core/src/payload.rs:40-41`, not `typed.rs:118-120`); the platform boundary and redb/OPFS plan links resolve under `mere/design_docs/archive_docs/2026-10-06_completed_plans/`.
- The `cargo tree` crate counts describe a dependency that no longer exists and were not re-run.

## eidetic_docs/research/2026-09-07_lighter_recall_and_standards_ledger_brief.md

- disposition: historical-marked
- status line: "Brainstorm brief with Mark. Research, contradictions, ideas and a proposed ledger; no code changed. Every ruling is Mark's." - accurate: yes
- claims checked: 15 - holds: 15, stale: 0, unverifiable: 0

### Stale claims

- none

### Contradictions

- none

### Recommended action

- none

### Notes

- Fixed 2026-12-08: added a dated historical banner under the status line (BM25 in `eidetic-search`, frecency in `crates/eidetic-core/src/browsing/frecency.rs`, `genet-text` through `crates/eidetic-search/src/tokenize.rs`, page text in `browsing/text.rs`, mere-era paths and pre-restructuring turnstone citations); pointed both search surface wiring plan links (lines 48 and 240 after the banner) at `design_docs/archive_docs/2026-10-28/2026-08-12_search_surface_wiring_plan.md`.
- Stale at audit, now fixed or marked: the wiring plan link; `crates/eidetic/eidetic-core/src/browsing/mod.rs:92-93` (now `eidetic/crates/eidetic-core/src/browsing/mod.rs:132-145`, with page text in its own store, `lib.rs:118`); `turnstone/src/browse.rs:517-518` (file is 102 lines); the `trail_memory.rs:157` quote (absent from turnstone); "tantivy (today)"; "Nothing computes a frecency".
- Holds: cited commits resolve (mere `0a8198ba29` and `8b8b039`, genet `5af76a0cb8`, turnstone `c6ee31ed92`); the capture plan link resolves under `mere/design_docs/archive_docs/2026-10-06_completed_plans/`; W6c and W6d are in the archived wiring plan (`:83`, `:89`); `genet/components/genet-render/src/inspect.rs` (`ContentReport`) and `genet/components/shared/document-session-api/src/a11y.rs` exist; fleece's `extract_text` / `extract_main_text` exist at `genet/components/fleece/src/lib.rs:562`, `:805` (cited `:558`, `:821`, line drift only); the relative WPT census link resolves to `genet/design_docs/2026-09-06_web_platform_wpt_census.md`; the ledger exists at `genet/design_docs/2026-09-07_standards_to_features_ledger.md`; the Genet-owned segmenter landed (`genet/components/genet-text`, consumed at `crates/eidetic-search/src/tokenize.rs:9`, `:16`); the review brief link resolves.
- The engine survey rows for external crates (`bm25`, `probly-search`) and Mozilla's ranking doc were not re-checked; they are offered as 2026-09-07 survey facts and were not counted.
