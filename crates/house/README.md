# house

The family's git-hook tooling and repository checks as one command, so a repository's
`.pre-commit-config.yaml` names one tool and nothing is copied between
repositories.

```text
house line-ceiling [--config PATH] FILE...
house decisions check | regen [--stage] | lookup ... | anchors ...
house resolved record | push | show COMMIT [--write [--force]]
house hooks [--no-decisions] [--bans DIR]... [--lints DIR]... [--patches] [--clippy ARGS]... | house hooks --check
house cycles [--family-dir DIR | --remote] [--repo NAME]... [--allowlist PATH] [--dev-warn] [--strict-locks] [--verbose] [--json]
house doc-audit [--json] [--root DIR] [--docs DIR] [--ledger DIR] [--snapshot PATH] [--corrections PATH] [--moved-out PATH] [--receipt-relocations PATH] [--workspace DIR] [--snapshot-sha256 HEX]
house patches --from URL [--branch BRANCH] [--forks PREFIX] [--manifest PATH]... [--family-dir DIR | --remote] | house patches --check [--family-dir DIR | --remote]
house convergence [--manifest PATH]... [--repo NAME] [--rows FEATURE,...] [--targets TRIPLE,...] [--all] | house convergence --list
house lints | house lints --check [--manifest PATH]...
house duplicates [--manifest PATH]... [--repo NAME]
house watch --floor-gb GB --build-dir DIR [--interval SECS] -- COMMAND [ARGS]...
house checkouts prune [--cargo-home DIR] [--dry-run]
house builds prune [--root DIR] [--cache-gb GB] [--total-gb GB] [--idle-mins MINS] [--dry-run]
house remote --host HOST --floor-gb GB [--branch B] [--repo NAME] [--record PATH] [--interval SECS] [--ssh PROG] [--house PROG] -- COMMAND [ARGS]...
house remote fetch --host HOST (--run ID | --latest --repo NAME) [--wait] [--record PATH] [--ssh PROG] [--house PROG]
house remote tests LOG
house suites list | path SUITE | state SUITE [--within FOLDER] | check [SUITE]... | refresh [SUITE]... [--to COMMIT]  (each with [--dir DIR])
```

## suites

Finds the outside standards tests in `paredros`, cloned beside the repository
that this runs in, through the [paredros](../paredros) crate that the Rust tests
use. `PAREDROS_DIR` or `--dir` names another copy. SUITE is a suite's `path` in
`suites.toml`.

- `list` prints each suite's path, upstream commit, date and name, and `path`
  the folder of one.
- `state` prints one JSON object for a script to record: `suite`, `folder`,
  `commit` (upstream's), `date` and `tree` (the Git id of the suite's files,
  which a change elsewhere in paredros does not move). It fails when files below
  `--within` differ from what Git has.
- `check` does that for whole suites, and wants each licence file in place.
- `refresh` moves suites to upstream's newest commit, or to `--to`, with one
  commit in paredros for each, and does not push. Without a name it takes every
  suite that is not `held`. It wants a clean copy to start from, and says when a
  licence file changed. In `suites.toml`, `only` lists the parts of upstream
  that the copy holds, `make` names a script that makes the files from a
  checkout of upstream (arguments: the checkout, the suite's folder, the
  commit), `file` names the only file of a suite without a repository, `finish` one that runs after the files are in place (argument: the
  commit), and `held` says why a refresh of everything leaves a suite alone.

## line-ceiling and decisions

`house line-ceiling` is the [line-ceiling](../line-ceiling) binary and
`house decisions` the [responsa](../responsa) binary, called through their
library entry points (`line_ceiling::run`, `responsa::cli::run_args`): same
arguments, output and exit codes. Both standalone binaries stay.

## resolved

No `Cargo.lock` is tracked. What cargo resolved for a commit is kept as a git
note on that commit under `refs/notes/resolved`, so an old build can be
rebuilt. This is a port of the `record-resolved.sh` script the repositories
carried.

