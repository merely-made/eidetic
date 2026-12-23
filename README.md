# Eidetic

Eidetic is the experimental data-root workspace of the Merely stack: durable
byte stores, event-sourced resource graphs, quad indexes, replicated operation
logs, signed `mere.pack/2` envelopes, participant petitions, and repository
governance tools. Promoted from [Mere](https://github.com/merely-made/mere) on
2026-10-19 so applications compose these libraries without taking Mere's engine
or host shell.

## Workspace

| Crate | Path | Role |
| --- | --- | --- |
| `muniment` | [`crates/muniment`](crates/muniment) | Byte backends, immutable blobs, mutable slots, journals, and atomic file/DB operations (`muniment-opfs-probe` tests browser OPFS) |
| `periplus` | [`crates/periplus`](crates/periplus) | Event-sourced resource graph, attributed edits/assertions, facets, and RDF projection |
| `hodograph` | [`crates/hodograph`](crates/hodograph) | Owner-scoped Stemma encounter lineage across branching visits |
| `quadstore` | [`crates/quadstore`](crates/quadstore) | Quad index over dense term IDs, sorted for every pattern and packed in small blocks |
| `fieldbook` | [`crates/fieldbook`](crates/fieldbook) | Portable data definitions for graph fields, couplings, and edge paths |
| `chartulary` | [`crates/chartulary`](crates/chartulary) | Transitional git-only re-export shim for `periplus`, `hodograph`, `quadstore`, and `fieldbook` |
| `eidetic` | [`crates/eidetic-core`](crates/eidetic-core) | Typed retained content, `mere.pack/2` CBOR/COSE envelopes, capture core, and schemas |
| `eidetic-search` | [`crates/eidetic-search`](crates/eidetic-search) | Rebuildable BM25 lexical recall, ranking fusion, and the `GoalEmbedder` trait |
| `stickleback` | [`crates/stickleback`](crates/stickleback) | Replicated operation log storage, policy-before-insert admission, epochs, and group state |
| `mere-proofs`, `mere-framing`, `state-witness` | `crates/proofs`, `crates/framing`, `crates/state-witness` | Typed digests/commitments, record framing, and deterministic state replay witnesses |
| `mere-edit` | [`crates/source-edit`](crates/source-edit) | Revision-bound UTF-8 source edit proposals |
| `hagiograph`, `impresa` | `crates/hagiograph`, `crates/impresa` | Product-driven standing marks/deep-time seam and validated association records |
| `servitor` | [`crates/servitor`](crates/servitor) | Scoped participant petitions, graph admission, watches, and run reduction |
| `responsa`, `line-ceiling`, `house` | `crates/responsa`, `crates/line-ceiling`, `crates/house` | Doctrine/case decision indexer, 600-line source check, and unified git-hook CLI (convergence, patches, cycles, `refs/notes/resolved`) |

## Boundaries

Eidetic sits at the bottom of the data tree: model execution (`esp`) lives in
[Distillery](https://github.com/merely-made/distillery), live network sessions
(`murm-sync`) live in [Murm](https://github.com/merely-made/murm), identity and
custody live in [Dramatis](https://github.com/merely-made/dramatis), community
ACLs live in [Gemot](https://github.com/merely-made/gemot), and document
routing lives in [Inker](https://github.com/merely-made/inker). Active plans
live in [`design_docs/DOC_README.md`](design_docs/DOC_README.md).

## Build and check

```sh
cargo test --workspace
cargo check --workspace --no-default-features
```

Builds on stable Rust (`rust-toolchain.toml`, MSRV 1.97.1). `Cargo.lock` is
untracked (`house resolved show <commit>`); enable commit hooks with
`prek install` and run `prek run --all-files`.

## License

MPL-2.0.

---

*This readme is periodically refreshed with an automated workflow. I edit as needed but take it with a grain of salt!*
