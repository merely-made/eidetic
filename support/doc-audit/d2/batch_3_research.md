# Batch 3 - research briefs and founding proposals

Written 2026-12-08 against Eidetic `main` `2c393e1` and live sibling checkouts under `Code/repos`. Protocol: `mere/support/doc-audit/d2/PROTOCOL.md`.

| doc | disposition | status accurate | claims | holds | stale | unverifiable |
| --- | --- | --- | --- | --- | --- | --- |
| eidetic_docs/research/2026-05-09_eidetic_design_pass | historical-marked | yes | 12 | 9 | 3 | 0 |
| eidetic_docs/research/2026-07-08_codicil_founding_proposal | historical-unmarked | no | 11 | 4 | 6 | 1 |
| eidetic_docs/research/2026-07-08_muniment_founding_proposal | historical-unmarked | no | 13 | 6 | 7 | 0 |
| eidetic_docs/research/2026-07-08_scholia_founding_proposal | historical-unmarked | no | 12 | 7 | 5 | 0 |
| eidetic_docs/research/2026-09-04_eidetic_review_brief | historical-unmarked | yes | 16 | 6 | 10 | 0 |
| eidetic_docs/research/2026-09-07_lighter_recall_and_standards_ledger_brief | historical-unmarked | yes | 15 | 9 | 6 | 0 |

## eidetic_docs/research/2026-05-09_eidetic_design_pass.md

- disposition: historical-marked
- status line: "Research synthesis with recommendations" - accurate: yes
- claims checked: 12 - holds: 9, stale: 3, unverifiable: 0

### Stale claims

- The engram envelope (`Engram`, lines 412-423, and "engram" throughout section 7) is now `Codicil` at `crates/eidetic-core/src/codicil.rs:50`, renamed in `370d96f` ("Rename Eidetic engrams to codicils and logs to journals", 2026-08-31). The line 5 banner marks former crate names and donor paths historical, but not this vocabulary rename.
- Section 4 (lines 278-298) and resolution 4 (line 598) settle the browser backend as "OPFS, not IndexedDB" with an `eidetic-opfs` crate; the browser lane shipped as `muniment::IndexedDbBackend` (`crates/muniment/src/lib.rs:76`), `crates/muniment/src/backend.rs:68-70` calls OPFS "a possible future host-supplied backend, not shipped", only `crates/muniment-opfs-probe` exists, and there is no `eidetic-opfs` crate under `crates/`. The banner does not mark the reversal.
- Resolution 1 (line 595) records an implementation gap where `eidetic::schema::Hash` stores raw BLAKE3, and the Remaining list (line 609) keeps the multihash migration open; `crates/eidetic-core/src/schema.rs:103-109` now defines a multihash-aware `Hash` with `to_multihash_bytes` at `:202`, so both are closed.

### Contradictions

- none

### Recommended action