- `record` (post-commit): at the repository top level, for every tracked
  `Cargo.toml` with a `Cargo.lock` beside it on disk, in path order, appends
  `# ---- <path>` and the lock's bytes, then attaches the text to `HEAD`,
  replacing any note there. It always exits 0, printing one line to stderr
  when the note could not be attached. It then starts the daily checkout prune
  (see `checkouts` below).
- `push` (pre-push): nothing when `RESOLVED_NOTES_PUSH` is set. Records first
  when `HEAD` has no note (a rebase leaves notes behind), fetches the remote's
  notes into `refs/notes/resolved-remote`, merges them with `cat_sort_uniq`,
  and pushes the notes ref with `RESOLVED_NOTES_PUSH=1` so the hook does not
  recurse. The remote is `PRE_COMMIT_REMOTE_NAME`, else `origin`. It never
  exits non-zero: a failure here must not block a branch push. A failed
  fetch, merge or push prints one line to stderr naming the ref, the remote
  and git's first error line; a remote with no notes yet stays quiet.
- `show COMMIT` prints the note. With `--write` it splits the note on its
  headers and writes each lock back to its path, refusing (and writing
  nothing) when any of them exists unless `--force`, and refusing any path
  that would leave the repository. Then build with `--locked`.

Fetching the notes in a fresh clone:
`git fetch origin refs/notes/resolved:refs/notes/resolved`.

## hooks

`house hooks` prints the canonical hook file, rendered from
[`src/template.yaml`](src/template.yaml): line ceiling, decisions check,
`cargo clippy --all-targets`, and the two resolved hooks, with
`fail_fast: true` and the pre-commit, post-commit and pre-push hook types.
`default_stages: [pre-commit]` keeps every hook but the two resolved ones at
pre-commit: a hook with no stages would otherwise run at every installed
stage, and the notes push inside `resolved push` fires pre-push again, where
a stale line-ceiling failure once kept the notes from reaching a remote.

- `--no-decisions` drops the decisions check, for repositories with no
  `design_docs/decisions.toml`.
- `--bans DIR`, repeatable, adds a `house convergence` pass over the
  workspace at `DIR` (`.` for the repository root; see below): the
  convergence set and the family one-source rule, every feature, and
  cargo-deny's other bans where `DIR/deny.toml` exists, with duplicates
  allowed. Name the root and every nested workspace that ships (Eidetic's
  convergence plan D6).
- `--lints DIR`, repeatable, adds one `house lints --check` pass over the named
  workspaces (see below).
- `--deny` adds `cargo deny check bans`: the root with default features only.
  `--bans .` replaces it; `--deny` and `--deny-args` leave when no repository
  names them, and cannot be combined with `--bans`.
- `--clippy ARGS`, repeatable, adds a `cargo clippy ARGS` pass per use (for
  a feature the workspace build leaves off).
- `--patches` adds `house patches --check` (see below), which checks every
  tracked manifest carrying a `# house patches` block.

The file's first line records the command that wrote it, for example
`# house hooks --deny --clippy '--all-targets -p mere-rdf --features mere-rdf/query'`.
`house hooks --check` reads that line from `.pre-commit-config.yaml` in the
current directory, renders the same options, and exits 1 with one line when
the file differs. A repository refreshes its file with
`house hooks <its options> > .pre-commit-config.yaml`.

Options: `--no-decisions`, `--regen` (run `house decisions regen --stage`
before the check), `--bans DIR` for each workspace, `--lints DIR` for each
workspace, `--deny`, `--deny-args ARGS` (arguments between `cargo deny`
and `check bans`), `--clippy-base ARGS` (the first clippy pass, when
it is not `--all-targets`), `--clippy ARGS` for each further pass, and
`--local FILE` for a repository's own hooks: a YAML list at column 0, kept in
the repository and appended after the fixed hooks. The first line of the
generated file records the options, so `--check` needs none.

In the template a `#{name` line opens a block kept only when its option is
on (`clippy` and `bans` repeat once per pass), `#}` closes it, and `{{key}}` is
filled in.

