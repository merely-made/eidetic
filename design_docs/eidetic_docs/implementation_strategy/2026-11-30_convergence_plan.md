# Convergence plan: house checks the convergence set and writes the watch list

**Status (2026-12-23):** in progress (Mark: "We can do the plan"). The
forks are answered (D1 to D26). P5, which D26 adds, is not started. P0 to P3 are done: every family repository runs the convergence hook and carries its watch list (see Progress). P4's weekly session has run: the inaugural run on 2026-11-30 and the first Sunday run on 2026-12-06 pushed their watch lists. Whether the device-version part of P4's done-condition was met is not recorded. Ahead of P4, the fleet was
brought level by hand that day: `house` on T-PC, S-PC, Q-PC, the M4 and Y-PC,
clean checkouts fast-forwarded, and 19 clean merged worktrees and 28 merged
branches removed on T-PC and Q-PC.

Mere's one-version plan
(`mere/design_docs/mere_docs/implementation_strategy/2026-11-13_one_version_plan.md`,
D10 to D16, 2026-11-28) split "no duplicates" in two. A short *convergence
set* of crates stays denied in the commit hook, and a family crate may come
from one source only. Every other duplicate is a *watch list* that `house`
writes and a weekly session sweeps. This plan is the `house` work that makes
that true; adopting it in each repository is the one-version plan's P0 and P4.

All measurements are at each repository's `origin/main` on 2026-11-30
(Eidetic `955c134`, Mere `9a23c1e02`), with cargo-deny 0.20.2.

## Decisions

