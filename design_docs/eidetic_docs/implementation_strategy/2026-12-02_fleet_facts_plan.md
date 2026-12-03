# Fleet facts plan: host records, signed fact reports, a cohort file and projections for outside tools

**Status (2026-12-02):** plan, a draft awaiting review; nothing built. One decision answered (`fleet-facts D1`); three forks open.

Follows [2026-12-02_house_fleet_and_resolved_plan.md](2026-12-02_house_fleet_and_resolved_plan.md), which gave `house` a fleet updater for itself. This plan covers what that updater leaves out: what each machine is running, whether its OS is patched, what the fleet is supposed to be running, and how existing tools (Ansible, Prometheus, OpenSSH, osquery) read that without the mesh becoming a configuration manager.

Code samples here are illustrative, not compile-ready.

## Decisions

- **fleet-facts D1, plan document in Eidetic (Mark, 2026-12-02):** "write this up as a plan doc in eidetic". The plan lives here beside the `house fleet` plan. Where the code lives is Fork 2 and is not settled by this answer.

  Links: draws on house-fleet-and-resolved D1, house-fleet-and-resolved D4 · summary The fleet facts plan is tracked in 2026-12-02_fleet_facts_plan.md in Eidetic.

## Open forks

Each is Mark's. Phases that depend on one say so.

1. **OS updates: observe or trigger.** Observe only, leaving patching to each OS's own auto-updater and reporting its state. Or add a fixed `os-update` verb beside Luggage's publish and install, which needs one root rule per host for exactly that command.
2. **Home for facts and projections.** Inside `house`, which already carries `fleet` and `remote`. Or a separate crate, leaving `house` as repository checks plus installs.
3. **Carriage for check-in reports.** Murm's holder path (pull over any carrier, signed custody acks). Or SSH only, with last-known reports cached on the controller.

## Findings (2026-12-02)

What exists, read at `be8b350`:

- **Host list.** `Target { name, routes, key_alias }` (`crates/house/src/fleet/ssh.rs:12`), parsed from `~/.ssh/config`. Stanzas sharing a `HostKeyAlias` are ordered fallback routes to one machine.
- **Live probe.** `HostProbe { route, platform, has_cargo, has_cc, installed_version, cached_head }` (`crates/house/src/fleet/ssh.rs:23`), filled from a POSIX script printing `KEY=value` lines (`probe_target`, same file). `house fleet` prints it as a table and keeps nothing.
- **Job records.** `Record` (`crates/house/src/remote/record.rs:179`) carries `host`, `free_before`, `free_after` and `build_dir_bytes` per `house remote` run, as JSON under `~/lanes/records/`.
- **Signed update actuator.** Luggage's `publish-v1` frame of manifest, signature and artifact (`crates/luggage/src/ssh.rs`), verified against `Policy { feed, publisher_key, target, installer }` through a forced-command account. Limits: manifest 256 KiB, signature 16 KiB, artifact 128 MiB. The release must be `UpdateFormat::External` with an artifact BLAKE3.
- **Release pin.** `ReleaseRefV1 { manifest_blake3, publisher_key_id }` (`crates/luggage/src/release.rs:62`), a fixed 64-byte wire contract.
- **Identity roster.** `DeviceRecord { device_id, device_pubkey, label, mode, exposure, carriage, grant_ref }` and `DeviceRoster.revoked` (`dramatis/crates/personae/src/carry/mod.rs:368`, `:392`); public projection `DeviceView` (`dramatis/crates/dramatis/src/view.rs:77`).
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
- **P5 on O-PC.** The Windows receiver gives O-PC the same signed install path as the other hosts, so the bump no longer needs a separate Windows route. Reaching O-PC from another machine still needs sshd there, which the rehearsal did not use.
- **P7.** The OS-update verb's restricted account, forced command and `sudo` rule already exist in this shape for Luggage. Whether the verb is a listed product or a separate command is part of Fork 1 and is not settled here.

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

TOML, since a person authors it. It names what the fleet should run; drift is `FactReport.components` compared against it, and Luggage is the actuator already installed.

