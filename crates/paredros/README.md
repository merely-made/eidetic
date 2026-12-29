# paredros

Finds the outside standards tests that sit beside a repository, and reads and writes the counts
they gave.

The tests are in [merely-made/paredros](https://github.com/merely-made/paredros), which lists each
suite with its upstream commit and licence in `suites.toml`. It holds about 200,000 files, so it is
cloned beside the repositories that use it and is never a Cargo dependency. This crate has only the
code that finds it.

```rust,no_run
let rdf = paredros::suite!("rdf-tests"); // for a test: it panics if the suite is not here
rdf.check("")?; // the files are the ones that Git and the list name
println!("{} at {}, tree {}", rdf.folder().display(), rdf.commit(), rdf.tree()?);
# Ok::<(), paredros::Error>(())
```

A missing copy is an error that names the command to get it. `PAREDROS_DIR` names another copy.
`Suites::beside` gives the error to a program instead of a panic.

`paredros::results` is the file `spec-results.toml` that merelyllc.com's list of standards reads:
one row for each standard, engine and graphics driver, with the tests that pass, the tests whose
result varies between runs, and the total. Use `Scorecard::read` for both the original v1 rows
and rows with an optional `outcomes` table beside `measured`. All four counts (`failed`,
`unsupported`, `outside_profile` and `untested`) must be present together. With `wpt_pass` and
`wpt_vary` they must add to `wpt_total`. Absent detail is unknown. `Results` still reads and
writes the original rows only, so a legacy rewrite cannot silently discard detail.

Versions 0.0.1 and 0.0.2 held the name for a game that is now `eponym`.
