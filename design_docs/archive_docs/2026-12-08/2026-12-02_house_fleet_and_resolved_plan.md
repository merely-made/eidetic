# House fleet and resolved plan: fleet installs, safe note merges, and fast doc commits

**Archived 2026-12-08:** landed or overtaken with no open items; kept as history (Mark, D2 audit rulings of 2026-12-08).

**Status (2026-12-02):** landed (`76194c5`). Four decisions answered (`house-fleet-and-resolved D1` to `D4`).

Follows [2026-11-30_convergence_plan.md](../../eidetic_docs/implementation_strategy/2026-11-30_convergence_plan.md) (`convergence D2`, `D5`, `D7`), which compiled `convergence.toml` into `house` and adopted `house` hooks across all 25 family repositories. That design surfaced three operational sharp edges:

1. Updating `house` across the SSH fleet after a policy or tool change required manual host-by-host work, and `house` carried neither `--version` nor a fleet updater.
2. `house resolved` merged remote notes with `git notes merge -s cat_sort_uniq` (corrupting multi-file TOML lock notes on conflict), passively read whatever `Cargo.lock` files sat on disk, and failed `house resolved show` on clones that had not fetched `refs/notes/resolved`.
3. `template.yaml` set `always_run: true` on `convergence` and `house patches` at `pre-commit`, turning pure Markdown commits in multi-workspace repos (`isocosm`, `woodshed`) into 220-second `cargo metadata` runs.

## Decisions

- **house-fleet-and-resolved D1, `house fleet` builds from a bundle across SSH hosts (Mark, 2026-12-02):** "1, but y-pc has gcc now", choosing "(Recommended) Add house fleet in crates/house: install locally (handling Windows .exe rename), probe SSH hosts with a short BatchMode timeout, ship an eidetic git bundle to build on toolchain hosts, copy a matching Linux binary to toolchain-less hosts (T-PC -> Y-PC), and print a host/version table." `Y-PC` now carries `gcc`, so every active Linux and macOS host builds from the shipped `eidetic` bundle; stanzas in `~/.ssh/config` sharing a `HostKeyAlias` act as primary and fallback routes to one machine, and a Linux `x86_64` binary donor path remains available only if a reachable Linux `x86_64` peer lacks a C compiler.

  Links: draws on convergence D2, convergence D5, convergence D7 · plans house-fleet-and-resolved P2 · summary house fleet installs locally and updates reachable SSH hosts from an eidetic git bundle with HostKeyAlias fallback routing and version reporting.

- **house-fleet-and-resolved D2, `house resolved` merges with `ours`, fetches on miss, and reuses parent notes on doc commits (Mark, 2026-12-02):** "(Recommended) Switch notes merge to -s ours, make house resolved show fetch refs/notes/resolved on local miss, and make house resolved record reuse HEAD~1's note on non-Cargo commits while running cargo generate-lockfile for workspaces missing Cargo.lock when Cargo/Rust inputs changed."

  Links: plans house-fleet-and-resolved P0 · summary house resolved merges notes with -s ours, fetches refs/notes/resolved on show misses, reuses HEAD~1 notes on non-Cargo commits, and generates missing workspace locks when Cargo inputs changed.

- **house-fleet-and-resolved D3, file-filtered pre-commit hooks and `house hooks --sync` (Mark, 2026-12-02):** "(Recommended) File-filter convergence and house patches at pre-commit on Cargo/Rust/hook inputs, add house hooks --sync to regenerate .pre-commit-config.yaml from line 1 across local repos, and keep unconditional sweeps in house duplicates / weekly runs."

  Links: refines convergence D1, convergence D6 · plans house-fleet-and-resolved P1 · summary Pre-commit convergence and patch hooks run only when Cargo, Rust, or hook files change, and house hooks --sync re-renders .pre-commit-config.yaml from its header line.

- **house-fleet-and-resolved D4, dedicated plan document (Mark, 2026-12-02):** "(Recommended) Create 2026-12-02_house_fleet_and_resolved_plan.md in design_docs/eidetic_docs/implementation_strategy/ (indexed in DOC_README.md) with mechanical decision keys citing convergence D2, D5, and D7."

  Links: draws on convergence D2, convergence D5, convergence D7 · summary This work is tracked in 2026-12-02_house_fleet_and_resolved_plan.md.

## Findings (2026-12-02)

- **Live commit timing before P1:** two Markdown-only commits (`isocosm` `1a0ee2af` with 4 workspaces, `woodshed` `734ff8bb` with 4 workspaces) took 220 s wall time running `house convergence` and `house patches` under `always_run: true`.
- **Live fleet SSH probe (`O-PC`, 2026-12-02):** `T-PC` (`Linux x86_64`), `S-PC` (`Linux x86_64`), `Y-PC` (`Linux x86_64`, `/usr/bin/gcc` and `/home/markik/.cargo/bin/cargo` confirmed present), and `Q-PC` (`Darwin x86_64`) answered on their primary SSH stanzas. `iMac-M4` (`Darwin arm64`) timed out on its work-line address (`192.168.1.224`) and answered on `iMac-M4-mesh`, which shares `HostKeyAlias mayolas-imac.local` in `~/.ssh/config`. `R-PC` and `X-PC` timed out cleanly in 4 s under `BatchMode=yes`.
- **Windows self-replacement:** invoking `house fleet` executes `~/.cargo/bin/house.exe`, which Windows refuses to overwrite directly while mapped (`os error 5`), whereas renaming `house.exe` to `house.old.exe` in place succeeds while running and lets `cargo install --path crates/house --force` write the new binary cleanly.
- **Note merge hazard (`crates/house/src/resolved.rs:153`):** `git notes merge -s cat_sort_uniq` sorts and deduplicates lines alphabetically across both notes when two sides annotate the same commit SHA, scrambling multi-file TOML `Cargo.lock` payloads. `-s ours` keeps the local whole note intact while importing notes on commits only the remote annotated.