The hooks call `house` from the PATH (`language: system`); install it once per
machine with `cargo install --git https://github.com/merely-made/eidetic house`
and rerun that to update. No hook builds a private copy, and no tag is named.

## cycles

`house cycles` is a port of Mere's `scripts/check_family_cycles.py`: same
options, report and exit codes. It reads the checkouts under
`--family-dir` (default: the directory holding the current repository) or,
with `--remote`, shallow clones of every `merely-made` repository; builds the
workspace-root edge graph from every family `git` row; leaves out what
`support/family-cycles/allowed.toml` rules; and fails on any normal, build or
(unless `--dev-warn`) dev cycle that remains, or on an allowlist entry that
sits on no cycle.

The per-lock check (a cycle inside one resolved graph warns, and fails under
`--strict-locks`) takes each lock from the `refs/notes/resolved` note on the
checkout's `HEAD`, else from a `Cargo.lock` on disk. `--remote` fetches the
notes beside each clone. An expected lock root (a `[workspace]` directory, or
a package under none) with neither is printed as
`no resolved versions recorded: <repo>/<path>` and the check goes on with the
manifest edges; `--json` lists them under `unresolved_roots`. Unlike the
script, the walk does not follow directory links or junctions.

`house cycles --pushed` is the quick form, run by the pre-push hook. It reads
manifests only, as committed: this repository at `HEAD`, each sibling checkout
at the `origin/main` it last fetched. It fetches nothing and opens no lock, so
it takes seconds. The family directory is the one holding the main checkout,
also from a worktree, and the allowlist is Mere's. Of two checkouts of one
repository it reads the one whose `origin/main` is newer; the full check, which
reads working trees, refuses to choose. It fails when a cycle that
is left runs through this repository, and only reports one that does not. A
sibling fetched long ago is judged as of then; `--remote` is the full check.

## doc-audit

`house doc-audit` is a port of Mere's `scripts/mere_doc_judgment_audit.py`:
same report, `--json` and exit codes. It walks `design_docs/` (skipping
`archive_docs`), reads the D2 judgment records in
`support/doc-audit/d2/batch_*.md` and the legacy snapshot beside them, and
reports each active document lacking a record and each record for a document
no longer active. The root is the current repository (`--root` to change
it); the other paths default to the script's and resolve under the root. An
absent snapshot, corrections file or moved-out list counts as empty, so the
audit runs in a repository that has only the two directories.

## patches

Cargo applies `[patch]` only in the workspace being built, so a fork an
upstream (Mere) takes in its `[patch.crates-io]` does not follow it into the
repositories that depend on it: each of them resolves the unpatched crate and
carries two versions of whatever the fork moved. `house patches`, run in a
consumer, writes the upstream's fork rows into the consumer's own
`[patch.crates-io]`, and `--check` fails when they drift. The owner's ruling
(2026-11-14), on how the Oxigraph fork reaches Mere's consumers: "As D159, but
the rows are generated: `house` reads Mere's patch table and writes the
matching rows into each consumer, with a check that fails when they drift. No
hand-copied rows; one more thing `house` does."

- **The upstream** is named by its git URL, as the consumer's own dependency
  rows spell it: `--from https://github.com/merely-made/mere.git`. Its root
  `Cargo.toml` is read at `origin/<branch>` (`--branch`, default `main`) in
  the checkout under the family directory whose `origin` is that URL (https,
  ssh and scp forms and a trailing `.git` compare equal). The family
  directory is `--family-dir`, else the directory holding the current
  repository's main checkout: the same siblings `house cycles` reads, also
  from a linked worktree. Nothing is fetched: fetch the upstream first.
  `--remote` reads a shallow clone of the URL instead.
