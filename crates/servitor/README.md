# servitor

Terminology (2026-09-20): **participant** is the platform admission role;
**servitor** is a resident helper. **Denizen** now belongs to Isometry's
simulation vocabulary. Existing `DENIZEN_DOMAIN`, `denizen.binding`, and
`denizen:` author spellings remain compatibility identifiers. See Mere's
[canonical terminology](https://github.com/merely-made/mere/blob/main/design_docs/TERMINOLOGY.md).

Capability-scoped resident helpers for graph applications: a **participant** holds a
scoped structural capability and proposes changes through a validating gate,
attributed and revision-checked.

A participant is anything admitted to act on a graph, a resident helper (a
servitor), a script, a scenario runner, a remote peer, an agent. It holds a
keyholder identity and a capability, and proposes **petitions** that the gate
validates and commits. A participant's inner world is an ordinary
`periplus::GraphLog`, the nested graph a graph-bearing node points at; wiring
a host-graph node to bear it is the host's job.

Headless and app-agnostic. Owns the shared capability algebra and depends on
`periplus` for the nested-graph substrate, plus Personae and Insigne from
Dramatis for signed delegation and proof checking.

## Modules

| Module | Public items |
| --- | --- |
| root | `Subject` (a 32-byte public key; `new`, `from_hex`, `to_hex`, `to_author`) |
| `cap` | `Cap`, `Capability`, `ScopePath`, `FacetNamespace`, `CapError`, and `assert_capability_laws` |
| `grant` | `Grant`, `Mode`, `AuthorityProvider`, `GrantTable` |
| `gate` | `Gate`, `GateError`, `read_projection`, `GRANT_PREFIX`, `PROJECTION_TAG`, `PROJECTION_MEDIA_TYPE` |
| `delegation` | `DelegationTable`, `ChainError`, `cap_path`, `mode_action`, `scope_for`, `root_certificates`, `DENIZEN_DOMAIN` |
| `resident` | `ResidentId`, `BodyRevision`, `Lifecycle`, `ResidentBinding`, `Trigger`, `RunTicket`, `AdmissionError`, `admit`, `revalidate` |
| `run` | `RunHeader`, `RunId`, `Correlation`, `RunLimits`, `Usage`, `Effect`, `EffectKind`, `RunEvent`, `ResultKind`, `RunPhase`, `TerminalOutcome`, `RunError`, `RunReducer` |

## Resident admission

`resident` separates an installed instance (`ResidentId`), its authority
principal (`Subject`), and its body revision (`BodyRevision`). The host supplies
those identities, a binding generation, lifecycle state and a manual, journal
or clock trigger. The module mints no keys, reads no clock and adds no runtime
or model dependency.

`admit` checks an active binding, a well-formed trigger and every required
capability against the current provider. Its `RunTicket` is a snapshot, not a
capability: `revalidate` checks the current binding, lifecycle and authority
again, retaining the original permission requirements alongside any added by
the caller. Hosts must still gate individual actions and persist their own lifecycle
decisions. Tickets neither dispatch nor replay effects.

This is the R1a source implementation described in the
[resident/run redesign](https://github.com/merely-made/mere/blob/main/design_docs/mere_docs/implementation_strategy/2026-08-13_graph_behaviors_plan.md#8-servitor-resident-and-run-redesign-2026-09-20).
The independent Eidetic promotion gate on 2026-10-19 passed Servitor's 98 unit tests. Procedural
guidance and evaluated adoption are later slices.

## Run outcomes

`run` reduces recorded events without executing work. Its immutable header
retains the ticket, host-assigned run ID, start time and limits. Correlations
bind each result to its run, step, attempt and generation. Run IDs belong to
a host namespace; consumers must also retain the session or equivalent owner.

Hosts persist accepted intents before dispatch and observed results afterward.
Every intent consumes a positive decision charge and must fit the remaining
budget. Results remain recordable after spending a budget. Cancellation and
interruption retain unresolved consequential operations for explicit
reconciliation; replay never retries them. A ticket still needs live authority
and binding revalidation at dispatch.

R1b includes source tests using a deterministic provider stub, stale replies,
budget accounting and recovery. These tests passed in the independent Eidetic promotion gate on 2026-10-19. A persisted host observation does not itself prove external effect
completion or durable graph persistence; those acknowledgements belong to the
consumer's ports.

## Capabilities

`Cap` is a type with a coverage order, not a string with a prefix test. It has
three shapes:

- **Power**: a named member of a closed set (an app's rings). Coverage is
  equality, so adding a new power name cannot widen a grant already issued.
- **Scope**: a `ScopePath`, an unbounded hierarchy compared per segment, so
  `app/nav` does not cover `app/navigate`. `ScopePath::parse` rejects `.` and
  `..`, and an empty path is the root scope.
- **Facet**: a `FacetNamespace`, compared by dot segment, so `web.` covers
  `web.viewer` while refusing `website.viewer` and `denizen.binding`.

Cross-kind coverage is always false. `Capability::covers` must be reflexive and
transitive; `assert_capability_laws` checks that over a sample rather than
trusting it.

`Grant` is `{ subject, cap, mode, expires_at_ms }`. `Mode` is ordered
`Read < Write < Delegate`. Expiry is judged against a host-set clock
(`GrantTable::set_now`); the crate never reads a clock of its own.

## Authority and the gate

`AuthorityProvider::covers(subject, needed, mode)` is the replaceable read
boundary, mirroring `gemot::MootAuthorizationProvider`. `GrantTable` is the
minimal implementation, a flat list of grants answered by each grant's
capability order. The richer provider (meadowcap-shaped structural caps over
graph-cluster-derived namespaces, layered with policy facts) drops in without
the gate changing.

`Gate::petition(provider, nested, subject, claimed, expected, specs)` runs one
pipeline: refuse specs that touch a grant projection, check authority at
`Mode::Write`, check every touched node id falls under the claimed scope by
segment, require a covering facet capability for every `SetFacet` or
`RemoveFacet`, then commit through periplus's attributed revision-checked
batch. It returns `Committed` or a `GateError` of `Unauthorized`,
`OutOfScope`, `UnauthorizedFacet`, `TouchesProjection`, or `Commit`.

`Gate::project_grant` writes a grant into the nested graph as a read-only
projection node (id `grant:<cap wire form>`, tagged `grant-projection`, media
type `application/vnd.mere.grant+json`). `read_projection` reads it back, or
returns `None` if the node is not fully understood.

## Delegation

Certificates, attenuation, chains, and revocation live in `personae`. This crate
contributes the typed capability view over the same certificates, so the participant
tier and the moot tier share one delegation system. `DelegationTable` holds a
root key, adopts `SignedDelegationCertificate`s signed for the `mere.denizen`
domain and the resource the host names, revokes by `DelegationId`, and
verifies chains (`verify_chain`, `ChainError`). `cap_path`, `mode_action`,
and `scope_for` map a `Cap` plus `Mode` into a `CapabilityScope`.

Each certificate names one action, spelled as a UCAN command: `/denizen/read`,
`/denizen/write` or `/denizen/delegate`. `root_certificates` returns one for each
action a mode grants, so write access is a write certificate and a read
certificate. A holder passes an action on from the certificate that names it.
Certificates issued earlier put `read`, `write` and `delegate` together under
those short names; they still cover what they covered, and are never issued now.
A child with a new name does not attenuate a parent with the short ones.

## License

MPL-2.0 (see LICENSE).
