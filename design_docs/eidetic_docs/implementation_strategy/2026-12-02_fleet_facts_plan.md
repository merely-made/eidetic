# Fleet facts plan: host records, signed fact reports, a cohort file and projections for outside tools

**Status (2026-12-08):** a draft, nothing built, and cut back by `fleet-facts D7`: Luggage is deleted, P5 is withdrawn, and no account is made for reports or updates. `fleet-facts D8` (2026-12-08) makes the carriage an SSH pull over the owner's login plus a Murm holder on T-PC. Whether the rest is built is Mark's to say; it is not scheduled. Eight decisions (`fleet-facts D1` to `D8`).

Follows [2026-12-02_house_fleet_and_resolved_plan.md](../../archive_docs/2026-12-08/2026-12-02_house_fleet_and_resolved_plan.md), which gave `house` a fleet updater for itself. This plan covers what that updater leaves out: what each machine is running, whether its OS is patched, what the fleet is supposed to be running, and how existing tools (Ansible, Prometheus, OpenSSH, osquery) read that without the mesh becoming a configuration manager.

Code samples here are illustrative, not compile-ready.

## Decisions

- **fleet-facts D1, plan document in Eidetic (Mark, 2026-12-02):** "write this up as a plan doc in eidetic". The plan lives here beside the `house fleet` plan. Where the code lives is D3.

  Links: draws on house-fleet-and-resolved D1, house-fleet-and-resolved D4 · summary The fleet facts plan is tracked in 2026-12-02_fleet_facts_plan.md in Eidetic.

- **fleet-facts D2, OS updates are observed, never run (Mark, 2026-12-03):** "Observe only (Recommended)", whose text was: "Reports carry manager, pending count, security count, reboot-needed and whether the OS's own auto-updater is on. Patching stays with unattended-upgrades, dnf-automatic, softwareupdate and Windows Update. A host with auto-updates off shows as drift and is fixed by hand. P7 is dropped; no new root rule on any host." The cohort's `[os]` table is an expectation checked against reports and commands nothing.

  Links: plans fleet-facts P1, fleet-facts P3 · summary Fleet tooling reports each host's OS patch state and auto-updater setting and never runs an OS updater or a reboot.

- **fleet-facts D3, a new crate in Eidetic's main workspace (Mark, 2026-12-03):** "New crate in eidetic (Recommended)", whose text was: "A library plus binary in eidetic's main workspace beside luggage, under a plain working name (fleet-facts) until a naming round. house stays repository checks plus installs, keeps its 8 dependencies, and may shell out to the new binary."

  Links: draws on line-ceiling D7 · plans fleet-facts P0 · summary Host records, fact reports, the cohort file and projections live in a fleet-facts crate in Eidetic's main workspace, and house takes no new dependency.

- **fleet-facts D4, two carriages behind one seam (Mark, 2026-12-03):** "Both, behind one seam (Recommended)", whose text was: "A carriage trait with two adapters. SSH: the host pushes to a forced-command report account on a host that is reachable from both networks, the reverse of Luggage's publish. Murm: each device's reports are a log the controller holds, pulled over any carrier with custody acks. P6 is done when both deliver the same accepted report."

  Links: plans fleet-facts P6 · summary Fact reports travel over an SSH push adapter and a Murm holder adapter behind one carriage trait, and a report verifies the same over either.

  The option's "a host that is reachable from both networks" was a wrong premise of the question, corrected in Findings (2026-12-03) and by D5.

- **fleet-facts D5, a receivers list with T-PC first (Mark, 2026-12-03):** "sure 1, but t-pc (q-pc will be busy for probably a month and r-pc needs a new ssd)", where option 1 read: "The cohort file gets a [report] receivers list; a sender tries them in order and the controller reads from all. [...] Other hosts are added by editing the list. Each receiver gets one report account with a forced command." The list starts as T-PC alone. A receiver holds reports for a controller that is off or away; it bridges no network.

  Links: refines fleet-facts D4 · plans fleet-facts P6 · summary SSH report pushes go to the hosts named in the cohort file's receivers list, which starts with T-PC.