```toml
[components.custodian]
version = "0.0.4"
release = "<manifest blake3>:<publisher key id>"   # ReleaseRefV1

[os]
auto_updates = true
reboot = "report"        # report | window
```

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
- Actuation goes through fixed-verb restricted accounts, as Luggage does today.

## Edge cases

- **Ansible controller.** It does not run natively on Windows and O-PC is the controller, so using it means WSL or a Linux controller.
- **Ansible authority.** It needs a general shell on each target, which Luggage's restricted account refuses on purpose. Adopting it adds a second, wider actuator outside the custody model.
- **Reboots.** A restart leaves the vault locked until an attended native unlock (fleet custody rollout Progress), so an unattended reboot costs that host its SSH agent until a person is present.
- **MDM.** Windows 11 Home cannot enroll, and enrolling the loaned M4 would breach `dramatis:fleet_custody_rollout D9`. MDM is out of this plan.
- **SELinux.** A new binary under `/usr/local/libexec` on an SELinux host needs the `bin_t` rule of `dramatis:fleet_custody_rollout D2`.
- **Privacy.** Package and service lists are sensitive. Reports carried beyond SSH are sealed to roster devices.
- **Clock skew.** `observed_unix` is the host's claim; age is computed from the receiver's stamp.
- **Stale reference.** The SSH CA projection plan cites a device pairing plan that now sits at `mere/design_docs/archive_docs/2026-10-28/2026-10-02_device_pairing_by_key_plan.md`.

## Phases

Numbered for reference. Each names what it needs.

**P0. Host records.** A `Host` list built from the roster's public view and the SSH config, joined on a recorded device-to-alias mapping.
Done when: unit tests cover a device with two routes under one `HostKeyAlias`, a revoked device dropping out, and an alias with no roster entry being reported rather than silently included; and a live run on O-PC lists all eight fleet machines with their `device_id`.

**P1. Fact collectors and `FactReportV1`.** Needs P0. The four OS collectors, canonical CBOR encoding and device-key signing.
Done when: a vector test fixes the canonical bytes; decoding refuses unknown fields, a bad signature, a revoked key and a replayed `seq`; each collector has a parser test against captured command output for apt, dnf, macOS and Windows; and a live report is produced on at least one host per manager.

**P2. Stored reports and age.** Needs P1. The controller keeps the last accepted report per device.
Done when: a host that is unreachable renders with its last report and that report's age; a host with no report renders as unknown; and a test shows a later report with a lower `seq` does not replace the stored one.

**P3. Cohort file and drift.** Needs P2. Parse the cohort TOML and compare it against stored reports.
Done when: drift is reported per host and component with both versions named; a host matching the cohort reports clean; and a live run reproduces the custodian, resident and client versions the fleet custody rollout recorded.

**P4. Projections.** Needs P2. Ansible inventory, OpenMetrics text and the OpenSSH include.
Done when: golden tests fix each output; `ansible-inventory --list` accepts the inventory executable; `promtool check metrics` accepts the `.prom` file; and `ssh -G <alias>` resolves through the generated include.

**P5. Fleet bump through Luggage.** Needs P3. Bring a drifting host to the cohort by publishing and installing the named release through its existing protected feed. Discharges `dramatis:fleet_custody_rollout D10`.
Done when: one command moves every reachable host to the cohort's releases, an unreachable host is reported and left alone, a product a host does not list is reported for that host and left alone, and a follow-up drift run reads clean for the hosts that updated.

**P6. Check-in carriage.** Blocked on Fork 3.
Done when (either answer): a host that the controller cannot dial still delivers a report the controller accepts, shown with a host on the second network.

**P7. OS update verb.** Blocked on Fork 1; exists only if the answer is "trigger".
Done when: the verb runs the native updater through a restricted account with a fixed argument list, returns a result record, refuses the ordinary SSH key, and never reboots unless the cohort's `reboot` setting allows it.

## Progress

- 2026-12-02: Plan created (`fleet-facts D1`). Nothing built.
- 2026-12-03: Findings added for Luggage's product dispatch and Windows receiver (`3c38baf`, `f8e48aa`, `4601ed5`); P5's done-condition gains the unlisted-product outcome. Nothing built.
