# quadstore

A quad index over dense ids, and what is needed to give terms such ids. The
crate never learns what a term is.

- A `TermId` is a `NonZeroU32`. A rebuild gives new ids, so none is ever
  persisted.
- `QuadIndex` holds the default graph in three orders and the named graphs in
  six. The quads for a pattern that binds any of subject, predicate, object and
  graph are therefore next to each other.
- Rows are in blocks of up to 256. A block keeps each column in as few bits as
  the values in it need. 800,000 quads take 19 MB.
- A copy shares its blocks with the original. `QuadIndex::apply` puts rows in
  and takes rows out, and writes only the blocks that they are in. A reader can
  keep a copy while the original changes.
- `QuadIndex::count` and `QuadIndex::estimate` tell a query planner how many rows
  a pattern has, and about how many different terms and how evenly they are used,
  without reading them all.
- The `count` of a pattern's quads and `QuadIndex::counts`, which lists the
  different terms in one place with how many quads have each, skip through the
  blocks. They read rows one by one only where some are not in the view or say
  more.
- `QuadIndexBuilder` collects rows for a new index and can be stopped while it
  sorts them.
- `QuadIndex::derive` adds quads that follow from the held ones, and takes them
  back. They are in the same orders, and a quad that is held is not added.
- One index, three views: `View::Live` reads what is held, `View::History` also
  what was withdrawn, and `View::Combined` what is held and what was derived.
- `QuadMeta` carries `held`, and an optional asserter and statement.
- `Dictionary` keeps each term once and numbers it. Whoever keeps the terms in
  a form of their own, as Mere's engine does, takes `HashIndex` for that.

Mere's engine implements its SPARQL evaluator's dataset seam over this index.
`periplus::rdf::Term` works as a term as well. `examples/quads_apply.rs` times
building, reading, editing and deriving (`cargo run --release -p quadstore --example
quads_apply`).

No dependencies by default. The feature `parallel` sorts and packs on every core
and brings `rayon`.

## Where this came from

Until 2026-11-12 this was the `quads` module of the `chartulary` crate
(`chartulary::quads`). The design is ruled in Mere's
`design_docs/mere_docs/technical_architecture/2026-11-09_indexed_dataset_brief.md`
and `design_docs/mere_docs/implementation_strategy/2026-11-09_quad_index_plan.md`;
the split in Eidetic's
`design_docs/eidetic_docs/implementation_strategy/2026-11-12_portolan_plan.md`.
What each part does is written down in
`design_docs/eidetic_docs/technical_architecture/2026-11-09_chartulary_g3_quads.md`.

License: MPL-2.0.