- **fleet-facts D6, the loaned M4 is pulled, never pushes (Mark, 2026-12-03):** "Controller pull only (Recommended)", whose text was: "The M4 gets the collector binary and nothing else: no timer, no new account, no service. It reports when a fleet run reaches it over the mesh; otherwise it shows its last report with its age. P6's Murm proof is shown between mesh hosts with the controller offline at report time, and the 'second network' wording leaves the done-condition."

  Links: applies dramatis:fleet_custody_rollout D9 · refines fleet-facts D4 · plans fleet-facts P6 · summary The loaned M4 carries only the fact collector binary and reports when the controller pulls it over the mesh.

- **fleet-facts D7, no update system and no accounts of our own (Mark, 2026-12-04):** "we are not doing this weird bespoke approach. We are going to rely upon established standards as intended for these simple tasks, not overengineer replacement implementations." The same day: "I don't think anybody should be making hidden accounts" and "I am one guy. I don't need to make a fucking fleet enterprise management layer". `crates/luggage` is deleted from this workspace (about 3,700 lines: the cargo-packager-updater fork, the SSH publish and receive binaries and the product dispatcher); the tag `save-2026-12-04` holds it. P5 is withdrawn: it has no actuator, and none of ours replaces it. The restricted report account and its forced command in D4's SSH carriage, and the invariant that actuation goes through fixed-verb restricted accounts, are withdrawn with it. A report a controller reads over the owner's ordinary SSH login needs no account and is untouched. The Findings that describe Luggage are history. Not ruled: whether the rest of this plan (host records, signed reports, the cohort file, the projections for Ansible, Prometheus and OpenSSH) is built at all; nothing is built until Mark says. Outcome: contradicts D4 in part.

  Links: contradicts fleet-facts D4 · plans fleet-facts P5 · summary Luggage is deleted and P5 withdrawn; no account is made for reports or updates; established tools used as intended.

- **fleet-facts D8, SSH pull plus a Murm holder; no SSH push (Mark, 2026-12-08):** "SSH pull + Murm holder (Recommended)", after a review of Murm-only delivery. D7 withdrew the report account that D4's SSH push needed. Now the controller pulls over the owner's ordinary SSH login whenever it can dial a host. When it cannot, the host's report waits in its own Murm log, and T-PC, which is always on, runs a holder that has agreed to that device's key (`HolderNode::agree`). The controller later pulls the held editions from T-PC and signs a custody ack. No account is made anywhere. The device key that signs the report is the only identity. Costs accepted: every reporting host runs a Murm publisher (a listening service; the loaned M4 stays exempt under D6), and this is murm-holder's first consumer. D5's receivers list becomes the list of holders.

  Links: amends fleet-facts D4 · amends fleet-facts D5 · plans fleet-facts P6 · summary The controller pulls reports over the owner's SSH login, and a Murm holder on T-PC keeps reports from hosts it cannot reach; no SSH push and no report account.

## Open items

Whether the plan's remaining phases are built at all (D7). Otherwise: the three forks this plan opened with are answered (D2 to D4), and the two choices D4 left under P6 are answered (D5, D6).

One constraint is not a choice: Murm takes three crates from `eidetic.git` (`muniment`, `stickleback`, `mere-proofs`; `luggage` left with D7) and Eidetic takes nothing from Murm, so an Eidetic crate depending on `murm-holder` closes a repository cycle that `house cycles` refuses. The carriage trait lives in the new crate and the Murm adapter lives in Murm.

## Findings (2026-12-02)

What exists, read at `be8b350`:

- **Host list.** `Target { name, routes, key_alias }` (`crates/house/src/fleet/ssh.rs:12`), parsed from `~/.ssh/config`. Stanzas sharing a `HostKeyAlias` are ordered fallback routes to one machine.
- **Live probe.** `HostProbe { route, platform, has_cargo, has_cc, installed_version, cached_head }` (`crates/house/src/fleet/ssh.rs:23`), filled from a POSIX script printing `KEY=value` lines (`probe_target`, same file). `house fleet` prints it as a table and keeps nothing.
- **Job records.** `Record` (`crates/house/src/remote/record.rs:179`) carries `host`, `free_before`, `free_after` and `build_dir_bytes` per `house remote` run, as JSON under `~/lanes/records/`.
- **Signed update actuator.** Luggage's `publish-v1` frame of manifest, signature and artifact (`crates/luggage/src/ssh.rs`), verified against `Policy { feed, publisher_key, target, installer }` through a forced-command account. Limits: manifest 256 KiB, signature 16 KiB, artifact 128 MiB. The release must be `UpdateFormat::External` with an artifact BLAKE3.
- **Release pin.** `ReleaseRefV1 { manifest_blake3, publisher_key_id }` (`crates/luggage/src/release.rs:62`), a fixed 64-byte wire contract.
- **Identity roster.** `DeviceRecord { device_id, device_pubkey, label, mode, exposure, carriage, grant_ref }` and `DeviceRoster.revoked` (`dramatis/crates/personae/src/carry/mod.rs:403`, `:387`, as of Dramatis `b0b2fce`); public projection `DeviceView` (`dramatis/crates/dramatis/src/view.rs:64`).
- **Login authority.** Delegation certificates render to OpenSSH user certificates; host certificates were never built, so first-contact host-key prompts remain (`dramatis/design_docs/2026-08-12_ssh_ca_projection_plan.md`, 2026-10-02 correction).
- **Pull-based carriage.** Murm holders pull verified release-log editions over any carrier and sign custody acks (`murm/crates/holder/src/lib.rs`). Read at the module doc only.
- **Luggage in service.** `dramatis/design_docs/2026-11-05_fleet_custody_rollout_plan.md` records live signed publish and install on T-PC, S-PC, Y-PC, R-PC, Q-PC and iMac-M4, with X-PC unreachable during that rollout.

What is absent:

- **OS patch state.** A search for `unattended-upgrades`, `dnf check-update`, `softwareupdate`, `winget`, `reboot-required` and `needs-restarting` across `eidetic/crates`, `dramatis/crates`, `dramatis/support` and `murm/crates` (`.rs`, `.sh`, `.ps1`) returns no file.
- **Stored facts.** R-PC and X-PC rendered as "unreachable" on 2026-12-02 (house-fleet-and-resolved Progress) with no last-known state.
- **A pull path for facts.** Every probe is a push from O-PC.
- **A join between identities.** `HostKeyAlias` appears in no `.rs` file under `dramatis`, `mere/ports` or `murm`. The SSH alias and the `DeviceId` name the same machines and nothing relates them.
- **A machine-readable cohort.** "e356/c538/23c" is prose in the fleet custody rollout plan, whose D10 ("there better be a way to bump the fleet at the end of this") still owes a fleet-wide update path.
- **Windows as a target of `house fleet`.** Its probe and install scripts use `uname`, `command -v` and `sh`, so O-PC is only ever the controller there. Luggage's receiver is no longer in this position (see 2026-12-03).

## Findings (2026-12-03)

Three Luggage commits reached `main` after the read above (`3c38baf`, `f8e48aa`, `4601ed5`; merged at `0bcaf2e`). `Policy`'s four fields are unchanged.

