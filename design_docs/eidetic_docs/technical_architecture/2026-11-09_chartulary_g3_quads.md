# chartulary G3: the quad index

**Date:** 2026-11-09
**Status (2026-12-26):** G3 landed on main on 2026-11-10 (`60f3d60`), with `QuadIndex::apply` (P4 of the plan below) from 2026-11-12 (`9992ab7`, `6cdc567`). The same day the module became the crate `quadstore` (`crates/quadstore`, portolan D4, `6596eea`); `chartulary::quads` survives only as an alias in the transitional `chartulary` shim. **`quadstore` 0.2.0 (2026-12-23) keeps the rows packed in small blocks, once in every order.** Until then there was one base table with lists of positions into it, as quad-index D4 ruled. Mark replaced D4 on 2026-12-24 (quad-index D11): the packed rows stay. **0.3.0 (2026-12-26) has derived quads as rows of their own state**, for Mere's ruling of one index for asserted and derived quads (engine-split D275). The text below is about 0.3.0.

This is P1 of Mere's quad index plan, `mere/design_docs/mere_docs/implementation_strategy/2026-11-09_quad_index_plan.md`, which carries out Mere's indexed dataset brief, `mere/design_docs/mere_docs/technical_architecture/2026-11-09_indexed_dataset_brief.md`. Rulings are cited by the keys those documents use: brief D1 to D5 and plan D1 to D11. 0.2.0 is part of Mere's standards and scale plan (`mere/design_docs/mere_docs/implementation_strategy/2026-12-22_standards_scale_plan.md`, L3). G2 (`2026-07-08_chartulary_g2.md`) named "a first real consumer" as G3.

## What G3 is

A quad index over dense ids, and what is needed to give terms such ids, with no dependency by default (brief D1, plan D2). Mere's engine supplies the terms and implements its evaluator's dataset seam over this index. Eidetic indexes the ids it is handed and never learns Mere's literal or reifier vocabulary.

