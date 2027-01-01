# Common authoring protocol

**Status: in progress, 2026-12-31.** Shared data and checks live in
`crates/source-edit` (mere-edit). An owner can use the envelope without
using the UTF-8 profile. Its parser, storage, grants and review workflow
remain authoritative.

## Decisions

- **D1. Common contract (Mark, 2026-12-29).** Refines engine split D40.
  “One shared request and outcome, with typed operations per domain. Share text edits where applicable; owners validate and commit. (Recommended)”

  Links: area The stack · draws on mere:engine-split D40 · plans authoring · summary Share the envelope and the UTF-8 profile; keep validation local.

- **D2. Explicit refresh (Mark, 2026-12-29).** Refines D1.
  “Reject stale applies. Allow an explicit refresh that maps provably untouched ranges into a new proposal, preserving the original for comparison. (Recommended)”

  Links: area The stack · draws on authoring D1 · plans authoring · summary Refresh is a new proposal based on a checked edit history.

- **D3. Durable identity (Mark, 2026-12-29).** Refines document parts D26.
  “Mint durable IDs when a part is referenced, kept or explicitly named. Record verified moves and derivations. Ordinary selections stay private. (Recommended)”

  Links: area The stack · draws on graphshell:document-parts D26 · plans authoring · summary Continuity is evidence held separately from an immutable citation.

- **D4. Disclosure (Mark, 2026-12-29).** Refines D1.
  “Host grants a bounded snapshot or selected parts, with a separate whole-document grant. Existing explicit whole-source pack workflows stay valid. (Recommended)”

  Links: area The stack · draws on authoring D1 · plans authoring · summary Only disclose the material granted to this invocation.

- **D5. Compound commands (Mark, 2026-12-29).** Applies D1.
  “Check all known targets before submitting, stop on the first rejection and show each applied, failed or unattempted result. (Recommended)”

  Links: area The stack · draws on authoring D1 · plans authoring · summary Preflight all owners and report any partial completion.

- **D6. Identity through edits (Mark, 2026-12-29).** Refines D3.
  “Keep identity through explicit same-document moves; copying or transferring to another document creates a derived identity. A complete replacement needs explicit continuity evidence. (Recommended)”

  Links: area The stack · draws on authoring D3 · plans authoring · summary Moves preserve identity; copies derive, replacement needs evidence.

- **D7. Guest addressing (Mark, 2026-12-29).** Refines D4.
  “Give new components invocation-local handles and relative coordinates. Only the host resolves real documents, revisions and durable IDs. (Recommended)”

  Links: area The stack · draws on authoring D4 · plans authoring · summary Resolve guest handles against a single granted invocation.

- **D8. Contract distribution (Mark, 2026-12-29).** Applies D1.
  “A separately versioned authoring WIT package distributed by Graphshell, with typed domain interfaces; keep the host-neutral Rust contract in Eidetic. (Recommended)”

  Links: area The stack · draws on authoring D1, graphshell:wasm-components D5 · plans authoring · summary Independent WIT version distributed by Graphshell.

- **D9. Dependency review (Mark, 2026-12-31).** Applies graphshell:common-authoring D9–D11 to the host-neutral dispatcher. “Let an owner declare typed result and input slots, such as a passage reference accepted as a graph endpoint. Reject undeclared conversions. (Recommended)”

  Links: area The stack · draws on authoring D5, graphshell:common-authoring D9, graphshell:common-authoring D10, graphshell:common-authoring D11 · plans authoring · summary Only resolve typed dependencies after confirmed completion.

## Phases and done-conditions

**Joint dispatch (2026-12-31).** Require a closed selection of groups,
typed dependency bindings and all-target preflight. Exercise out-of-order
groups, cycles, stale and refused targets, unconfirmed outputs, revocation
at use and independent choices. Verify an accepted prefix never replays.

**Owner boundary.** The host binds request, author, schema, owner, target
and expected version to a typed operation. A proposal is inert. A changed
grant, target or revision can still refuse at commit. Submission, acceptance,
application and durable persistence are distinguishable. Queuing is limited
to operations whose owner supports offline review (family composition
brief CP4 in Mere). Reopening obtains fresh authority. An application
candidate is never itself a published receipt.

**Revision-bound text.** Knot and Isocosm can share one UTF-8 batch. Each
range is half-open in the original bytes, on character boundaries. Reject
overlap, ambiguous insertions, overflow and wrong instances. A refresh must
verify every intervening revision and the exact current bytes, refuse an
intersecting change even if undone and leave the old preview available.

**Parts and portable access.** A bounded view can only propose changes
inside its disclosed regions. A selection reads without minting an ID.
A retained reference pins one owner/resource, edition, profile and exact
selector. Provenance connects later occurrences without rewriting that pin.
Duplicate words, matching quotes and equal offsets are not proof.

**Integration.** Domain adapters keep their actual units: UTF-8 for source
editors, byte patches with expected bytes for Genet, graph statements for
Mere, arrangement operations in musical time for Woodshed. The portable
interface has to agree with the native contract. Check both success and
refusal, including stale authorizations and attempts to escape a grant.

**Asynchronous owners, 2026-12-30.** Apply D5 and
turnstone:authoring-commands D2. Stop dispatch at submission or acceptance
as well as refusal. Only an applied or durable owner result can advance
the ordered list. Recheck the remaining suffix after matching the pending
owner receipt; never replay a completed prefix.

## Findings

- 2026-12-29. `Proposal::application` verifies an exact source snapshot and
  constructs a candidate. Only the caller knows if it installed that
  candidate. A pair of matching endpoint strings cannot prove continuity.
  The receiving paths are Knot's `source_edit.rs` and Isocosm's
  `pack_author/mod.rs`. Cambium owns selection affinity, IME and undo.

## Progress

- 2026-12-29. Recorded the owner boundary, refresh, identity and disclosure rulings.
- 2026-12-29. Added the typed owner request and outcomes. A committed
  text edit checks its installed after image. Refresh maps across an
  unbroken sequence of these edits; a caret tied with a change refuses.
- 2026-12-29. Implemented ordered dispatch with all-target preflight,
  one-shot relative text grants and transfer tracking. A refresh checks
  the read range of a copy too, even though that range is not written.
  Owners provide persistent IDs and edition keys; a session stamp alone
  cannot name an edition after reopening.
- 2026-12-30. The original dispatch advanced after queue acceptance.
  Pause on pending outcomes and cover both submission and acceptance.
- 2026-12-31. [Joint dispatch](../../../crates/source-edit/src/joint.rs)
  validates typed bindings, orders the chosen subgraph and stops on
  pending or missing evidence without misreporting a confirmed write.