- **One update account serves several products** (`3c38baf`, `graphshell:long-runs D38`). `luggage-ssh-update --policies DIR --default PRODUCT` serves the product the client names as its SSH command, read from `SSH_ORIGINAL_COMMAND` (`PRODUCT_REQUEST_ENV`, `crates/luggage/src/ssh.rs:346`), and only when `DIR` lists `<product>.json` (`select_policy`, `:370`). A request naming no product gets the default, so a sender written before products still reaches the custodian. A listed entry may link to a policy kept elsewhere, and that policy's own path is served so its lock and staging stay beside it. The single-policy form is unchanged.
- **Product names are constrained** (`is_product_name`, `crates/luggage/src/ssh.rs:350`): 1 to 64 lowercase ASCII letters, digits and inner hyphens, so a name is never a path. The README's example names are `djinn` and `djinn-resident-dev`.
- **The sudoers rule must keep the variable.** Under `sudo`, `SSH_ORIGINAL_COMMAND` is dropped unless the rule carries `env_keep` for it (`crates/luggage/README.md`, "One account for several products").
- **The receiver runs on Windows** (`f8e48aa`, `4601ed5`, `graphshell:long-runs D34`). `Policy::command` (`crates/luggage/src/ssh.rs:145`) still clears the installer's environment, then on Windows names `SystemRoot`, `windir` and `SystemDrive`, with `System32` as both the path and the working directory. The checks are the same on every platform: both signatures, the artifact digest, the version against the running one, and the allowlist. It runs as the installation's owner for a per-user install, so policy, feed and installer sit in that user's profile and no step crosses a privilege boundary.
- **Rehearsed on O-PC** (commit messages of `f8e48aa` and `4601ed5`): 39 tests passed; the receiver refused an unlisted product, a release by another key, an artifact signed by another key under a good manifest, and a release not newer than the running one, and published a good one. This is a local rehearsal without sshd in front, not a fleet install.

What these change here:

- **Cohort keys.** A cohort component is addressed on a host by its Luggage product name, so the keys under `[components]` take the product-name rule above.
- **P5.** A bump names a product per publish. A host lists only the products its administrator allowlisted, so "not listed on this host" is a third per-host outcome beside updated and unreachable.
- **P5 on O-PC.** The Windows receiver gives O-PC the same signed install path as the other hosts, so the bump no longer needs a separate Windows route. The rehearsal did not go through sshd. O-PC does run one (see the corrections below), and its `AllowUsers mark_` line would need the update account added.
- **P7.** The OS-update verb's restricted account, forced command and `sudo` rule already exist in this shape for Luggage. D2 dropped the verb later the same day, so nothing here uses that.

Read for the forks, same day:

- **`house` is its own workspace** (`crates/house/Cargo.toml`): 9,675 lines of Rust, 8 dependencies (`line-ceiling`, `responsa`, `regex`, `serde`, `serde_json`, `toml`, `sha2`, `semver`), with no signing, CBOR or git source. Its manifest comment gives the reason: a tagged install fetches no git sources of Eidetic's workspace (`line-ceiling D7`). `fleet`, `remote` and `watch` are 2,810 of those lines.
- **Eidetic's main workspace already takes `personae`** from `dramatis.git` as `identity` (`Cargo.toml`, `[workspace.dependencies.identity]`), so a crate there reads the roster without a new repository edge.
- **`murm-holder`** (`murm/crates/holder`, 1,107 lines): `HolderNode::agree(key: [u8; 32], retention)` (`src/node.rs:105`) over Stickleback logs, Memory and Noise-over-TCP carriers by default, Reticulum behind a feature. No other manifest in any family repository names it.
- **Dependency direction.** `murm/Cargo.toml` takes `muniment`, `stickleback`, `mere-proofs` and `luggage` from `eidetic.git`; no Eidetic manifest names Murm.
- **Luggage's signatures** are minisign (`crates/luggage/src/signing.rs:21`, `minisign-verify` under the `native` feature), a publisher key and not a device key. Report signing uses the roster's device key and shares nothing with it.
- **Live patch state was not read.** From O-PC, T-PC, S-PC, Y-PC, Q-PC and iMac-M4 (mesh address) answered on port 22 and refused the key; the custodian's agent pipe offered none. R-PC and X-PC timed out, as did iMac-M4 on its `192.168.1.224` address. Which hosts have an auto-updater enabled is unmeasured.

Corrections and additions read for D5 and D6, same day:

- **O-PC runs sshd.** Service `sshd` is running with automatic start, listening on port 22 (`0.0.0.0` and `::`), with the inbound firewall rule enabled; `sshd_config` sets `PubkeyAuthentication yes`, `PasswordAuthentication no` and `AllowUsers mark_`. Earlier text here said O-PC ran none; that was an inference from the Luggage rehearsal and was never checked.
- **One machine is on the second network, and nothing bridges it.** `~/.ssh/config` puts T-PC, Y-PC, S-PC, R-PC, Q-PC and X-PC on `192.168.4.x`, and O-PC holds `192.168.4.36/22`. Only iMac-M4 has an address on the wired `192.168.1.0/24` line (`192.168.1.224`), plus `192.168.4.28` while its Wi-Fi is joined to the mesh. The two networks have no route in either direction. Off the mesh Wi-Fi, SSH from the M4 reaches no fleet host.
- **What a push receiver is for.** A host that is up and on the mesh is dialable by the controller whenever the controller is on. A receiver matters when O-PC, a laptop, is off or away at check-in time.
- **The M4 today.** It carries the custodian, a resident and Luggage's restricted update account as hidden UID 450 (`dramatis/design_docs/2026-11-05_fleet_custody_rollout_plan.md`, Progress 2026-11-17).
- **Murm's carriers.** `murm-resolve` offers Memory and Noise-over-TCP by default, with `reticulum` and `p2panda` behind features; `murm-i2p` is a separate crate.
- **Host availability, from Mark (D5).** Q-PC is busy for about a month and R-PC needs a new SSD, which accounts for R-PC's timeouts.

## Target shape

### Host

The join between the roster and SSH. The roster is the source; the SSH config becomes an output.

```rust
struct Host {
    device_id: DeviceId,            // personae roster key
    label: String,                  // DeviceRecord.label
    routes: Vec<String>,            // ordered, as Target.routes today
    host_key_alias: Option<String>,
    groups: Vec<String>,            // os family, arch, role
}
```

### FactReportV1

Signed by the device key, so CBOR per `mere/design_docs/2026-10-06_data_formats_brief.md` (deterministic, strictly decoded). Field names follow osquery's tables (`os_version`, `uptime`, `mounts`) so the vocabulary maps without an osquery dependency.

```rust
struct FactReportV1 {
    device_id: DeviceId,
    seq: u64,                       // monotonic per device
    observed_unix: u64,             // host clock; the receiver stamps its own
    os: Os { platform, name, version, build, arch, kernel },
    boot_unix: u64,
    mounts: Vec<Mount { path, total, free }>,
    updates: Updates { manager, pending, security, reboot_required,
                       last_applied_unix: Option<u64>, auto_enabled },
    components: Vec<Component { name, version, commit, release: Option<ReleaseRefV1> }>,
    services: Vec<Service { name, state }>,
}
```

Collectors per OS, one module each in the pattern of `crates/house/src/watch/sys.rs`:

| Manager | Pending | Reboot needed |
|---|---|---|
| apt | `apt-get -s upgrade` | `/var/run/reboot-required` exists |
| dnf | `dnf check-update`, exit 100 | `dnf needs-restarting -r`, exit 1 |
| macOS | `softwareupdate -l` | "restart" in the listing |
| Windows | `Microsoft.Update.Session` COM search, plus `winget upgrade` for apps | `HKLM\SOFTWARE\Microsoft\Windows\CurrentVersion\WindowsUpdate\Auto Update\RebootRequired` |

The collector is Rust on the host and prints the report on stdout, which replaces the shell probe and makes a Windows host a possible target.

### Cohort

TOML, since a person authors it. It names what the fleet should run; drift is `FactReport.components` compared against it. Nothing actuates it (D7).

```toml
[components.custodian]
version = "0.0.4"
release = "<manifest blake3>:<publisher key id>"   # ReleaseRefV1

[os]
auto_updates = true      # an expectation; a host reporting otherwise is drift (D2)

[report]
holders = ["t-pc"]       # Murm holders that agree to every reporting device's log (D5, D8)
```

Holders are named by roster label and resolved through the host records, never by address.

### Carriage

A report is signed by the device key, so acceptance never depends on what carried it. One trait in the new crate, two adapters (D4):

```rust
trait Carriage {
    /// Reports this carriage has for `device` with `seq` above `after`, oldest first.
    fn fetch(&self, device: &DeviceId, after: u64) -> Result<Vec<SignedReport>, CarriageError>;
}
struct SignedReport { cbor: Vec<u8>, signature: [u8; 64] }
```