- **`TermId`.** A `NonZeroU32` from 1 on, so `Option<TermId>` is four bytes. `TermId::DEFAULT_GRAPH` is `u32::MAX`, and no dictionary gives it out (plan D5).
- **`Quad` and `QuadMeta`.** A quad is four ids. Its meta says whether it is held, and has an optional asserter and statement: the fields a filter needs beside the triple (brief §3). Every distinct pair of quad and meta is a row (plan D6).
- **A row** has seven columns: the four ids in the sequence of its order, then its state (0 held, 1 derived, 2 withdrawn), the asserter and the statement, or 0 for none. Rows of one quad are therefore next to each other, with the held ones first.
- **A block** (`block.rs`) is up to 256 rows. Each column has the lowest value in the block and, for each row, the distance from it in as many bits as the greatest distance needs. A column with one value takes none, so the graph and the meta mostly cost nothing. Any row can be read without the ones before it.
- **`Sorted`** (`sorted.rs`) is all rows of one order: groups of up to 64 blocks, each group and block behind an `Arc`, with their first rows and row counts beside them. Finding a prefix is a binary search in the groups, one in the blocks and one in the block. An edit copies the groups and blocks that it falls in; a copy of the whole shares everything.
- **`QuadIndex`** has the default graph in three orders (SPO, POS, OSP) and the named graphs in six (the same three, and three with the graph first), so a read of the default graph never passes rows of the named ones. It also has a list of the named graphs, with how many rows of each state they have.
- **`pattern(s, p, o, graphs, view)`** takes the order whose first columns are bound, finds the range and reads it block by block. The end of a range is looked for from its start, because most are short. `Graphs` is `All`, `Named` or `One`. Each quad comes out once, with the first of its rows that the view admits: `View::Live` shows held rows, `View::History` also the withdrawn ones (brief D5), and `View::Combined` held and derived ones. A block whose rows all have one state and say no more is passed over or read without looking at the meta columns, and in one with held and derived rows only the state is read.
- **`count(s, p, o, graphs)`** is the number of rows in that range, without reading them. It counts withdrawn and derived rows and repeated quads too.
- **`estimate(s, p, o, graphs)`** is for a query planner: the same number, and two about the subjects, the predicates, the objects and the graphs of those rows. `different` is how many different terms there are. `alike` is how many rows have the same term as a row, on average over the rows; it is higher than rows / `different` when a few terms have most of the rows, as prolific authors do, and then a join over them gives more than the number of terms lets expect. For each place that is not bound it looks at 16 rows, evenly spread over the range, and counts the rows with the same term there. A row whose term has *n* rows counts for 1/*n* in `different`, so the rows of one term together count for one, and for *n* in `alike`. If there are few different terms it goes from one to the next and counts them. The answer is the same each time and exact for up to 16 rows.
- **`counts(s, p, o, graphs, place, view)`** lists the different terms that the quads of a pattern have in one place, each with how many of the quads have it. It needs an order with that place right after the bound ones, which 9 of the 12 combinations have in a named graph, and gives nothing for the others and for `Graphs::All`. A block that has one value there is counted without being read. The `count` of the iterator that `pattern` returns skips through blocks in the same way. Rows are read one by one only in blocks where some are not in the view or have an asserter or a statement.
- **`graph_names(view)` and `contains_graph(id, view)`** know only the named graphs that have a row in the view (plan D7).
- **`apply(asserted, withdrawn, removed)`** edits in place (plan P4, D9). Removed rows go first; an exact match goes, `held` included. Then rows are asserted, and the derived row of a quad goes when somebody holds it. A withdrawal names a row by quad, asserter and statement; the held row goes and the withdrawn one comes. Each order gets the difference, sorted, in one pass from the end. A block that gets too large is split, and a small one joins its neighbour. There is nothing to compact later. With more than 1,000 changes each order is done on a core of its own, and a group of blocks that gets very many is written anew (`sorted/many.rs`).
- **`derive(added, removed)`** takes derived quads back and then adds others. Such a row has no asserter and no statement, and there is none for a quad that is held. When the last holder of a quad withdraws it, the index does not know whether it still follows from the others: the caller, who has the rules, adds it again. Many quads are sorted like those of a build. Those that are there already are found by going through both in order, and each order gets the rest in one pass on all cores. **`clear_derived()`** takes all of them back and leaves the blocks alone that have none, and **`is_derived(quad)`** asks for one.
- **`QuadIndexBuilder`** collects rows. `finish_unless` sorts them and gives up within milliseconds when told to. The sort (`sorting.rs`) goes by one column at a time and keeps the order of equal rows, so each order comes from the one before it by one or two columns. With the feature `parallel`, sorting and packing run on every core through `rayon`.
- **`HashIndex`** finds an id by the hash of what it names, in pages of up to 1,024 slots behind an `Arc`. It grows a page at a time, so no single insert is slow. **`Dictionary<T: Hash + Eq>`** is a list of terms with a `HashIndex`, append-only: `intern`, `lookup`, `resolve`, `get`, `len`. A rebuild makes a new one (brief D2, D4). Mere's engine keeps its terms in a form of its own and takes only the `HashIndex`.

## Measured

`crates/quadstore/examples/quads_apply.rs`, 800,000 rows, release, on the quiet Y-PC (Core i7-4510U, two cores). The two were run in turns; the lower of two runs.

| | 0.1.0 | 0.2.0 | 0.2.0, `parallel` |
|---|---|---|---|
| build | 728 ms | 310 ms | 172 ms |
| memory after the build | 38.4 MB | 18.9 MB | 18.9 MB |
| memory after about 300 edits | 44.4 MB | 19.5 MB | 19.5 MB |
| read one quad | 0.0009 ms | 0.0005 ms | 0.0005 ms |
| read 112,500 quads of a predicate | 1.70 ms | 1.22 ms | 1.09 ms |
| first edit after a build | 2.60 ms | 0.43 ms | 0.47 ms |
| assert a statement (8 rows) | 1.37 ms | 0.13 ms | 0.13 ms |
| withdraw a statement (8 rows) | 0.005 ms | 0.094 ms | 0.095 ms |
| remove 8 held rows and add 8 withdrawn | 1.63 ms | 0.15 ms | 0.15 ms |

Withdrawing got slower, because a flag is now a column of the sorted rows and no longer a bit in one table.

With 10,000,000 rows, 0.2.0 takes 247 MB. A build takes 4.4 s on one core, reading a quad 0.0013 ms, asserting a statement 0.18 ms and withdrawing one 0.11 ms.

Looking for the end of a range from its start came later. The example now reads the quads of 51,000 subjects from all over the index instead of one quad again and again: 0.36 µs for each subject with 800,000 rows (0.47 µs before) and 0.62 µs with 10,000,000 (0.69 µs before).

0.3.0 takes as long as 0.2.0 for these edits and reads, and as much memory (`parallel`, four runs by turns). Only the count of one predicate's quads looks at one more column of each block, 0.025 ms instead of 0.022 ms. 800,000 derived rows come into the index of 800,000 held ones in 280 ms, take 18.4 MB and go again in 69 ms.

## Tests

`tests.rs` checks every one of the sixteen bound shapes in both views, and with every choice of graphs, against a brute-force filter over a generated dataset of 3,000 rows. It has exact duplicates, quads repeated with differing metas, four named graphs (one with only withdrawn rows) and the default graph. Further tests cover quads whose rows are in two blocks, `count`, `graph_names` and `contains_graph` in each view, the reserved id, and the memory of 80,000 quads (under 10 MB). `apply_tests.rs` checks `apply` against a build over the same final rows after random batches of edits, and that a copy made before an edit stays as it was. `estimate_tests.rs` compares `estimate` with exact numbers: equal for few rows, and between half and twice as many for 20,000. `sorted_tests.rs` does the same as `apply_tests.rs` for `Sorted` alone, with the rules for the sizes of blocks and groups checked after every edit, and with edits of a few rows, of many and of so many that the groups are written anew. `derived_tests.rs` checks every shape in all three views after random batches of held, withdrawn and derived quads against a filter over a set of rows, thousands of derived quads that come between the held ones, and which graphs have a name in which view when 1,500 quads or 7 at a time are removed. `counts_tests.rs` does so for the counts of blocks with one state or several. Of 109 alterations of the code, made one at a time, the tests notice all that can change an answer; the other twelve change only the work or the space. `sorting_tests.rs` compares the sort with the standard library's for up to 20,000 rows and stops a build at every place where it asks. `term_tests.rs` tests `HashIndex` and `Dictionary`, also with hashes that collide. An index of `periplus::rdf::to_quads` interned as `rdf::Term` is tested in `crates/periplus/tests/quadstore_rdf.rs` (portolan D7).

## Not here

The `spareval` seam, the `oxrdf` term type and the conformance layer are Mere's (plan P2). So is the id for a term that is not in the dataset: `TermId::from_u32` lets P2 name one that matches no row. Deriving reifier rows on read waits on a memory number (plan D1).