- mark-historical (extend the line 5 banner: engrams are now codicils (`eidetic-core/src/codicil.rs`); the browser backend landed as muniment's `IndexedDbBackend` with OPFS only a probe, so section 4's OPFS choice and `eidetic-opfs` did not land; the raw-BLAKE3 gap and the multihash question are closed by `schema.rs`'s `Hash`)

### Notes

- Holds: the banner's links resolve (`design_docs/archive_docs/2026-11-01/2026-10-11_eidetic_development_plan.md`, `eidetic_docs/implementation_strategy/2026-11-01_memory_gates_plan.md`); the four layers exist as `BlobManifest` (`eidetic-core/src/manifest.rs:75`), `TypedPayload` (`typed.rs:48`), `ModelManifest` (`models/mod.rs:58`) and `browsing/`; `BlobSource`'s six variants (`manifest.rs:43-55`, `Embedded` now carries the bytes); `PrivacyClass` (`schema.rs:360-365`) and `TrustLevel` (`schema.rs:433-438`) match the four variants each; Layer 2 ops at `manifest.rs:176-259`; Layer 3 ops at `typed.rs:75-146`; the async Store (`eidetic-core/src/lib.rs:15`, `:227`, now muniment's `Backend`).
- Lines 14 and 15 are the same bullet twice. The doc cites "section 4.5" (lines 26, 88, 285, 521, 598) but has no numbered 4.5; the backend discussion is an unnumbered subsection of section 4.
- `intelligence-embeddings`, `BertEmbeddingProvider` and the graphshell-era sources are covered by the banner's historical clause and were not counted.

## eidetic_docs/research/2026-07-08_codicil_founding_proposal.md

- disposition: historical-unmarked
- status line: "founding proposal. This repo's first doc. codicil is a fresh build, founded alongside muniment from the same four-consumer survey. The append-only log and its muniment persistence are ported to code and green in this commit." - accurate: no
- claims checked: 11 - holds: 4, stale: 6, unverifiable: 1

### Stale claims

- Status (lines 4-6) presents codicil as its own repo and crate; there is no `crates/codicil` in Eidetic and no codicil checkout under `Code/repos` or `Code/crates`. The log was folded into muniment as `muniment::journal` in `370d96f` (2026-08-31), exported at `crates/muniment/src/lib.rs:72`.
- The type `Codicil<T>` (line 9) is now `Journal<T>` (`crates/muniment/src/journal/log.rs:30`); the name `Codicil` now belongs to Eidetic's schema-typed envelope (`crates/eidetic-core/src/codicil.rs:50`), a different thing.
- Section 2 (lines 38-41): "a separate crate from muniment ... codicil depends on muniment". It is a module of muniment (`crates/muniment/src/lib.rs:58`), and muniment's package description lists "append-only journals" (`crates/muniment/Cargo.toml`).
- Section 3 (lines 52-56): "Linear, not a tree ... does not commit to a branching edit-DAG"; the journal now carries causal parent links and fork provenance (`crates/muniment/src/journal/log.rs:31-55`, `journal/causal.rs`, `journal/fork.rs`).
- P1 (lines 68-73) is described as open; one-entry-per-key storage landed (`crates/muniment/src/journal/entries.rs:7-15`, "Appending is then one small write"), keyed by sequence rather than by entry hash.
- P3 (lines 78-81) names `isometry-net::HostSession` owning `Codicil<GameEvent>`; the consumer is now `isocosm/crates/isonetry/src/session/host.rs:19` (`history: Journal<GameEvent>`). Substance holds; crate, repo and type names do not.

### Contradictions

- Cross-doc: `design_docs/DOC_README.md:33` still describes codicil as "the append-only replayable log over muniment persistence", while `crates/eidetic-core/src/codicil.rs:7` uses codicil for the immutable schema-typed envelope and the log is `muniment::Journal`.

### Recommended action

- mark-historical (banner: the log was folded into muniment as `muniment::journal::Journal<T>` in `370d96f`, 2026-08-31; "codicil" now names Eidetic's envelope; Isometry's consumer is now Isocosm's `isonetry::HostSession`), and revise the `DOC_README.md:33` entry to match. Archiving the proposal is the alternative if Mark prefers.

### Notes

- Holds: `Seq` (`crates/muniment/src/journal/seq.rs:20`); `append` / `get` / `from` / `replay` / `replay_from` (`journal/log.rs:129-180`); whole-slot `save` / `load` (`journal/persist.rs:29`, `:40`); MPL-2.0 (`eidetic/Cargo.toml:29`).
- Unverifiable: strophe's `History` as the next consumer (line 81); no strophe checkout exists under `Code/repos` and no manifest there names it.
- Eidetic's own history starts the docs at `73c9707` (2026-10-19, "Establish independent eidetic family"), so the standalone-repo era these founding docs describe is not in local history.

## eidetic_docs/research/2026-07-08_muniment_founding_proposal.md

- disposition: historical-unmarked
- status line: "founding proposal. This repo's first doc. Unlike vates, sibylla, and armillary (promoted from mere), muniment is a fresh build designed from a survey of four consumers that were each hand-rolling the same seam. The store, the two access patterns, and the codec are ported to code and green in this commit." - accurate: no
- claims checked: 13 - holds: 6, stale: 7, unverifiable: 0

### Stale claims

- Status (lines 4-5) treats muniment as its own repo; it is `eidetic/crates/muniment` with `repository = "https://github.com/merely-made/eidetic"` (`crates/muniment/Cargo.toml`), version 0.3.0.
- Line 14: `Backend` is "`async` and `?Send`"; the bound is now platform-split, `Send` on native and `?Send` on wasm (`crates/muniment/src/backend.rs:72-83`).
- Lines 15-16: the browser host realizes the backend as OPFS; `crates/muniment/src/backend.rs:68-70` names IndexedDB as the browser backend and OPFS as "not shipped".
- Lines 16-17: muniment "ships only `MemoryBackend`"; it now ships `DirectoryBackend`, `FjallStore`, `RedbBackend`, `IndexedDbBackend` and `ZipBackend` (`crates/muniment/src/lib.rs:48`, `:70-82`).
- Section 5 (lines 95-97): "Not the log ... its sibling crate, codicil"; the journal is in muniment (`crates/muniment/src/lib.rs:58`, `:72`).
- Section 5 (lines 105-106): "No queries, no indices, no transactions ... get/put/delete/list"; `Backend` now has `scan` (`backend.rs:109`), `apply` (`:124`) and `transact` (`:146`).
- P3 (lines 87-89) is listed as roadmap; muniment is a dependency of `woodshed/crates/woodshed-core/Cargo.toml:40`, `isocosm/Cargo.toml:86` and mere's `crates/system/pandect`, so consumer adoption landed.

### Contradictions

- none

### Recommended action

- mark-historical (banner: muniment lives in `eidetic/crates/muniment`; it absorbed codicil as `journal`; it ships directory, fjall, redb, IndexedDB and zip backends; the browser lane is IndexedDB with OPFS a probe; `Backend` is `Send` on native and gained `scan` / `apply` / `transact`)

### Notes

- Holds: `Backend` as a host-supplied key/value byte store (`backend.rs:84`); `SlotStore` over a pluggable `Codec` with JSON and postcard (`slot.rs:28`, `codec.rs:22`, `lib.rs:85-87`); `JsonSlots` / `PostcardSlots` (`lib.rs:91`, `:95`); `BlobStore::put` returning a blake3 `Hash` (`blob.rs:68`, `:85`); `MemoryBackend` as an `Arc`-backed cheap clone (`backend.rs:253-260`); MPL-2.0 (`eidetic/Cargo.toml:29`).
- P1 is half met (`DirectoryBackend` exists, no `OpfsBackend`) and P2's `SyncBackend` is absent; both counted as holds since the doc lists them as open.

## eidetic_docs/research/2026-07-08_scholia_founding_proposal.md

- disposition: historical-unmarked
- status line: "founded. G4 of the generic graph substrate program (canonical plan: mere's design_docs/mere_docs/technical_architecture/2026-07-08_generic_graph_substrate_plan.md). The export half of the RDF projection is built and green (5 tests)." - accurate: no
- claims checked: 12 - holds: 7, stale: 5, unverifiable: 0

### Stale claims

- Status (line 4) and title: scholia is no longer a crate; `crates/portolan/src/rdf.rs:7-12` says it "was folded from the standalone `scholia` crate", and no `crates/scholia` exists.
- Status (lines 5-6): the canonical plan path is gone; the plan is archived at `mere/design_docs/archive_docs/2026-10-28/2026-07-08_generic_graph_substrate_plan.md`.
- Line 8 and throughout, "a chartulary graph": chartulary is now a "Transitional re-export of portolan, hodograph, quadstore and fieldbook" (`crates/chartulary/Cargo.toml` description); the graph is `portolan`.
- Line 36: roadmap "harvested from mere's `linked-data`, 3,450 LOC"; mere has no linked-data crate, its job is in `mere/crates/graph/engine` ("linked-data formats, ingest, the RDF projection and SPARQL query", `engine/Cargo.toml:8`).
- Lines 63 and 73: stemma as the lineage sibling; it is now `hodograph`, "Formerly the stemma module of the chartulary crate" (`crates/hodograph/Cargo.toml:6`).

### Contradictions

- none

### Recommended action

- mark-historical (banner: scholia was folded into chartulary's `rdf` module and now lives at `portolan/src/rdf.rs`) plus fix-refs (generic graph substrate plan -> `mere/design_docs/archive_docs/2026-10-28/`; `linked-data` -> mere's `crates/graph/engine`; stemma -> hodograph)

### Notes

- Holds: `Addressed` to subject with `urn:chart:` skolem IRIs (`portolan/src/rdf.rs:15-17`); `schema:name` / `schema:keywords` (`rdf.rs:34`, `:36`); predicate-less edges not projected (`rdf.rs:19-21`, test `app_private_edges_do_not_project` at `:282`); `to_quads` / `to_jsonld` / `to_nquads` (`rdf.rs:120`, `:144`, `:188`); the roadmap items are still future (`rdf.rs:23-25`); its own small `Term` model (`rdf.rs:40`).
- `portolan/src/rdf.rs:11-12` itself still tells consumers to use `chartulary::rdf`, which is now a re-export path. That is a code comment, outside this audit. Section 4's "codicil appends the amendments" now reads against the renamed envelope.

## eidetic_docs/research/2026-09-04_eidetic_review_brief.md

- disposition: historical-unmarked
- status line: "Review brief. Findings only; every recommendation ends in a question for Mark rather than a change." - accurate: yes
- claims checked: 16 - holds: 6, stale: 10, unverifiable: 0

### Stale claims

- Lines 12-14: `eidetic-search` "moved ... to `crates/intel/eidetic-search`" in mere; mere has no `crates/intel`, and the crate is `eidetic/crates/eidetic-search`.
- Lines 26-35: the crate table uses mere-era paths (`crates/eidetic/...`) and package names (`mere-eidetic`, `mere-eidetic-search`); the packages are `eidetic` (`crates/eidetic-core/Cargo.toml`) and `eidetic-search` under `eidetic/crates/`.
- Lines 35 and 98-110: `eidetic-search` is "the tantivy trail index"; its package description is "in-tree BM25, prefix candidates, reports and ranking fusion", with no tantivy dependency (`crates/eidetic-search/Cargo.toml`, `src/bm25.rs`). `TrailIndex` survives at `src/index.rs:154`.
- Lines 34 and 71-73: `hagiograph` is "26 lines ... No implementation yet."; it is 831 lines with the description "The history organ ..." (`crates/hagiograph/Cargo.toml`).
- Lines 46-53: `chartulary` is the container graph with `stemma/` and `rdf.rs` inside; it is now a transitional re-export (`crates/chartulary/Cargo.toml` description), the graph is `portolan`, the RDF projection `portolan/src/rdf.rs`, the lineage layer `hodograph`.
- Lines 84-88: pack signing "reaches mere's `identity` crate"; `identity` is dramatis's `personae` package (`eidetic/Cargo.toml:40-43`), used at `crates/eidetic-core/src/pack.rs:49`.
- Lines 114-116: turnstone's `trail_memory.rs` is 784 lines and uses `TrailIndex`, `FusedHit` and `fuse`; it is 406 lines (`turnstone/src/trail_memory.rs`) and no turnstone source names `TrailIndex`. Turnstone now uses `eidetic_search::query` and `compare` (`turnstone/src/action/update.rs:28`).
- Lines 289-290: `chartulary::stemma::TransitionKind`; it is `hodograph::TransitionKind` (`crates/hodograph/src/lib.rs:138`).
- Lines 320-324: `mere-linked-data` at `crates/graph/linked-data`; that path is absent in mere, and the job is in `mere/crates/graph/engine` (`Cargo.toml:8`).
- Lines 338-339: `ZipBackend` has "zero consumers"; `woodshed/ports/hocket/crates/hocket-genet/Cargo.toml:71` enables `muniment` feature `zip`.

### Contradictions

- Cross-doc: section 5 leaves questions 1-4 open and section 2 recommends retiring tantivy pending Mark; `2026-09-07_lighter_recall_and_standards_ledger_brief.md:230-236` records the rulings on this brief's questions, and the BM25 replacement has landed. This brief has no forward pointer.

### Recommended action

- mark-historical (banner: written in mere before Eidetic became its own repository, so paths and package names are mere-era; its questions were taken up and ruled in the 2026-09-07 lighter-recall brief; tantivy was retired for the in-tree BM25 in `eidetic-search`)

### Notes

- Holds: muniment's four pieces and feature-gated backends (`crates/muniment/src/lib.rs:66-82`); `TraceTransition`'s ten variants (`crates/eidetic-core/src/browsing/mod.rs:112-125`); the `lineage` feature still enabled by no manifest across the checked repos (`crates/eidetic-core/Cargo.toml:103`); byte dedup by blake3 (`muniment/src/blob.rs:85`) and content-derived manifest ids (now at `eidetic-core/src/payload.rs:40-41`, not `typed.rs:118-120`); the platform boundary and redb/OPFS plan links resolve under `mere/design_docs/archive_docs/2026-10-06_completed_plans/`.
- The `cargo tree` crate counts (lines 144-150) describe a dependency that no longer exists and were not re-run.

## eidetic_docs/research/2026-09-07_lighter_recall_and_standards_ledger_brief.md

- disposition: historical-unmarked
- status line: "Brainstorm brief with Mark. Research, contradictions, ideas and a proposed ledger; no code changed. Every ruling is Mark's." - accurate: yes
- claims checked: 15 - holds: 9, stale: 6, unverifiable: 0

### Stale claims

- Lines 40 and 232 link the search surface wiring plan at `design_docs/mere_docs/implementation_strategy/2026-08-12_search_surface_wiring_plan.md`; it is archived at `mere/design_docs/archive_docs/2026-10-28/2026-08-12_search_surface_wiring_plan.md`.
- Line 30: `TraceEvent` "carries `url` and `title` only" at `crates/eidetic/eidetic-core/src/browsing/mod.rs:92-93`; the path is now `eidetic/crates/eidetic-core/src/browsing/mod.rs` (`TraceEvent` fields at `:132-145`), and page text has its own store (`PageTextRef`, `PageTextStore`, `crates/eidetic-core/src/lib.rs:118`).
- Line 32: `turnstone/src/browse.rs:517-518`; the file is 102 lines.
- Line 53: the quote "re-minted from the corpus, never repaired" at `turnstone/src/trail_memory.rs:157`; no turnstone source contains it, and the file is 406 lines.
- Section 2 table, line 75: "tantivy (today)"; `eidetic-search` is now the in-tree BM25 with no tantivy dependency (`crates/eidetic-search/Cargo.toml`, `src/bm25.rs`).
- Lines 117-118: "Nothing computes a frecency"; `crates/eidetic-core/src/browsing/frecency.rs` is that fold.

### Contradictions

- none

### Recommended action

- mark-historical (banner: the ruled directions landed: in-tree BM25 in `eidetic-search`, frecency in `eidetic-core/src/browsing/frecency.rs`, the UAX #29 tokenizer as Genet's `genet-text`) plus fix-refs (wiring plan link -> `mere/design_docs/archive_docs/2026-10-28/2026-08-12_search_surface_wiring_plan.md`)

### Notes

- Holds: cited commits resolve (mere `0a8198ba29` and `8b8b039`, genet `5af76a0cb8`, turnstone `c6ee31ed92`); the capture plan link resolves under `mere/design_docs/archive_docs/2026-10-06_completed_plans/`; W6c and W6d are in the archived wiring plan (`:83`, `:89`); `genet/components/genet-render/src/inspect.rs` (`ContentReport`) and `genet/components/shared/document-session-api/src/a11y.rs` exist; fleece's `extract_text` / `extract_main_text` exist at `genet/components/fleece/src/lib.rs:562`, `:805` (cited `:558`, `:821`, line drift only); the relative WPT census link resolves to `genet/design_docs/2026-09-06_web_platform_wpt_census.md`; the ledger exists at `genet/design_docs/2026-09-07_standards_to_features_ledger.md`; the Genet-owned segmenter landed (`genet/components/genet-text`, consumed at `crates/eidetic-search/src/tokenize.rs:9`, `:16`); the review brief link resolves.
- The engine survey rows for external crates (`bm25`, `probly-search`) and Mozilla's ranking doc were not re-checked; they are offered as 2026-09-07 survey facts and were not counted.