- **SSH.** When the controller can dial a host, it runs the collector there over the owner's ordinary SSH login and reads the report from stdout. There is no push and no report account (D7, D8). The loaned M4 is read only this way and has no timer (D6).
- **Murm.** Each device except the M4 appends its reports to a log keyed by its device key and serves it to holders. The cohort's holders, T-PC first, have agreed to that key (`HolderNode::agree`) and pull editions over whatever carrier `murm-resolve` can dial. The controller pulls the held editions from a holder and signs a custody ack the device can check. This is the path for a host the controller cannot reach at report time (D8). The adapter lives in Murm.

Both feed the same acceptance check (see Invariants), so the same report arriving twice is one stored report.

### Projections

Pure functions of (hosts, last report per host). Outside tools read them and never write back.

- **Ansible dynamic inventory.** An executable answering `--list` with `{"_meta":{"hostvars":{...}}, "linux":{"hosts":[...]}, "darwin":{...}}`. With `_meta` present, `--host` is never called. An Ansible host has one address, so fallback routes collapse to the route that last answered. A Windows host carries `ansible_connection=ssh` and `ansible_shell_type=powershell`.
- **OpenMetrics.** A `.prom` file for node_exporter's textfile collector: `fleet_updates_pending{host,manager,class}`, `fleet_reboot_required{host}`, `fleet_report_age_seconds{host}`, `fleet_component_info{host,component,version,commit} 1`.
- **OpenSSH.** A generated `Include` file of `Host` stanzas with `HostKeyAlias`, plus one `@cert-authority` `known_hosts` line once host certificates exist (owned by the SSH CA projection plan, not this one).
- **osquery.** Where it is installed, a collector may read `osqueryi --json`. Serving tables back would need a Thrift extension; the shared column names make that unnecessary.

## Invariants

- The device key is identity. Labels, aliases and routes are not.
- A report is accepted only from a non-revoked roster key, with a valid signature and `seq` above the last seen for that device.
- Every projection carries report age. A missing report reads as unknown, never as current.
- Projections are read-only and rebuildable from the roster and stored reports.
- No account is made for reports or updates. The controller reads over the owner's ordinary SSH login, and a Murm holder agrees to a device key (D7, D8).
- The tooling never runs an OS updater and never reboots a host (D2).
- Acceptance is the same over every carriage. A carriage delivers bytes and decides nothing.

## Edge cases

- **Ansible controller.** It does not run natively on Windows and O-PC is the controller, so using it means WSL or a Linux controller.
- **Ansible authority.** It needs a general shell on each target. With no actuator of our own (D7), adopting it would make it the fleet's only actuator, with shell authority outside the custody model.
- **Reboots.** A restart leaves the vault locked until an attended native unlock (fleet custody rollout Progress), so a reboot costs that host its SSH agent until a person is present. Under D2 a needed reboot is only reported; an OS auto-updater that restarts on its own still has this cost.
- **Auto-updates off.** The report shows it and drift names it. Turning it on is a manual step on that host (D2).
- **MDM.** Windows 11 Home cannot enroll, and enrolling the loaned M4 would breach `dramatis:fleet_custody_rollout D9`. MDM is out of this plan.
- **SELinux.** A new binary under `/usr/local/libexec` on an SELinux host needs the `bin_t` rule of `dramatis:fleet_custody_rollout D2`.
- **The loaned M4.** It carries the collector binary and nothing else new (D6). Off the mesh Wi-Fi it is unreachable by any carriage here and shows its last report with its age.
- **A holder that is off.** The device keeps the report in its own log and serves it when a holder next pulls. T-PC is a laptop, so adding a second holder to the list is the remedy when it travels.
- **Privacy.** Package and service lists are sensitive. Reports carried beyond SSH are sealed to roster devices.
- **Clock skew.** `observed_unix` is the host's claim; age is computed from the receiver's stamp.
- **Stale reference.** The SSH CA projection plan cites a device pairing plan that now sits at `mere/design_docs/archive_docs/2026-10-28/2026-10-02_device_pairing_by_key_plan.md`.