- **The rows carried** are the upstream's `[patch.crates-io]` rows whose
  `git` URL starts with `--forks PREFIX`, default `https://github.com/mark-ik/`,
  where the owner's patch-only forks live (one repository per crate). Path
  rows and family rows (`eidetic`, `muniment` in Mere's table) are the
  upstream's own business and are not carried. A carried row must be strings
  only and must not name `rev` or `tag`: rows follow branches. Its fields are
  copied in the upstream's order.
- **The rows kept** are those whose crate is in the consumer's graph. The
  workspace is resolved with `cargo metadata --all-features` (every target,
  as the lock's resolve), from the manifest's directory, with every carried
  row applied through `--config` (which wins over the manifest's own rows);
  a row is kept when its crate resolved from the row's URL. A row for a crate
  not in the graph would make cargo warn that the patch was not used, so it
  is dropped. Resolving can fetch the fork and the registry index; it writes
  the untracked `Cargo.lock` as any cargo command does.
- **The block** sits at the end of the manifest's `[patch.crates-io]`
  (before any comment heading the next table), or in a new table at the end
  of the file, and is rewritten in place on the next run:

  ```toml
  # house patches --from https://github.com/merely-made/mere.git
  # Written by `house patches` (eidetic, crates/house) from the upstream's [patch.crates-io]; `house patches --check` fails when they drift.
  oxrdf = { git = "https://github.com/mark-ik/oxigraph", branch = "mark-ik/0.5" }
  # end house patches
  ```

  Rows are sorted by crate. The first line records `--from`, and `--branch`
  and `--forks` when they are not the defaults. Every byte outside the block
  is kept, and the block takes the file's line ending. A hand-written row
  outside the block for a carried crate is refused, naming it: remove it, or
  the two would compete. `--manifest PATH`, repeatable, names each workspace
  root that needs rows (default `Cargo.toml`), for example Turnstone's root
  and `ports/graphshell/web/Cargo.toml`.
- **`--check`** finds every tracked `Cargo.toml` carrying a block, reads each
  block's first line for its options, recomputes the rows against the
  upstream's current table and the consumer's current graph, and prints one
  line per manifest that differs (rows missing, extra or changed, or the
  block edited), exiting 1. It takes no row options; `--family-dir` and
  `--remote` only say where the upstream is. With no block anywhere it fails.
- **No upstream commit is recorded.** The block follows the upstream's
  branch as every family row does; a commit in it would go stale with every
  upstream commit and fail the check for nothing. `--check` compares with the
  table at the fetched `origin/<branch>`, so it is as fresh as the last fetch.
## convergence

`house convergence` fails when a crate of the *convergence set* resolves at
two versions, or a family crate arrives from two sources. Any other duplicate
passes: those are the watch list. The owner's rulings: "Two tiers", "Seam
set", "Family crates, one source" (Mere's one-version plan D10, D13, D14,
2026-11-28) and "house checks it itself" (Eidetic's convergence plan D1,
2026-11-30).

- **The list** is [`src/convergence.toml`](src/convergence.toml), compiled
  in; `--list` prints it. A `[[group]]` names crates by name or by a prefix
  ending in `*`. `family` holds the git URL prefixes of family sources; a
  crate is family when any copy of it comes from one of those or from a path,
  and needs no row. A change to the list is a commit here and a reinstall.
- **What is counted** is what each workspace builds, as cargo's own
  resolver has it: `cargo tree --workspace --all-features --target all -e
  normal,build` from the manifest's directory. An optional dependency counts
  only where its features are on, and a crate reached only through
  dev-dependencies does not count. (`cargo metadata` unifies features across
  targets and dev-dependencies and lists crates no build links: in
  Turnstone, 13 more duplicates than cargo-deny counts.) `--manifest PATH`,
  repeatable, names each workspace root (default `Cargo.toml`).
- **What fails:** a set crate with two versions; a family crate with two
  versions, or with one version from two sources (two refs of one repository
  are two sources). A third-party set crate from two sources at one version
  passes. Each failure names the crate, its group, and every copy with its
  source and up to four of the packages that hold it. Exit 1; 2 for a cargo
  or usage error.
- **A grant** is the owner letting one version of a crate through in one
  repository: a `[[grant]]` row with `repo`, `crate`, `version`, `by` (his
  words and the date) and `until`, and optionally `workspaces`, the
  workspace directories it applies in (`["."]`, the root, when absent). The
  repository is `--repo`, else the last segment of the checkout's origin URL.
  A grant that lets nothing through in the workspaces checked fails the run
  when it names one of them, so it leaves when its duplicate does.
- **Other bans.** Where a workspace keeps a `deny.toml` beside its
  manifest (wrappers, denied crates), `cargo deny --manifest-path M
  --workspace --all-features --config DIR/deny.toml check -A duplicate bans`
  runs after the check: duplicates are this check's, so cargo-deny allows
  them, and a stale skip row there only warns. A workspace with no
  `deny.toml` runs no cargo-deny.
- **Split locks** (D25). A `Cargo.lock` that holds one git source at two
  revisions fails the run with one line per source: the revisions and the
  packages at each. A fresh resolve never writes such a lock; a scoped
  `cargo update -p` does, cargo still builds from it, and cargo-deny
  panics reading it, so no cargo-deny runs for that workspace. `cargo
  update -p` on the packages left behind puts the source at one revision.
- **Targets** (D23). Each pass runs once per target, so a split only one
  build could link fails and one spread across platforms does not: x86_64
  Windows, aarch64 and x86_64 macOS, x86_64 Linux, and wasm32 when a
  workspace member names `wasm-bindgen`, `js-sys` or `web-sys`.
  `--targets` names others. A finding lists the targets it shows on.
- **Rows** (D19). `--rows wgpu-28,wgpu-29,wgpu-30` is for a workspace
  whose crates pick a dependency line through mutually exclusive features.
  Instead of one every-feature pass it checks each member alone with its
  default features (a demo is its own host), then once per row: the members
  that offer the row, with every feature except `default` and any that turns
  on another row, here or in a dependency (`dep/row`). Findings carry the
  pass in brackets.
- **Notes.** Each run prints a note, without failing, when a
  `.cargo/config.toml` (or `.cargo/config`) above the workspace patches or
  replaces sources, since a fresh clone may then resolve two sources the run
  merged, and when the workspace's `Cargo.lock` is more than a day old. A
  family URL is recognized in any spelling (https, http, ssh, scp, any case,
  with or without `.git`).
- **`--all`** also prints every duplicated crate with its versions and
  sources, one line each, set or not. The exit code is unchanged.

## lints

`house lints` prints the family's lint baseline, the twelve lints of the code
hallmarks plan's D3 at `warn`, ready to paste into a workspace's `Cargo.toml`.

`house lints --check` checks the workspace of `./Cargo.toml`, or each workspace
named with `--manifest`, and exits 1 when:

- `[workspace.lints]` leaves out one of the twelve or sets it to `allow`; `warn`,
  `deny` and `forbid` pass;
- a member does not say `workspace = true` under `[lints]`;
- an exception is stale.

Exceptions sit in `lints.toml` beside the workspace's `Cargo.toml`. Each names one
lint or one member directory and gives its reason, and fails once it lets nothing
through:

```toml
[[exception]]
member = "crates/bindings"
reason = "Generated; the generator writes its own lint table."

[[exception]]
lint = "clippy::todo"
reason = "..."
```

The check reads manifests only. Clippy reports the lints themselves.

## duplicates

`house duplicates` writes the watch list (Eidetic's convergence plan D4):
`duplicates.toml` beside each workspace manifest, with every duplicated crate
`house convergence` lets pass. For each copy older than the newest, each
holder is classed:

- `family`: a family crate, updated in its own repository;
- `drops it`: its newest release no longer admits the older version
  (`newer` names that release);
- `still needs it`: its newest release still requires it;
- `latest`: it is at its newest release;
- `goes with it`: the holder is itself an older copy of a duplicated crate,
  and leaves when that copy's holders move;
- `git` and `unknown`: a git holder with no crates.io releases, or releases
  that could not be read.

A holder's releases come from the crates.io sparse index, one `curl` run per
workspace for every holder (`curl -K` with a config file, `--parallel`;
the owner's ruling D10). Yanked releases are passed over, and a release
holder moves only to releases. The file is rewritten only when it changes,
and the actionable holders (`family`, `drops it`) are printed. No hook reads
it; the weekly sweep rewrites and commits it.

## watch

`house watch` runs a command in one build directory under a free-space floor
(long-runs D22, Graphshell's `2026-11-28_long_runs_plan.md`). It replaces the
lane scripts that killed every `cargo.exe` on the machine.

- `--build-dir DIR` is set as `CARGO_TARGET_DIR` and `CARGO_BUILD_BUILD_DIR`,
  overriding the caller's, so a hooked commit run under it
  (`house watch ... -- git commit ...`) builds there and not in a second
  directory. `CARGO_INCREMENTAL=0`, `CARGO_BUILD_JOBS=4`,
  `CARGO_PROFILE_DEV_DEBUG=0` and `CARGO_PROFILE_TEST_DEBUG=0` are set only
  where the caller has not set them.
- `--floor-gb GB` is required; a GB is 2^30 bytes, as `Get-PSDrive` and
  `df -h` count it. Free space is read on the build directory's volume (its
  nearest existing ancestor before cargo makes it) every `--interval` seconds
  (default 10), the first read one interval after the start. A reading at or
  below the floor stops the command's whole process tree and exits 3;
  otherwise the command's own exit code comes back. A failed reading is
  reported once and never stops the command.
- Only the command's tree is stopped. On Windows the command runs in a job
  object of its own, and every process it starts joins it; a command that
  cannot be placed in one is killed at once rather than run unwatched. The
  job is set to end with its handle (D25), so if `house watch` itself dies,
  however it dies, the tree ends with it. The command is placed in the job
  just after it starts, since std has no suspended spawn: a process it
  started in that instant, before the placement, would escape. On Unix it
  leads a process group of its own, so a terminal's Ctrl+C reaches
  `house watch` and not the command, and a `house watch` that dies leaves
  the group running. Nothing is matched by image name.

## checkouts

With no locks every family commit a build resolves leaves a full copy under
`~/.cargo/git/checkouts`, and cargo's own collection waits months (D19).
`house checkouts prune` deletes every copy (`checkouts/<repo>-<hash>/<rev>`)
whose directory was last written over 48 hours ago, except the three newest
of each repository. The cargo home is `--cargo-home`, else `CARGO_HOME`, else
`~/.cargo`. `--dry-run` lists what would go on stdout and deletes nothing. A
copy's `.cargo-ok` goes first, so one left half deleted reads to cargo as not
checked out; the next build that names a deleted copy checks it out again from
`git/db`.

`house resolved record` starts the same prune at most once a day (D23): when
`<cargo home>/.house-checkouts-pruned` is over 24 hours old or absent, it
rewrites the stamp and starts `house checkouts prune` in the background. The
hook does not wait, since deleting a day's copies can take minutes; the report
goes to `<cargo home>/.house-checkouts-pruned.log`. The stamp is read and written only under
`.house-checkouts-pruned.lock`, created exclusively, so of two commits at once
one prunes and the other skips; a lock over ten minutes old is a crash's and
is cleared. Nothing in the prune fails a commit: an error is one line on stderr.

## builds

A machine that sets `CARGO_BUILD_BUILD_DIR` to a shared folder, such as
`C:/t/build/{workspace-path-hash}`, collects one build cache per checkout
there, and cargo never removes one. `house builds prune` deletes every cache
over 60 GB, then the least recently used until the rest hold 300 GB or less.
The next build of a checkout whose cache went is a cold one.

- The folder is `--root`, else the one `CARGO_BUILD_BUILD_DIR` names before its
  `{`. Only folders named by cargo's hash, such as `4e/aea03c0f07f684`, and
  holding its `.rustc_info.json` count or are deleted. The folder has to be on a
  local disk: on a network one cargo takes no locks.
- A cache is in use, and stays, while a cargo holds any of its `.cargo*lock`
  files, while a program runs from it, or when anything in it was written within
  the last six hours. Reading its `.rustc_info.json` counts too, but Linux may
  record a read only once a day. A cache over 60 GB that is in use does not push
  others out in its place.
- macOS lets a running program's file be opened for writing, which is how a
  program in use is told here, so there `house builds prune` deletes nothing.
- The limits are `--cache-gb`, `--total-gb` and `--idle-mins`, else `cache_gb`,
  `total_gb` and `idle_mins` in `house-builds.toml` in the shared folder, else
  the numbers above.
- A cache is renamed to `.pruned-*` and then deleted, so no build finds half of
  one. No cargo can take its locks during the rename, and it is looked at once
  more afterwards and goes back if a build or a program got in between. What
  could not be deleted goes on the next run.
- Only one prune works in a folder at a time. A second one says so and exits 1.
- `--dry-run` lists what would go on stdout and deletes nothing. Sizes add up
  file lengths, so a file with several hard links counts once for each.

`house resolved record` starts it at most once a day in the background, as it
does the checkout prune, with `.house-builds-pruned` in the shared folder as the
stamp, so a commit under another cargo home does not start a second one. When a
cache over the limits was in use, the stamp is set back so the next commit three
hours or more later tries again. `prek` hides what a passing hook prints, so a
prune that failed says so only in `.house-builds-pruned.log`, next to the stamp.

## remote

`house remote` runs a command on another host against a committed branch
and brings back a versioned JSON record (long-runs D31, Graphshell's
`2026-11-28_long_runs_plan.md`; the harness plan's ruling 4: bundle,
separate worktree, run, fetch the record). Run it inside the repository;
the host needs `git`, `cargo` and this `house` on its non-interactive PATH,
and key-based `ssh` (it passes `-o BatchMode=yes`).

1. Here: the branch (`--branch`, else the current one) must exist, and every
   worktree that has it checked out must be clean: `git status --porcelain`
   empty, untracked files included. A dirty, unknown or detached branch is
   refused before anything is sent. The repository's name is `--repo`, else
   the last part of `origin`'s URL, else the top-level directory's name.
2. `ssh HOST house remote heads --repo NAME` lists the commits the host's
   standing clone holds under `refs/lanes/`. When it already has the
   branch's commit nothing is sent; otherwise a bundle of
   `refs/heads/<branch>`, less those of the host's commits known here, is
   made in the temp dir: in full on first contact, incremental after.
3. `ssh HOST house remote receive ...` takes `~/lanes/.run.lock`, refusing
   a second run rather than queueing it, so a host builds one thing at a
   time (D5 (8)). It gives the run an id, `<repo>-<unix start>` (`-<n>`
   for a second start in the same second), writes it to `~/lanes/.run.id`
   and prints it as its first stdout line, which the caller shows at once
   with the `fetch` line to use if the connection drops. It takes the
   bundle from stdin (its size is on the command line; a short one is
   refused) into `~/lanes/inbox/<id>.bundle`.
4. It then starts `house remote run` detached (D33): on Unix in a session
   of its own (`setsid`), its stdin the open run lock, so the lock is held
   exactly as long as the run lives, and its stdout and stderr appended to
   `~/lanes/logs/<id>.log`. The run fetches the bundle into
   `refs/lanes/<branch>` of `~/lanes/<repo>`, a clone made on first contact
   and reused, deletes it, checks the commit out detached and runs
   `git clean -ffdx`, so the tree is the commit and a lock left by the last
   run does not stop this one resolving fresh. The command runs in the
   worktree under the `house watch` floor and environment (`--floor-gb`,
   `--interval`, the build directory `~/lanes/build/<repo>`, reused run
   after run, and the frugal settings), its output into the same log.
5. The run writes `~/lanes/records/<id>.json` (or `<id>.error` when it
   could not run). Meanwhile `receive` copies the log to ssh's stderr as it
   grows, and when the run ends prints the record on stdout. Here it is
   checked for its schema, written to `--record PATH` if given, printed, and
   summed up in one line on stderr. The exit code is the command's, 3 when
   the floor stopped it, 2 when nothing ran.

If the connection drops, `receive` goes with it but the run, its floor and
its lock go on, and

```text
house remote fetch --host HOST (--run ID | --latest --repo NAME) [--wait] [--record PATH] [--ssh PROG] [--house PROG]
```

asks the host (`house remote status`) for it: an ended run's record comes
back exactly as from `house remote`, with the same check and exit codes; a
run still going is reported with exit code 4, or with `--wait` followed (its
log from that point on stderr) until it ends; a run whose lock went with no
record (its `house` was killed) is an error. Windows hosts are not targets:
there the run is an ordinary child process.

`--ssh` names the ssh program. On Windows, run `house remote` where `ssh`
is Windows OpenSSH (`C:\Windows\System32\OpenSSH\ssh.exe`, first on
PowerShell's PATH), which reaches the Windows agent; Git Bash's `ssh` comes
first on its own PATH and does not, so from Git Bash pass `--ssh` naming
the OpenSSH one. `--house` names the host's
house, `~/` expanded there. `house remote tests LOG` reads a cargo test log
here into the record's `tests` and `results`, for comparing a local run with
a host's record test for test.

The record, schema `house-remote-v1`: `schema`, `host`, `started_unix`,
`repos` (each `name`, `branch`, `commit`, `bundle`: `full`, `incremental` or
`none`, `bundle_bytes`, `dirty_before` and `dirty_after`: the worktree's
porcelain count before and after the command), `worktree`, `build_dir`,
`command`, `floor_gb`, `outcome` (`exited` or `stopped`), `exit_code`,
`wall_s` (the command alone), `build_dir_bytes` (after the run),
`free_bytes_before`, `free_bytes_after`, `tests` (the sums of every
`test result:` line: `suites`, `passed`, `failed`, `ignored`, `measured`,
`filtered_out`), `results` (each test line as `binary`, `name`, `outcome`;
the binary is the `Running` line's executable without its hash, or
`doc-tests <crate>`) and `log`.

`repos` is a list so a run across several repositories needs no new
schema. Not built yet: such a run would bundle each named repository to its
own standing clone, and `receive` would write the lane's path patches as a
generated `.cargo/config.toml` in the primary worktree's root, pointing at
the sibling clones (`~/lanes/<other>`), as a lane's
`C:/t/<lane>/.cargo/config.toml` does locally; `git clean -ffdx` removes it
before the next run, since it is untracked.

## `house fleet` and `house --version`

```text
house --version
house fleet [--ssh-config PATH] [--eidetic DIR] [--host HOST]... [--local-only] [--force] [--dry-run] [--timeout SECS] [--ssh PROG]
```

`house --version` prints `house <version> (<7-char git sha>)`. `house fleet`,
run from a clean `eidetic` checkout (or with `--eidetic DIR`), installs `house`
locally first (renaming a running `house.exe` aside on Windows), reads concrete
`Host` stanzas from `~/.ssh/config` (grouping stanzas that share a
`HostKeyAlias` as ordered fallback routes to one machine), probes them in
parallel under `BatchMode=yes`, skips hosts already at the target `house
--version` unless `--force` is passed, ships a git bundle of `HEAD` into
`~/.cache/house-fleet/eidetic` to run `cargo install --path crates/house
--force`, and prints an aligned `host | status | version` table. On a machine
with no `~/.ssh/config`, and no `--ssh-config` or `--host` given, it installs
locally, prints a `fleet  skipped` row and exits clean.

`house hooks --sync [--family-dir DIR]` re-renders `.pre-commit-config.yaml`
from its `# house hooks` first line in the current checkout or across every
repository under `DIR`.