- **convergence D1, house checks the set (Mark, 2026-11-30):** "house checks
  it itself (Recommended)". A `house` command resolves the graph as `house
  patches` does, matches the list's patterns, and fails on a second version
  of a set crate or a second source of a family crate. No rows are generated
  per repository. cargo-deny stays only where a `deny.toml` carries other
  rules, with duplicates allowed. Against generated cargo-deny `deny` rows
  per workspace.

  Links: draws on mere:one-version D10, mere:one-version D14 · plans convergence P0, P1 · summary house checks the convergence set from the resolved graph; cargo-deny keeps only the other rules.

- **convergence D2, the list is compiled in (Mark, 2026-11-30):** "A TOML
  file compiled into house (Recommended)". `crates/house/src/convergence.toml`
  ships inside the binary like the hook template; a change to the set is one
  Eidetic commit and a `house` reinstall. Against reading it from Eidetic's
  `origin/main` at run time, and a drift-checked copy in each repository.

  Links: draws on mere:one-version D13 · plans convergence P0 · summary The convergence list is one TOML file compiled into house.

- **convergence D3, what family means (Mark, 2026-11-30):** "merely-made git
  or a family path (Recommended)". A crate is family when any copy of it
  comes from a `merely-made` git URL or from a path inside a family
  checkout. A `mark-ik` fork is third-party: beside its registry original it
  is caught only when the crate is in the set and the versions differ.
  Against counting `mark-ik` forks as family, and `merely-made` git only.

  Links: draws on mere:one-version D14 · plans convergence P0 · summary Family is a merely-made git source or a path in a family checkout; mark-ik forks are third-party.

- **convergence D4, one generated file per workspace (Mark, 2026-11-30):**
  "One generated file per workspace (Recommended)". `deny.toml` loses its
  duplicate skip rows. `house` writes `duplicates.toml` beside each
  `deny.toml`: each duplicate, its holders, and whether a holder has a newer
  release or is family. The weekly sweep rewrites and commits it. Against a
  generated skip block inside `deny.toml`, and no file with a report only.

  Links: draws on mere:one-version D12, mere:one-version D15 · plans convergence P2 · summary The watch list is duplicates.toml beside each deny.toml, written by house.

- **convergence D5, grants sit in the compiled list (Mark, 2026-11-30):** "In
  the compiled list". Every exception Mark grants for a set crate is a row in
  `convergence.toml` naming the repository it applies to, so one place shows
  them all and a grant reaches a hook with the next `house` install. Against
  a hand-written grants file in the repository that needs it (recommended),
  and a skip row left in `deny.toml`.

  Links: draws on mere:one-version D10 · plans convergence P0 · summary Granted exceptions are rows in the compiled convergence list, each naming its repository.

- **convergence D6, one scope everywhere (Mark, 2026-11-30):** "Every shipped
  workspace, every feature (Recommended)". The set check covers the root and
  every nested workspace that ships, with every feature on, in every
  repository; what the eleven root-only repositories then surface comes to
  Mark. Against each repository keeping its present scope, and every
  workspace with default features.

  Links: draws on mere:one-version D11 · plans convergence P1, P3 · summary The set check runs over every shipped workspace with every feature, in every repository.

- **convergence D7, the sweep and the fleet (Mark, 2026-11-30):** asked where
  the weekly sweep runs: "Sweep this laptop's checkouts and all reachable
  fleet devices (the ones we ssh into and whatnot, linked by my root id here,
  right?)". Shown that the list is the same on every machine and that only
  this laptop and T-PC have `house`: "Compute once then bring devices
  current, however, RPC is currently down and SPC is up, but I wouldn't
  expect it to do much and you can install house on all of them I would say.
  And yes, i did mean persona". So the list is computed and pushed once, from
  this laptop's checkouts, a repository with another session's uncommitted
  work skipped and listed; then each reachable device (this laptop's SSH
  hosts, reached with the personae agent's key) gets `house` installed or
  updated and every clean checkout fast-forwarded, and the report names what
  was dirty, behind or unreachable. Against a cloud session on fresh clones
  (recommended), worktrees on this laptop, and a full sweep on every device.

  Links: draws on mere:one-version D15, convergence D2, convergence D5 · plans convergence P4 · summary The sweep computes the list once on the laptop, then installs house and fast-forwards clean checkouts on each reachable fleet device.

- **convergence D8, the sweep pushes (Mark, 2026-11-30):** "Push to main,
  report after (Recommended)". The sweep pushes its one-file commit to each
  repository's main and the report lists what it pushed. Against a branch
  per repository for Mark to merge, and reporting only at first.

  Links: draws on mere:one-version D15 · plans convergence P4 · summary The weekly sweep pushes its duplicates.toml commits to main and reports afterwards.

- **convergence D9, Sundays at 6:00 Eastern, every device (Mark, 2026-11-30):**
  "The others, let's get them all on the level. Install house, feel free to
  pull when the local checkouts are stale, and let's reconcile stray
  worktrees and branches with main before merge/prune. Sundays at 6:00AM
  Eastern?" and "for the inaugural run, when we have it set up, we can run it
  once". The weekly run is Sunday 06:00 America/New_York and runs once when
  it is first set up; every reachable device gets `house`, Y-PC included; on
  a device it also removes a worktree or branch that is clean and holds
  nothing beyond main, and lists the rest.

  Links: draws on convergence D7 · plans convergence P4 · summary The sweep runs Sundays at 06:00 Eastern and once at set-up, installs house everywhere, and prunes only clean worktrees and branches already in main.

- **convergence D10, the index through curl (Mark, 2026-11-30):** asked how
  `house duplicates` reads a holder's newer releases, with `cargo info`
  timed at 34.6 s for six holders and showing only the latest version: "curl
  subprocess (Recommended)". `house` fetches each holder's crates.io
  sparse-index file with `curl`, as it already runs `git` and `cargo`, and
  reads every version's requirements from it. Against an HTTP client crate
  in `house` (a TLS stack, with `ring`'s own duplicates) and `cargo info`.

  Links: draws on convergence D4 · plans convergence P2 · summary house reads holders' newer releases from the crates.io sparse index through curl.

- **convergence D11, our own holders are fixed now (Mark, 2026-11-30):**
  the survey of every shipped workspace found eight failing crates in five
  workspaces; three are held by family crates in other repositories
  (Turnstone's `taffy` 0.11.0-experimental under `incipit` in Graphshell, its
  `servo-media-*` 0.2.0 from Genet's git under `redshank-playback` in
  Woodshed, and Murm's `redb` 2.6.4 under `misfin` in Errand). "Fix them now
  (Recommended)": each holder moves in its own repository, gates green, then
  pushed. Against granting now and fixing later, and sizing each with Mark
  first.

  Links: draws on mere:one-version D10 · plans convergence P3 · summary Family holders of set and family duplicates are moved in their own repositories, not granted.

- **convergence D12, third-party holders at their latest are granted (Mark,
  2026-11-30):** "Grant until upstream moves (Recommended)". `accesskit`
  0.24.1 in Turnstone (servo 0.8.0) and `uuid` 0.8.2 in Genet and Turnstone
  (`ipc-channel` 0.23.1) are grants in `convergence.toml`, each naming what
  removes it. Against taking the two off the set, and forking the holders.

  Links: draws on convergence D5, mere:one-version D16 · plans convergence P3 · summary accesskit 0.24.1 and uuid 0.8.2 are granted until servo and ipc-channel move.

- **convergence D13, the turquet oracle is questioned (Mark, 2026-11-30):**
  Cleromancy's `deny.toml` calls the published `turquet` 0.1.0 beside the
  in-repo 0.17.0 deliberate. Mark: "I don't think that's deliberate. If it
  is, i question the plan there. It's probably receipt fetishism and
  unnecessary checks that don't hold up logically to what we need the crate
  to do." Offered a standing grant (recommended), renaming the oracle, or
  retiring it; none was taken. The arrangement is to be traced in
  Cleromancy and brought back before anything is granted or removed.

  Links: contradicts convergence D5 · plans convergence P3 · summary The published turquet beside the in-repo one is questioned, not granted; Cleromancy's reason is to be traced.

- **convergence D14, adoption runs everywhere, no repository skipped (Mark,
  2026-11-30):** "No skip, go for it. Worktree if a file you need to edit is
  being edited. If it's just uncommitted changes waiting in the wings, then it
  should just be committed." Every repository adopts the hook in one pass;
  where another session is editing a file adoption must change, adoption
  happens in a worktree off `origin/main`; uncommitted work nobody is
  editing is committed as the sweep rule in `~/.claude/CLAUDE.md` says.
  Against skipping busy repositories, and one repository first.

  Links: draws on convergence D6 · plans convergence P3 · summary Adoption goes to every repository at once, through a worktree only where an edited file is in use.

- **convergence D15, Genet's media controller gets its own crate (Mark,
  2026-11-30):** D11's fix for Turnstone's `servo-media-*` did not hold:
  Genet's `servo-media-player` is a fork carrying a 467-line `controller`
  module that crates.io's 0.8.0 lacks, and Redshank's playback uses it
  throughout. "Controller in its own crate (Recommended)": the controller
  and the types it needs move to a Genet crate of their own, Genet's player
  re-exports it, and Redshank depends on that crate alone, so Turnstone
  builds servo's media stack only. Against renaming Genet's media fork to
  `genet-media-*` (the check passes, both stacks stay) and a grant.

  Links: refines convergence D11 · plans convergence P3 · summary Genet's media controller becomes its own crate so Redshank leaves the media fork.

- **convergence D16, Cleromancy's charts move to turquet 0.17 (Mark,
  2026-11-30):** traced for D13: the published `turquet` 0.1.0 is not an
  oracle but the engine of the chart calculator (`analytic-ephemeris`,
  `src/ephemeris/analytic.rs`), left pinned to the registry when the in-repo
  0.17 took over the Sky timeline. "Port charts to 0.17 (Recommended)": the
  calculator moves to 0.17's `apparent` module, its engine string becomes v3
  naming 0.17, saved charts keep the engine they recorded, and the published
  dependency goes. Against measuring 0.1.0 against 0.17 first, and a grant.

  Links: refines convergence D13 · plans convergence P3 · summary The chart calculator moves to the in-repo turquet 0.17 and the published 0.1.0 leaves Cleromancy.

- **convergence D17, which workspaces are checked (Mark, 2026-11-30):**
  "Today's 29 plus the ten (Recommended)". The check covers every workspace
  gated today, plus the nested app workspaces a scan of every main found
  (Woodshed's `ports/hocket`, `ports/redshank`, `ports/ringdown`; Gemot's
  `crates/site-host`, `crates/site-model`; Isocosm's `eponym`, `mesocosm`,
  `shared/wing-integration`; Distillery's `crates/athanor`; Cleromancy's
  `authority-guest`; wgpu-graft's `demo-servo-iced`), plus the root of each
  repository with no duplicate gate (emblem, netrender, rtc, wgpu-cue,
  wgpu-scry, wgpu-weld). Against today's 29 only, and today's 29 plus the six
  roots.

  Links: refines convergence D6 · plans convergence P3 · summary The check covers today's 29 gated workspaces, ten nested app workspaces and six ungated roots.

- **convergence D18, Isocosm's winit waits for the fold (Mark,
  2026-11-30):** D17's new workspaces `eponym` and `mesocosm` resolve winit
  0.30.13 (held by `eponym-client`, `mesocosm-genet` and the `mark-ik/kiss3d`
  fork through Seiche's `tenant`) beside Cambium's 0.31.0-beta.4. "Grant
  until the fold (Recommended)": winit 0.30.13 is granted in those two
  workspaces until they fold into Isocosm and move with Cambium. Against
  porting the three holders to the winit beta now, and leaving the two
  workspaces out of the check. A grant now names its workspaces, so the root
  hook does not call it stale.

  Links: draws on convergence D12, convergence D17 · plans convergence P3 · summary winit 0.30.13 is granted in Isocosm's eponym and mesocosm until they fold in.

- **convergence D19, one pass per wgpu row (Mark, 2026-11-30):** wgpu-weld,
  wgpu-scry and wgpu-graft choose the host's wgpu through mutually exclusive
  features (`wgpu-28`, `wgpu-29`, `wgpu-30`), so D6's every-feature scope
  saw three wgpus no build links together. "One pass per wgpu row
  (Recommended)": `house convergence` takes features, and those repositories
  are checked once per row. Against default features only, and dropping the
  old rows.

  Links: refines convergence D6 · plans convergence P3 · summary Repositories that select wgpu by exclusive features are checked once per wgpu row.

- **convergence D20, audit fixes and notes (Mark, 2026-11-30):** an audit of
  the check against Cargo fixtures found the discarded path identities and
  git commits merge nothing Cargo can produce (two paths at one name and
  version refuse to resolve; one source and ref resolve to one commit; two
  refs stay two sources), and found three bugs. "Sure, on bugs 1, 2, 3": a
  family URL in any spelling (ssh, http, scp, case, `.git`) is family; a
  grant naming several workspaces is reported stale per workspace with
  advice to drop that one; and only a group that reads as a path is a path.
  On the two blind spots (a local `.cargo/config.toml` patch merging two
  sources a fresh clone keeps apart, shown with a fixture; a stale untracked
  lock, seen in Murm): "generating the note with the hook is probably fine".
  The check prints a note for each, and the weekly sweep runs `cargo update`
  before writing a watch list. Policy costs the audit listed and that stand
  as ruled: every target counts (as cargo-deny's default does), a third-party
  set crate from two sources at one version passes (D14), the set matches by
  name so renamed forks pass (`genet-taffy` beside `taffy` in Turnstone), a
  grant covers every source of its version, and every path is family (D3).

  Links: draws on convergence D1, convergence D3, convergence D14 · plans convergence P0, P4 · summary The audit's three bugs are fixed, and the hook notes local source patches and stale locks.

- **convergence D21, welding's cef-runtime implies wgpu-30 (Mark,
  2026-11-30):** checked per row, welding's `cef-runtime` brings the `cef`
  crate, which depends on wgpu 30.0.2 itself, so a wgpu-28 or wgpu-29 host
  using it links two wgpus. "cef-runtime implies wgpu-30 (Recommended)":
  the feature turns on `wgpu-30`, and the older rows are checked without it.
  Against a grant, and looking for a way to turn cef's wgpu off.

  Links: draws on convergence D19 · plans convergence P3 · summary welding's cef-runtime turns on wgpu-30.

- **convergence D22, wgpu-graft's demo frameworks are granted (Mark,
  2026-11-30):** each demo checked alone still splits through the framework
  it shows: gpui's taffy 0.13 (bite-gp) and a path freetype-sys 0.20.1 beside
  crates.io's 0.23, slint's taffy 0.10 (i-slint-core), iced's uuid 0.8.2
  (ipc-channel). "Grant them in wgpu-graft (Recommended)", each until its
  framework moves. Against leaving the demos unchecked, and forking the
  frameworks.

  Links: draws on convergence D12 · plans convergence P3 · summary The gpui, slint and iced demos' framework duplicates are granted in wgpu-graft.

- **convergence D23, one pass per target (Mark, 2026-11-30):** with every
  target in one graph, accesskit_consumer showed two or three versions held
  by the Windows, macOS and AT-SPI backends, which never build together.
  "Per target, everywhere (Recommended)": every check runs once each for
  x86_64 Windows, aarch64 and x86_64 macOS and x86_64 Linux, and for wasm32
  when a workspace member names wasm-bindgen, js-sys or web-sys; a finding
  lists the targets it shows on. Against per target for the rows
  repositories only, and keeping every target with a grant. Turnstone's root
  hook went from about 32 s to 99 s on the laptop.

  Links: refines convergence D6, convergence D20 · plans convergence P0, P1 · summary The check runs once per desktop target, and for wasm32 where a workspace builds for the web.

- **convergence D24, wgpu 31 waits for vello and cubecl (Mark,
  2026-12-04):** wgpu 31.0.0 came out on 2026-12-04, and wgpu-cue's
  `>=30.0.2` took it on a fresh resolve while Cambium, Genet, Netrender
  and the rest stay on a caret 30, so graphshell's `host/` held two wgpus
  and failed this hook. "Cap and wait": wgpu-cue takes a caret `30.0.2`
  like every other family manifest, and the family moves to 31 once vello
  and cubecl are on 31 upstream, so no fork carries a port ahead of its
  upstream. welding's `cef` crate also depends on wgpu 30.0.2 (D21) and is
  checked at the same time. Against capping and then moving at once with
  fork ports, and moving uncapped. When the family moves, wgpu-weld,
  wgpu-scry and wgpu-graft add a `wgpu-31` row and make it the default,
  keeping 28 to 30 ("Add a wgpu-31 row (Recommended)"); against dropping
  28, and replacing 30.

  Links: refines convergence D19, convergence D21 · summary wgpu-cue is capped at 30; the family moves to 31 after vello and cubecl, adding a wgpu-31 row.

- **convergence D25, a split lock fails the check (Mark, 2026-12-08):**
  Turnstone's lock at `91b2df63` held wgpu-graft's `grafting` at `0937f16c`
  and `grafting-servo`, which depends on it, at `9863cace`. Cargo built from
  it; cargo-deny panicked ("unable to locate" a feature), which failed the
  hook without naming the cause, and `house resolved record` had carried the
  lock to other checkouts in that commit's note. Whether cargo-deny panics on
  every such lock was not measured when the question was put. "Fail, skip
  cargo-deny (Recommended)": when the lock beside a
  manifest holds one git source at two revisions, `house convergence` prints
  one line per source (the revisions and the packages at each), fails, and
  runs no cargo-deny for that workspace. A `branch` and a `rev` of one
  repository are two sources to cargo and are not compared. Against printing
  the line as a note and running cargo-deny as before, and against also
  refusing to record such a lock in `house resolved record`. Measured
  afterwards on a local two-crate repository locked at two commits:
  cargo-deny alone printed "bans ok", so the panic is not universal and
  this check fails locks cargo-deny lets through, as the option said; and
  `cargo tree` labelled both packages with one revision while the lock
  named two, so what cargo reports building is not what the lock records.

  Links: refines convergence D1 · summary A lock holding one git source at two revisions fails house convergence with one line, in place of cargo-deny's panic.

- **convergence D26, house lists every worktree and removes only old finished
  ones (Mark, 2026-12-23):** that day `Code/worktrees` held about 110 folders.
  Of the 21 git worktrees without a commit for over a day, 13 held commits
  that were not on main and 8 had uncommitted files. A lane made a minute ago
  is clean and holds nothing beyond main, so D9's rule alone cannot tell it
  from a finished one. "List all, prune finished": `house` shows every folder
  with its state and age, and `--prune` removes only clean, merged worktrees
  untouched for 3 days. Against the list alone, and against no command.

  Links: refines convergence D9 · plans convergence P5 · summary house lists worktrees with their state and age, and --prune removes only clean, merged ones untouched for 3 days.

## Findings (2026-11-30)

**What the gate carries today.** 29 `deny.toml` files in 17 repositories, all
`multiple-versions = "deny"`, hold 940 skip rows over 206 crates (780 over 205
in the 17 root files). Their reasons say a holder is at its latest release 556
times, that a newer release drops the duplicate 180 times, and that the holder
is family 62 times. Since 2026-11-12, 160 of 1824 family commits touched a
`deny.toml`. Seven files carry a rule other than duplicates (Dramatis, Genet,
Graphshell's `host`, Mere, Murm, Retinue, Turnstone); the other 22 exist for
duplicates alone.

**The hooks differ in scope.** Five repositories run `house hooks --bans`
(every shipped workspace, every feature: Eidetic, Knot, Murm, Retinue,
Turnstone). Eleven run `--deny` (the root, default features). Netrender runs
no bans pass, and five carry an older hand-written hook file. Genet's commit
`df4676d20c9` records a `spin` pair that appears only under `--all-features`,
which its hook does not run.

**What cargo-deny can do**, on a throwaway workspace holding two `hashbrown`,
three `getrandom`, and `cfg-if` 1.0.5 from both a path and the registry; a
control with `multiple-versions = "deny"` and nothing else failed on all four
duplicated names:

- `multiple-versions = "allow"` with `deny = [{ crate = "hashbrown",
  deny-multiple-versions = true }]` fails on `hashbrown` alone.
- One version from two sources counts as a duplicate ("found 2 duplicate
  entries for crate 'cfg-if'"), for any crate named; it cannot tell a family
  crate from a third-party one.
- A `skip` row lets a named crate through.
- Under `allow`, a skip that matches nothing still fails with `-D
  unmatched-skip`.
- `-A duplicate` on the command line turns a configured `deny` off.
- A `deny` row takes an exact crate name. Turnstone's graph holds 232 family
  packages and 88 names matching the set's patterns, so generated rows would
  number about 320 there and change with every new family crate (D1).

**Set crates skipped today** (they come to Mark when the check lands,
one-version D13): `accesskit` 0.24.1 in Turnstone (servo), `uuid` 0.8.2 in
Genet and Turnstone (`ipc-channel`), `redb` 2.6.4 in Murm (misfin), and
Turnstone's `taffy` 0.11.0-experimental-cache-fix.3.

**Two-source cases seen:** Turnstone's skip for `regress` 0.11.1 "from
crates.io and merely-made/genet"; Cleromancy's published `turquet` 0.1.0
beside its in-repo 0.17.0, marked deliberate. Local locks of 2026-11-16 also
show `light-file-dialog` 3.21.3 from crates.io and from Graphshell's git in
Cleromancy and Knot; those locks may be stale and P1's first run settles it.

**What house already has:** `patches/graph.rs` resolves a workspace with
`cargo metadata --all-features` from the manifest's directory and reads
package names and sources; `hooks.rs` renders one bans pass per `--bans DIR`;
`cycles/discover.rs` names a checkout's family by its `merely-made` origin.
`house` depends on `regex`, `serde`, `serde_json`, `toml` and `sha2`, and has
no HTTP client.

**The fleet**, probed over SSH from the laptop: T-PC (Linux, 18 repositories,
`house` installed), S-PC (Linux, 7, none), Q-PC (Intel macOS, 28 entries
under `~/Code/repos`, none), the M4 iMac (31, none), Y-PC (Linux, no
repositories, none); R-PC is down (Mark), and X-PC answered neither by name
nor at its recorded address. Hooks call `house` from the
PATH, so a machine without it runs none of them, and a machine with an old
one enforces an old list (D2, D5).

**cargo metadata lists optional dependencies that are off** (found building
P0). Turnstone's `bevy_reflect` 0.19.1 has an edge to `wgpu-types` 29.0.4 in
`resolve.nodes` although its `wgpu-types` feature is not among the node's
enabled features; cargo-deny prunes such edges and reports no duplicate. A
check over raw metadata would have failed Turnstone on a crate it does not
build. `house convergence` therefore walks from the workspace members and
follows an optional dependency only when an enabled feature of its holder
names it (`dep:x`, or `x/feature` without `?`), and leaves out crates reached
only through dev-dependencies, which is cargo-deny's default.

## Target shape

Working names; both are plain and can change before P0 lands.

- **`convergence.toml`** (in `crates/house/src`, compiled in): the set as
  name patterns by group (wgpu and naga, p2panda, the ox* crates, taffy and
  stylo, redb and turso, winit, accesskit, raw-window-handle, uuid), the
  family rule's source prefixes, and the grants (D5): repository, crate and
  version, Mark's words and the date, and what removes it. Family crates need
  no pattern: D3 finds them by source.
- **`house convergence [--manifest PATH]...`** (the hook's check): resolves
  each workspace, then fails, naming the crate, its versions, its sources and
  the packages that hold each, when a set crate has two versions or a family
  crate has two sources. A watch-list duplicate is not printed.
- **`house duplicates [--manifest PATH]... `** (the sweep's writer): writes
  `duplicates.toml` beside each workspace's `deny.toml` or manifest, one
  entry per duplicated crate outside the set, with its holders and each
  holder's class (family, a newer release drops it, at its latest release, a
  newer release still needs it), and prints the first two classes as the work
  queue. No hook checks this file.
- **`house hooks`**: `--bans DIR` renders the `house convergence` pass in
  place of the cargo-deny duplicate pass, and every repository names its root
  and each nested workspace that ships (D6). The cargo-deny pass remains for a
  workspace whose `deny.toml` has other rules, without `-D unmatched-skip`.

## Phases

**P0. The list and the check.** `convergence.toml`, its reader, and `house
convergence` over `cargo metadata` output.
Done when: tests over recorded metadata show a second version of a set crate
fails; a second source of a family crate at one version fails; a third-party
set crate from two sources at one version passes; a duplicate outside the set
passes; a grant lets its crate through in the repository it names and no
other, and a grant matching nothing fails there; and the time of one run on
Turnstone's root is recorded beside the cargo-deny pass it replaces.

**P1. The hook.** `house hooks` renders the new pass; Eidetic adopts it
first, in its four workspaces.
Done when: `house hooks --check` passes in Eidetic; in a scratch workspace a
planted second `wgpu` and a planted second source of a family crate each
stop a real commit, and a planted second `hashbrown` does not; Eidetic's four
`deny.toml` files are gone or carry no duplicate rows.

**P2. The watch list.** `house duplicates`, including how it learns a
holder's newer releases (open question below).
Done when: run on Eidetic, Mere and Turnstone from fresh resolves, every
crate skipped in their `deny.toml` today is in the generated file or is no
longer duplicated, and each generated class agrees with the hand-written
reason on a sample of twenty rows, the disagreements listed.

**P3. Adoption** is the one-version plan's P4, repository by repository: the
hook file from the new `house` naming every shipped workspace (D6),
`duplicates.toml` written, duplicate skip rows and their header text removed,
and the set crates skipped today, with whatever the wider scope surfaces,
brought to Mark as grants or removals.

**P4. The weekly session** (one-version D15; D7, D8): a scheduled task on the
laptop. It fetches, runs `house duplicates` in each clean checkout at
`origin/main`, commits and pushes the file where it changed, then over SSH
installs or updates `house` on each reachable device and fast-forwards its
clean checkouts.
Done when: one scheduled run has pushed its commits, every device that
answered reports the same `house` version as the laptop, and the report names
each repository skipped as dirty and each device that did not answer.

**P5. The worktree list** (D26). `house worktrees [--prune]`, a working name,
prints every folder under `Code/worktrees` with its repository, branch, commits
beyond main, uncommitted files and age. The age is that of its newest change,
edits included, because a lane can run for days before its first commit. A
folder that belongs to no checkout is listed and never removed.
Done when: tests show that `--prune` removes a clean, merged worktree untouched
for 3 days, and keeps one with uncommitted files, one with commits beyond main,
one edited yesterday, a locked one, and every one of a repository whose main
could not be fetched; a run on the laptop lists each folder; and P4's session
removes worktrees through this command only.

## Open questions

- Y-PC now has `gcc` installed (confirmed 2026-12-02), so all six active machines build `house` natively; `prek` 0.5.12 is on all six and `prek install` ran in every clone with a hook file. Fleet `house` updates are tracked in [2026-12-02_house_fleet_and_resolved_plan.md](../../archive_docs/2026-12-08/2026-12-02_house_fleet_and_resolved_plan.md).


## What could invalidate this plan

- `cargo metadata --all-features` on the largest graph (Turnstone, 2162
  packages) costing much more in the hook than the cargo-deny pass it
  replaces. P0 measures it.
- A set pattern matching a crate that is duplicated for a reason nobody can
  remove (a `wgpu-*` or `ox*` helper held by a third party at its latest
  release). Each such case is a grant for Mark, and many of them would mean
  the pattern is too wide.
- The family rule firing on a deliberate oracle arrangement more often than
  the two cases known (`regress`, `turquet`).
- Grants arriving often. Each is an Eidetic commit and a `house` install on
  every machine before the repository's hook passes (D5); if that becomes a
  weekly event the grants' home goes back to Mark.
- `cargo install --git` of `house` failing on a device that cannot reach the
  Eidetic repository with its own credentials. P4's first run finds out.

## Progress

- 2026-11-30, P0: `crates/house/src/convergence.toml`, `convergence.rs` and
  its tests; `patches/graph.rs` gives both commands one `cargo metadata`
  call. The crate's 70 unit tests and 9 integration tests pass and clippy is
  quiet. Fourteen of them are the check's: each line of P0's done-condition,
  the optional-dependency and dev-only pruning, and the list's patterns
  (`oxc_ast`, `oxipng` and `uuid-simd` stay outside the set).
- Real runs with the built binary. A scratch workspace with `cfg-if` 1.0.5
  from a path and from crates.io, two `hashbrown` and three `getrandom`:
  fails on `cfg-if` alone (family, two sources); with a second `uuid`
  planted, fails on both; with the path copy removed, exits 0 while the
  `hashbrown` and `getrandom` duplicates remain. Eidetic's four workspaces
  pass, in 4.1 s warm (8 min 55 s on the first run, which resolved and
  fetched from nothing).
- Turnstone's root, 2163 packages: 32.7 s, beside 23.3 s for the cargo-deny
  pass it replaces (one run each, warm). It fails on six crates, all of them
  skip rows today: `accesskit` 0.24.1, `taffy`
  0.11.0-experimental-cache-fix.3 and `uuid` 0.8.2 (the three known), and
  `servo-media-player`, `servo-media-streams` and `servo-media-traits` 0.2.0
  from Genet's git beside 0.8.0 from crates.io, which are family by D3. All
  six come to Mark at Turnstone's adoption (P3).
- Agreement with cargo-deny on Turnstone: every one of the 144 crate names
  its `deny.toml` skips is one `house convergence --all` lists as duplicated.
  `house` lists 13 more that cargo-deny does not count (`allocator-api2`,
  `dirs`, `fastbloom`, `intrusive-collections`, `linux-raw-sys`, `nb`,
  `owo-colors`, `rand_pcg`, `rustix`, `strum`, `strum_macros`,
  `unicode-width`, `untrusted`); none is in the set, so the hook's result is
  the same, and the cause is not traced. P2 settles it before the watch list
  is written from this graph. `--all` was added for this comparison and is
  P2's starting point.
- 2026-11-30, P1: `house hooks --bans DIR` renders a `house convergence`
  pass (id `convergence`, `convergence-<dir>`), and `house convergence` runs
  cargo-deny's other bans with `-A duplicate` where the workspace keeps a
  `deny.toml`, so a stale skip row there only warns. Real commits through
  prek in a scratch repository with the built binary on the PATH: two
  `hashbrown` committed; a planted second `wgpu-types` and a planted path copy
  of `cfg-if` beside crates.io were each stopped by the `convergence` hook
  with the crate named; a `deny.toml` banning `hashbrown` 0.14.5 stopped one
  through the other-bans run, and a `deny.toml` with duplicates denied and a
  stale skip row passed. Eidetic adopted it: its hook file is regenerated
  with the same options (`house hooks --check` passes), its four `deny.toml`
  files, which held duplicate rules alone, are gone, and its four workspaces
  pass.
- 2026-11-30, the 13 extra duplicates traced: they were not duplicates.
  `cargo metadata` unifies features across targets and dev-dependencies, so
  it enabled optional dependencies no build links (`turso_core` under
  `cubecl-environment`'s `persistence`, `untrusted` 0.7 under `aws-lc-rs`);
  `cargo tree -e normal,build --target all` reports none of them. The
  feature-pruning walk over metadata (above) was the wrong instrument, and
  `house convergence` now reads `cargo tree --prefix depth --format {p}`
  instead. On Turnstone it lists 145 duplicated crates against cargo-deny's
  144: all 144 agree, and the one more is `nb` 0.1.3 beside 1.1.0 (0.1.3
  depends on 1.1.0 and re-exports it), under `embedded-hal` 0.2.7, outside
  the set and not traced further. The six findings are unchanged; the tree
  takes 7.8 s on Turnstone where metadata took about 30 s. The hook control
  above (planted `wgpu-types`, planted path `cfg-if`, two `hashbrown`) ran
  on the metadata version; rerun on the tree version, the two planted
  faults were stopped again and a commit with two `hashbrown` passed.
- 2026-11-30, P2: `house duplicates` (`src/duplicates.rs` and its tests,
  `semver` added to `house`), reading holders' releases through `curl`
  (D10). Run from fresh resolves on Eidetic, and on detached scratch
  worktrees of Mere (`9b6e1679d`) and Turnstone (`5b7f32c6`) main: 9.5 s for
  Mere, 61 s for Turnstone (139 crates). Every crate the three `deny.toml`
  files skip is in the generated file, is one of Turnstone's six convergence
  findings, or is no longer duplicated (Mere's `foldhash` 0.1.5 and
  `hashbrown` 0.14.5, stale rows its root-only hook never reached).
- Classes against the hand-written reasons, every holder a reason tags
  (more than the twenty asked): Eidetic 5 agree and 1 differs, Turnstone
  112 agree and 17 differ. Checked by hand against the index, the
  differences are stale reasons: `wasmtime` is now 51.0.0, its newest
  release, where the row says 45.0.3 and "still needs it"; `jsonschema`
  0.63.2 has been released and still requires `getrandom` ^0.3.4 (on wasm32)
  where the row says "latest". The rest are of those two kinds, plus
  `bindgen` (now itself an older copy, so `goes with it`) and
  `firewheel-macros` from the `mark-ik/firewheel` fork, which a reason calls
  family and D3 does not.
- Two refinements came out of the runs. A holder that is itself an older
  copy is `goes with it`, not `drops it` (`hax-lib` 0.3.7 under
  `core-models`). A git holder outside the family is classed from crates.io
  when the crate is released there (the `icu4x` crates under `icu_capi`),
  and is `git` only when it is not. Eidetic now carries its four
  `duplicates.toml` files (11 duplicated crates at the root, none in the
  three tool workspaces).
- 2026-11-30, P3: adopted in all 25 repositories, every hook green on its
  own commit: Armillary, Cleromancy, Distillery, Dramatis, Eidetic, Emblem,
  Errand, Gemot, Genet, Graphshell, Inker, Isocosm, Knot, Mere,
  merelyllc.com, Murm, Netrender, Retinue, Rtc, Turnstone, wgpu-cue,
  wgpu-graft, wgpu-scry, wgpu-weld, Woodshed. Hook files from `house hooks`
  name every D17 workspace; hand-written hook files (Emblem, Genet, the wgpu
  repositories) gained a convergence entry; Rtc and wgpu-cue, which had
  none, got a file with that entry alone. deny.toml files that held only
  duplicate rules are gone; the seven with other rules keep them, with
  duplicates allowed.
- Fixes the adoption needed, each in its own repository: incipit to taffy
  0.15 (Graphshell `c7b19d2c`); misfin to redb 4 (Errand `237685cf`);
  `genet-media-controller` split out of Genet's media fork (`45ba6ef587e`)
  and Redshank onto it (Woodshed `f508d4aa`); Cleromancy's charts onto
  turquet 0.17 (`8ce98d5`); athanor's Oxigraph fork rows (Distillery
  `c8a459b`); Hocket's eidetic and hodograph patch rows (Woodshed
  `fe2dda3a`); welding's cef-runtime implying wgpu-30 (wgpu-weld
  `84864e6`). Dramatis and Isocosm were adopted in worktrees off
  `origin/main` because their laptop mains hold unpushed commits (two from
  2026-11-17, four from 2026-11-29), left as they are.
- Seen on the way: Genet's main already failed its old cargo-deny hook
  (bitflags, read-fonts, skrifa); Distillery's local lock was stale enough
  to fail clippy until refreshed; wgpu-graft tracks two locks, against
  engine-split D139, and the hook's resolve rewrote one until its stale
  line was committed (`9863cac`).
- 2026-12-05, D12's first grant retired: `ipc-channel` 0.23.2 takes `uuid` 1,
  so a fresh Genet resolve holds `uuid` 1.29.3 alone and the hook called the
  Genet grant stale. That grant is removed (Mark: "make the fix yourself").
  Turnstone's grant followed the same day (Mark: "yes, drop turnstone's
  grant"): servo 0.8.0's crates ask for `ipc-channel` "0.23", so a fresh
  Turnstone resolve takes 0.23.2. A checkout whose lock still holds 0.23.1
  now fails on two `uuid` versions until `cargo update -p ipc-channel` runs
  there. wgpu-graft `demo-servo-iced`'s grant stays, since that repository
  tracks its lock; its `until` line still calls 0.23.1 the latest.
- 2026-12-07, the last `ipc-channel` grant retired: wgpu-graft no longer
  tracks working locks, `demo-servo-iced` resolved `ipc-channel` 0.23.2,
  and the hook reported its `uuid` 0.8.2 grant as letting nothing through.
  The grant is removed (Mark, on the trailer and the blocked items:
  "proceed"). No `uuid` grant remains.
- 2026-12-07, Isocosm's `winit` grant (D18) was retired in `cebd868` and
  restored the same day. The hook had reported it as letting nothing through,
  but only because eponym's and mesocosm's ignored locks were stale (eponym's
  could not re-resolve). Fresh, both resolve `winit` 0.30.13 beside
  Cambium's 0.31.0-beta.4, so the grant holds until the fold, as ruled.
- P4, recorded 2026-12-08 from the pushed commits: the inaugural run pushed
  "duplicates: the weekly watch list" on 2026-11-30 (Eidetic `3258726`),
  and the first Sunday run pushed it on 2026-12-06 at 06:08 and 06:10
  Eastern (Eidetic `b3476fc`, Genet `244a7bc27f7`). The run reports and
  each device's `house` version were not read for this entry, so the rest
  of P4's done-condition is unconfirmed.
- 2026-12-08, D25: `house convergence` reads the lock beside each manifest
  and fails on one git source at two revisions, in place of cargo-deny
  (`crates/house/src/convergence/split.rs`). Run against Turnstone's lock
  recorded at `91b2df63`, it names wgpu-graft, both revisions and their
  packages.
- 2026-12-23, D26 and P5 recorded. Nothing is built.