## Phases

Numbered for reference. Each names what it needs.

**P0. Host records.** Opens the `fleet-facts` crate in Eidetic's main workspace (D3). A `Host` list built from the roster's public view and the SSH config, joined on a recorded device-to-alias mapping.
Done when: unit tests cover a device with two routes under one `HostKeyAlias`, a revoked device dropping out, and an alias with no roster entry being reported rather than silently included; and a live run on O-PC lists all eight fleet machines with their `device_id`.

**P1. Fact collectors and `FactReportV1`.** Needs P0. The four OS collectors, canonical CBOR encoding and device-key signing.
Done when: a vector test fixes the canonical bytes; decoding refuses unknown fields, a bad signature, a revoked key and a replayed `seq`; each collector has a parser test against captured command output for apt, dnf, macOS and Windows; and a live report is produced on at least one host per manager.

**P2. Stored reports and age.** Needs P1. The controller keeps the last accepted report per device.
Done when: a host that is unreachable renders with its last report and that report's age; a host with no report renders as unknown; and a test shows a later report with a lower `seq` does not replace the stored one.

**P3. Cohort file and drift.** Needs P2. Parse the cohort TOML and compare it against stored reports.
Done when: drift is reported per host and component with both versions named; a host matching the cohort reports clean; and a live run reproduces the custodian, resident and client versions the fleet custody rollout recorded.

**P4. Projections.** Needs P2. Ansible inventory, OpenMetrics text and the OpenSSH include.
Done when: golden tests fix each output; `ansible-inventory --list` accepts the inventory executable; `promtool check metrics` accepts the `.prom` file; and `ssh -G <alias>` resolves through the generated include.

**P5. Fleet bump through Luggage (withdrawn, D7).** Needed P3. Bring a drifting host to the cohort by publishing and installing the named release through its existing protected feed. Discharges `dramatis:fleet_custody_rollout D10`.
Done when: one command moves every reachable host to the cohort's releases, an unreachable host is reported and left alone, a product a host does not list is reported for that host and left alone, and a follow-up drift run reads clean for the hosts that updated.

**P6. Check-in carriage.** Needs P2 (D4, D8). The carriage trait, the SSH pull adapter over the owner's login, and the Murm holder adapter in Murm. Holders come from the cohort file, T-PC first (D5); the M4 takes the collector binary only (D6).
Done when: with the controller offline at report time, a mesh host's report is held by T-PC's Murm holder and later accepted by the controller from T-PC; with T-PC off, a second listed holder holds it; the controller's SSH pull reads a reachable host's report with no account added on it; the M4 reports on a controller pull and has no timer, account or service added; acceptance refuses a revoked device, a bad signature and a replayed `seq` over either carriage; the same report arriving over both carriages is stored once; and the device checks the controller's custody ack.

P7 (an OS update verb) was dropped by D2. The number is not reused.

## Progress

- 2026-12-02: Plan created (`fleet-facts D1`). Nothing built.
- 2026-12-03: Findings added for Luggage's product dispatch and Windows receiver (`3c38baf`, `f8e48aa`, `4601ed5`); P5's done-condition gains the unlisted-product outcome. Nothing built.
- 2026-12-03: The three opening forks answered (`fleet-facts D2` to `D4`): OS updates observed only, a `fleet-facts` crate in Eidetic's main workspace, and SSH plus Murm carriages behind one trait. P7 dropped, P6 unblocked with two open items, the cohort's `reboot` key removed. Nothing built.
- 2026-12-03: The two P6 items answered (`fleet-facts D5`, `D6`): a receivers list in the cohort file starting with T-PC, and the loaned M4 pulled by the controller only. Two earlier statements corrected in Findings (O-PC runs sshd; no host bridges the two networks). Nothing built.
- 2026-12-04: `fleet-facts D7`. Luggage deleted from the workspace, P5 withdrawn, the report account and restricted-account actuation withdrawn. Nothing built.