## Target shape

- **`house --version` (`-V`, `version`):** prints `house <CARGO_PKG_VERSION> (<7-char git sha>)`, embedded at build time by `crates/house/build.rs`.
- **`house resolved` (`crates/house/src/resolved.rs`):**
  - `push` and note fetches merge `refs/notes/resolved-remote` with `-s ours`.
  - `show <commit>` fetches `+refs/notes/resolved:refs/notes/resolved-remote` from `origin` (merging with `-s ours`) when `<commit>` has no local note yet, then retries lookup.
  - `record` compares `HEAD~1..HEAD` when `HEAD~1` exists: if zero Cargo or Rust inputs (`Cargo.toml`, `Cargo.lock`, `rust-toolchain*`, `.cargo/**`, `*.rs`) changed and `HEAD~1` already carries a resolved note, `HEAD` reuses `HEAD~1`'s note directly; when Cargo or Rust inputs changed (or `HEAD~1` has no note), any tracked workspace root missing its `Cargo.lock` runs `cargo generate-lockfile --manifest-path <ws>/Cargo.toml --quiet` before `collect()` assembles the note.
- **`house hooks --sync [--family-dir DIR]` (`crates/house/src/hooks.rs`, `template.yaml`):**
  - `template.yaml` scopes `dependency-bans`, `convergence*`, and `house-patches` to `files: '(^|/)(Cargo\.toml|rust-toolchain(\.toml)?|deny\.toml|duplicates\.toml|\.pre-commit-config\.yaml|\.cargo/.*|[^/]+\.rs)$'`.
  - `house hooks --sync` re-parses line 1 (`# house hooks ...`) of `.pre-commit-config.yaml` in the current repo (or every repo with a `# house hooks` header under `--family-dir DIR`) and rewrites the rendered file when it differs.
- **`house fleet [--ssh-config PATH] [--host HOST]... [--local-only] [--force] [--dry-run] [--timeout SECS]` (`crates/house/src/fleet.rs`):**
  - Installs `crates/house` locally first (renaming running `house.exe` aside on Windows).
  - Parses `~/.ssh/config` `Host` stanzas (ignoring wildcard patterns), grouping stanzas that share a `HostKeyAlias` as ordered fallback routes to one physical host.
  - Probes hosts in parallel (`BatchMode=yes`, `ConnectTimeout`), skips hosts already reporting the target `house --version` (unless `--force`), ships an `eidetic` git bundle to `~/.cache/house-fleet/eidetic` to run `cargo install --path crates/house --force` (with a Linux `x86_64` binary copy fallback if a peer ever lacks `cc`), and prints an aligned `host | status | version` table.

## Phases

**P0. `house resolved` hardening.**
Done when: integration tests in `crates/house/tests/resolved.rs` verify (1) conflicting resolved notes on the same commit merge via `-s ours` without corrupting TOML while preserving remote-only commit notes, (2) a fresh `git clone` with no notes runs `house resolved show HEAD` and transparently fetches the note from `origin`, (3) a Markdown-only second commit reuses `HEAD~1`'s resolved note even after on-disk `Cargo.lock` removal, and (4) a Cargo-changing commit with a missing workspace `Cargo.lock` generates and records the lock.

**P1. File-filtered pre-commit hooks and `house hooks --sync`.**
Done when: `template.yaml` scopes `convergence`, `dependency-bans`, and `house-patches` to Cargo/Rust/hook inputs; unit tests in `crates/house/src/hooks/tests.rs` verify rendering, `check_text`, single-repo `--sync`, and `--sync --family-dir`; and `house hooks --sync` updates `eidetic/.pre-commit-config.yaml` with `house hooks --check` passing.

**P2. `house --version` and `house fleet`.**
Done when: `house --version` prints `house 0.0.13 (<sha>)`; unit tests verify `~/.ssh/config` parsing (`HostKeyAlias` fallback grouping and wildcard filtering) and Windows self-rename helpers; `cargo test` and `cargo clippy --all-targets` pass in `crates/house` with every file under the 600-line ceiling; and a live `house fleet` run updates `O-PC` and every reachable fleet host (`T-PC`, `Y-PC`, `S-PC`, `Q-PC`, `iMac-M4`) to the same version/commit while reporting offline hosts cleanly.

## Progress

- 2026-12-02: Plan created (`house-fleet-and-resolved D1` to `D4`).
- 2026-12-02: P0, P1, and P2 implemented in `crates/house` (`0.0.13`); 107 unit tests, 25 integration tests, and `cargo clippy --all-targets -- -D warnings` passed.
- 2026-12-02: Landed at `76194c5`; `house fleet` updated `O-PC` (`local`), `T-PC`, `Y-PC`, `S-PC`, `Q-PC`, and `iMac-M4` (via `iMac-M4-mesh`) to `house 0.0.13 (76194c5)`, with `R-PC` and `X-PC` reported unreachable.
