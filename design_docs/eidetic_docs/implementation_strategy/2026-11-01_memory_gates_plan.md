# Memory gates plan: Eidetic's open phases after P4a

**Status (2026-12-13):** in progress. D1 to D26 are answered. D25 records
the redb 4 ruling of 2026-11-13; D26 specifies the scoped manifest API.
Landed in Eidetic: P4 S1 (`496ad9d`, stop-word polish
`8960601`), S4's records (`c96092d`), S3's model assessor (`365f569`, first
real-model run `067e295`), S6a's promoted capture core (`9dcb2c8`, `a799cdd`,
`ec516fc`, `0b615d4`), D8 phase 1 (`26c5efa`, `0cd9047`) and the IndexedDB
lifecycle (`aea66e8`); the ESP adapter left for Distillery (`6b4ec49`).
Landed in Mere: S2 and S4's Mere half (from branch `agent/p4-s2`), D6's
follower queue, S5's lexical goal surface (merge `f23ddcc0e`) and its model
path (merge `b82e62ed4`). Turnstone runs on the promoted capture core
(`9f01378a`). Since then `b793dd1` (2026-11-13) moved muniment to redb 4,
removed upgrade-on-open and refuses redb 2 files; D25 records that ruling
and replaces D8. Open: the capability ledger (P0), the encounter,
admission and capture gates (P1, P2, P3), the rest of P4 (proposals through
Alembic's workshop wait on D11; S6 past S6a), headed browser qualification
(P5) and storage, custody, retention and exchange (P6).

Cut on 2026-11-01 from
`2026-10-11_eidetic_development_plan.md`, archived whole in
`../../archive_docs/2026-11-01/` (D1). Landed there: P4a, the model-free
retained research milestone M1-M5, complete for the recorded Linux source
cohort (Turnstone `554f323f`, Mere `845fe1c4`, Genet `b7c0bef`); the embedding
envelope (2026-10-20, qualified through Mere's resident I10 gate); the inference
surface (resident I5); the first browser encounter slice (`8c490e23`,
2026-10-12); the first portable-clip transfer draft and its native receiver
(2026-10-11, 2026-10-12); the native Knot and Redshank custody, retention and
onward-export receipts (2026-10-19, 2026-10-20); and lexical recall's source
home in `crates/eidetic-search`.

The keyword is `memory_gates`. The archived plan's keyword, `eidetic_development`,
named the founding program, which has landed its model-free baseline. What
remains is one build (P4's goal/query consumer and tag suggestions) and a set
of named qualification gates over built code, each saying what a receipt must
show before a claim widens. Phase numbers keep the archived plan's, because
the Esp, Mere, Turnstone and Woodshed plans cite its phases by name.

**For:** finishing Eidetic's retained-content and memory program: encounters
preserved through intake, history and captured content admitted to the chosen
mere, recall and model work over named evidence, browsing in a browser, and
storage, custody and exchange of portable collections, each with a receipt
that names its source, host and limits.

Not here:
- The M5 follow-ups, improved clipped labels and automatic restored-pane
  recovery: Turnstone work, in `turnstone/design_docs/`. The M5 receipt bounds
  its own claim without them.
- Generated-answer quality (the 8/15 semantic score) and the optional-inference
  path: Distillery and Turnstone's `cross_source_answers_20261022` packet, and
  `graphshell/design_docs/graphshell_docs/implementation_strategy/2026-10-28_resident_inference_plan.md`
  and `distillery/design_docs/implementation_strategy/2026-10-28_distillery_models_plan.md`.
- Dependency version moves and lockfile migrations:
  `mere/design_docs/mere_docs/implementation_strategy/2026-10-28_workspace_hygiene_plan.md`.
  This plan supplies use cases and gates for Fjall storage, JSON Schema and
  tokenizers; it starts no competing migration.
- Community collection publication and subscriptions:
  `gemot/design_docs/moothold_docs/implementation_strategy/2026-11-01_moot_publication_plan.md`.
- The source-size check and prek hooks: `../../archive_docs/2026-12-08/2026-10-30_line_ceiling_plan.md`.

Receipts from this plan's runs belong in
`archive_docs/receipts/2026-11-01_memory_gates_plan_receipts.md`, never in this
plan (DOC_POLICY §8); as of 2026-12-08 that file has not been written. The archived plan's receipts stay in
`archive_docs/receipts/2026-10-11_eidetic_development_plan_receipts.md`; the M1-M5
run outputs they cite are at `Code/testing/eidetic/` (D3). Evidence that matters
is a test in the repository or a line in Findings.

## Constraints

Carried from the archived plan; none is a new ruling.

- **Host-owned authority; existing formats.** Eidetic keeps retained facts
  interpretable independently of an open browser or loaded model. The ownership
  table below does not authorize changing domain semantics or replacing stored
  formats silently; new records follow the workspace data-format rulings
  (`repos/mere/design_docs/2026-10-06_data_formats_brief.md`), and existing
  signed, hashed or persisted bytes need explicit compatibility work.
- **Extend before adding.** Extend existing modules before proposing further
  crates, a database, a query-language runtime or an execution supervisor.
- **Stay inside the cohort.** A receipt covers its recorded source cohort and host.
  A pin difference alone neither invalidates a frozen native receipt nor
  justifies a blanket relock. Compile, automated, headed and physical evidence
  are recorded separately; native and browser consumers are qualified separately.
- **No acquisition by intake.** Importing history, gathering loaded links and
  retaining a clip fetch no destination page. A crawl is an explicit,
  bounded, cancellable action with its limits recorded.
- **Dependency use is part of every phase.** Each phase updates the P0 ledger
  rows it touches with the API used, source and version, feature set, target,
  consumer and validation, and a disposition: use as supplied, adapt, repair
  our use, upstream fix, or replace with evidence. Do not claim dependency
  counts or browser suitability from manifest inspection.
- **Test sealers are not custody.** The portable test sealer is not
  cryptographic product qualification.

| Owner | Responsibility | Consumer boundary |
|---|---|---|
| Muniment | Byte backends, immutable blobs, mutable slots, journals, atomic storage operations | The host chooses a backend and custody policy |
| Chartulary / Stemma | Resource graph, attributed edits, individual encounters, owner-scoped branches | External observations are admitted through explicit mappings; arena handles are not portable visit identities |
| Eidetic | Portable intake, typed retained content, schemas, source evidence, browsing corpus, model/corpus/evaluation artifacts | Keeps retained facts interpretable independently of an open browser or loaded model |
| Pandect | Session manifests and lifecycle, graph/reference adapters, settings, restoration, graph-aware retention | Session attachment and saved view state stay distinct from durable facts |
| Inker | Engine routing and the document/session/capture contracts engines implement | Reports what the selected engine can actually expose |
| Fleece | Extraction, clipping, observed content links, bounded traversal over supplied sources | Source acquisition and session admission stay explicit adapters |
| ESP / eidetic-search | Model execution, embeddings, numerical retrieval, lexical recall, ranking fusion | Results derive from named source versions and settings |
| Distillery | Model selection, supervised jobs, execution status, reusable work surfaces | Uses ESP for execution and Eidetic for artifacts; the owning application admits proposed edits |

## Phases

### P4. Recall and model work over named evidence: the remainder (next, D2)

*Landed (archived plan P4): the embedding envelope, 2026-10-20.
`EmbeddingEnvelopeV1::ensure_compatible`
(`crates/eidetic-core/src/models/embedding.rs:126`, commit `937d777`) with ESP's
provider-bound `compatibility_space()`
(`distillery/crates/esp/src/embed/provider.rs:75,117,156`), qualified through Mere's
resident I10 gate (`mere/support/receipts/resident-embedding-20261020/qualification.json`):
cold reopen accepts a matching space, refuses a same-dimension foreign space and
changed source, chunker or legacy records, and measures lexical, vector and
fused recall on a frozen corpus. Also landed: the inference surface (resident
I5: `models::inference::InferenceRunRecord`, `models::recall::InferencePassage`,
streaming, pause, resume, cancel and reopen of a past answer with the origin
offline), and the bounded answer contract (`models::answer::AnswerSupport`,
focused coverage; its model qualification is tracked in Turnstone's packet).*

The remainder is a goal/query consumer and tag work, with the archived plan's
constraints:

1. **Goal/query consumer.** Compose one real consumer that takes a goal or
   query, directs Fleece traversal over supplied sources (bounded by node, depth,
   fan-out, request and byte limits, with cancellation, omissions and source
   receipts), and assesses retrieved material through ESP. Results cite exact
   retained source versions and explain the traversal choices. Graph changes
   are proposals the owning application admits. Alembic's workshop
   (`distillery/crates/athanor/src/alembic/workshop.rs`) already owns shared
   selected-source proposals, review and acceptance; reuse it rather than
   building a second review surface. Alembic selectors are UTF-8 byte offsets
   and Eidetic passage selectors are Unicode scalar offsets, so any handoff
   converts against the exact retained bytes with boundary checks.
2. **Tag suggestions (CP3).** Generated tag suggestions are queryable with their
   producer, run, input revision, settings and review state, outside asserted
   personal `taggedWith`. Accepting one creates a personal assertion citing the
   suggestion; rejecting or regenerating cannot rewrite existing personal tags.
   Reuse identity-owned `TagConcept` and attributed resource statements. A
   suggestion is queryable at its declared keeping tier without becoming a
   personal tag or requiring an explicit clip promotion.
3. **Lifecycles.** Runtime observations, retained clips and notes, and
   rebuildable indexes keep separate lifecycles; evidence and review state
   survive reopening.

Slices, in order (2026-11-05):

- **S1, model-free goal assessment (Eidetic).** `eidetic_search::goal`:
  candidate selection by goal-term overlap of a known label and source
  assessment by goal-term coverage, each choice kept in a `GoalRecord` that
  cites retained version, text hash, matched and missing terms, scalar
  selectors and the selection rule. Done when it is the ordinary no-model path
  for S2. Landed (see Progress).
- **S2, the Fleece adapter (Mere).** A retained-source provider and the S1
  selector and assessor plugged into `fleece::traversal::run_traversal`, with
  the request and byte limits the plan names and Fleece lacks (it bounds nodes,
  depth, fan-out and pending only). The report and `GoalRecord` travel
  together. Done when a traversal over supplied retained sources makes zero
  fetches, reports omissions and cites versions.
- **S3, the model path (ESP).** An ESP assessor that reranks or replaces S1's
  verdicts and records its model, settings and envelope beside the S1 record;
  the S1 path still runs when no model is present.
  Since 2026-11-06 (Mere cycle breaks D2) `eidetic-search` keeps only the
  `GoalEmbedder` trait; the ESP adapter `EspGoalEmbedder`,
  `recommended_match_similarity_milli` (220 for the pinned MiniLM), the
  calibration test and the `eidetic-recall` example live in ESP
  (`esp::embed::goal_model`, feature `goal-model`; `tests/goal_model_minilm.rs`;
  feature `recall-example`), and Eidetic no longer depends on `esp`.
- **S4, tag suggestions (Eidetic records, then the owning graph).** Portable
  suggestion, review and assertion-draft records in Eidetic; the owning
  application admits the draft as a personal assertion through its attributed
  funnel.
- **S5, the host.** A person-given goal in a native host, results and
  proposals through Alembic's workshop with byte-to-scalar selector
  conversion, and the headed receipt the done-clause asks for.
- **S6, native retained text (planned, D16, D17).** Mere's resident opens no
  retained page-text store in production (Findings, 2026-11-05); Turnstone's
  `trail_memory` already captures natively and qualified M1-M5. Promote its
  storage-agnostic core into Eidetic over a host-supplied `Backend`: browsing
  capture, the sealed capture writer, capture-source documents, the page
  corpus and recall minting. Turnstone keeps its armillary actor, M5 receipts
  and inspection. Natively, Pandect's reservoir supplies the store (store
  lifetimes stay with the store, distillery-extraction D19); Graphshell gets a
  native capture writer over the promoted core and a read-only, bounded
  resident-door request (`chirograph`) for the goal surface's page snapshot
  under the viewer's per-app graph scope. Done when Turnstone runs on the
  promoted core with its M5 checks intact, and graphshell-mere runs the goal
  surface over pages it captured natively, after a cold reopen, with sealed
  custody or a visible pause, and a headed receipt.

**Done when:** a real lexical or model provider produces query results over
retained visits and captured content, cites source versions and explains
traversal choices, on a goal given by a person, with the ordinary path usable
when no model is present; suggestions are queryable with their run and input
evidence, accepting one creates a personal assertion, and reject or regenerate
leaves personal tags unchanged, with CP3 evidence and review state surviving
restart; the headed receipt covers at least one native host and names its
source cohort. Review the evidence already recorded for the archived clauses
"a reusable Distillery surface streams a real run, cancels it and reopens its
record" (resident I5) and "a meaningful recall and latency comparison" (I10)
and close them here or restate them. A stub-provider pass alone does not qualify.

### P0. Owners and dependency capabilities

Inventory the read and write paths of Graphshell capture, Turnstone navigation,
portable import, engine capture and Distillery model work. Classify repeated
types by meaning before consolidating them; retain foreign transition tags
through deliberate mappings instead of assuming every enum is interchangeable.
Populate the capability ledger from locked dependency source and actual
consumers, covering the families the archived plan names: petgraph, slotmap and
Chartulary/Stemma; Muniment over redb, Fjall and IndexedDB; serde and codecs,
BLAKE3, UUID and URL canonicalization; Eidetic Bundle, manifests and schemas;
Knot composition, Redshank timed targets and graph tag statements; jsonschema;
Genet DOM, session and text contracts with Fleece; Burn, CubeCL/wgpu, tokenizers
and safetensors through ESP; and the Armillary, mesh, Fetch and Iroh adapters.
Start with the rows P4 touches, then complete the rest.

Feature review starts with Eidetic's defaults (`crates/eidetic-core/Cargo.toml`)
and ESP's optional persistence and model-session edge
(`https://github.com/merely-made/esp/blob/main/crates/esp/Cargo.toml`): which
consumers need signing and full JSON Schema validation. Separate normal, build
and dev cones, and test intended feature combinations without accidental
workspace feature unification.

**Done when:** every planned write and derived projection has a named owner;
the ledger identifies existing APIs, unused useful capabilities, duplicated or
bypassed behavior, feature costs and target limitations. Each proposed shuffle
has a forcing consumer and gate. Missing source or runtime evidence is recorded
as pending, not inferred. The portable-collection profile names its first
producers and receiving hosts, minimum supported formats and dependency and
disclosure rules; schema validation alone is not counted as a renderer or
domain interpreter.

### P1. Preserve encounters through intake

*Landed 2026-10-12 (`8c490e23`): portable source scope, parent states and
original-time fields in Eidetic; Chartulary's explicit-parent `admit_visit`;
Graphshell stores the Stemma snapshot and unresolved intake under the receiving
graph's identity. Qualified: a synthetic branching history, rapid revisits,
a late parent, profile ID reuse, outside-range and withheld parents, failed-batch
retry, idempotent re-import, cold reopen over Redb in separate processes, zero
destination fetches and unmoved live cursors. This qualifies one receiving writer
and synthetic custody.*

Open from that qualification:

- **Full input envelopes.** Retain, per visit, the source scope (browser product,
  registered profile instance, history generation), original visit ID and parent
  reference with its state (missing, source-reported root, outside range,
  policy-withheld), source timestamp at original precision, raw transition and
  qualifiers, adapter version, and conversion notices; conflicting facts for one
  source identity stay inspectable and never silently replace an admitted
  encounter. Capture-device context stays distinct from a source visit's known
  or unknown original device.
- **Live tab, window, frame and document correlation**, as separately admitted
  observations; ambiguous correlation is preserved, a subframe parent is
  containment context and not a referring visit.
- **Source replacement and reinstallation binding**: a re-installed extension or
  replaced profile binds to its prior scope by an explicit mapping, never by an
  import-run ID.
- **Concurrent independent writers** and real private browsing, which the first
  slice does not qualify.

**Done when:** fixtures for the open items above preserve a full envelope
for each of repeated visits, two branches from one parent, two profiles reusing
visit numbers, a parent arriving after its child and a parent outside the import
range; ambiguous tab correlation is retained, not guessed; a reinstalled source
rebinds by explicit mapping; two writers admit without losing or duplicating an
encounter; re-import and restart keep the same admitted identities without moving
a live cursor; existing stored records stay readable or take an explicit
supported migration; missing facts are not fabricated.

### P2. Admit imported and live history into the chosen mere

Use Eidetic intake to retain source material, digest, scope and conversion
notices. Pandect and the application session decide the destination mere and
record accepted graph and history changes through existing attributed funnels.
Durable facts, session attachment, navigation cursor and saved projection
preferences stay separate; counts and recent-page lists derive from admitted
encounters.

Open from the 2026-10-12 qualification:

- **Recall-trace source handles.** `history_event` still lowers an imported visit
  to a URL-based `TraceEvent` with a millisecond timestamp and no source handle
  (`crates/eidetic-core/src/import/history.rs:55-81`). The projection must cite
  the supporting encounters, and a relation over a pair of documents must keep
  the individual visits.
- **Sealed custody of the whole path.** The extension queue uses ordinary
  extension storage, and capture calls the unsealed access writer although a
  sealed writer exists (`mere/ports/graphshell/src/access.rs`). Sealing one
  payload does not qualify the other copies: staging, source evidence, encounter
  records, graph snapshots and indexes. A locked or unavailable destination
  visibly pauses capture or uses an explicitly supported bounded sealed inbox.

**Done when:** imported and live encounters join one queryable history in the
selected mere and reopen through Pandect. A second session sees the same durable
facts with its own view and cursor. Retry after failure is idempotent,
acknowledgements follow durable admission, and a destination switch cannot
attach a late result to another mere. Raw intake and notices stay inspectable
under the user's retention settings. Every derived edge and trace exposes its
supporting source handles. A private deployment run proves the entire path is
sealed or visibly paused, separate from synthetic unsealed fixtures.

### P3. Capture engine content and relationship evidence

Connect Inker's actual document, clip and capture capabilities to Fleece's
source and version observations. Reuse the existing annotation and selector
contracts; keep raw material distinct from normalized extraction; correlate
capture with its originating session and document version (see
`turnstone/design_docs/2026-08-28_page_capture_plan.md`). Retain separate
evidence for followed navigation, a link contained in a captured document,
clipping provenance and a model-proposed relation. An available link does not
establish the person noticed it; an unclicked link is not a negative preference.
An opaque engine reports its limitation.

Carried gate: **HTTP pooled-cancellation race.** The bounded crawler pool turns
canceled-request retries off (`mere/crates/system/fetch/src/crawler.rs:203`), so
there is no hidden pooled-request retry; the existing streaming checks do not
establish a deterministic pooled-cancellation race. Qualify that race with a
controlled negative case when the adapter can exercise pool cancellation, kept
distinct from general traversal tests.

Also open: the Knot and Redshank producer gates (CP1, CP2) and the export
preview; Fleece's `check_record` still refuses schema-bearing clip parts
(`mere/crates/fleece/src/portable_clip.rs:88`), so typed parts need an
explicitly qualified path before a structured export is carried.

**Done when:** a loaded document and a non-web or engine-generated source both
yield retained content and inspectable relationships through the same Fleece
seam. Reopening resolves the captured version and selectors; stale completion is
refused. Gathering loaded links produces zero destination fetches. Explicit
crawling respects configurable node, depth, fan-out, request and byte limits,
cancellation, omissions and source receipts. The HTTP adapter has a separately
recorded controlled cancellation-race gate. The selected runtime exporters
supply the collection profile's required material and retain exact source and
capture identity; a clip's export preview distinguishes selected content,
carried source evidence and external references; Knot and Redshank producer
gates apply CP1 and CP2, keep an unavailable recording distinct from a complete
portable note, and keep private backing outside the selection envelope.

### P5. Qualify adding browsing in a browser

Build on Graphshell's extension queue and browser-hosted mere. Provide the
destination mere, import range, exclusions and a preview of visits and
relationship evidence. Live remembering and explicit content capture have
separate, user-configurable controls. Partial import caused by source limits or
queue bounds is visible. Tab-opening context enriches visits only when observed;
historical imports cannot invent it. Candidate caps, saturated time partitions,
queue overflow and source retention limits report partial or unknown coverage;
a successful batch acknowledgement does not imply a complete range.

The 2026-10-12 simulations of the Chromium and Firefox APIs, the Rust wire
admission and the wasm32 compile do not stand in for the headed runs below.

**Done when:** headed Chrome and Firefox runs import a branching trail, record
live revisits and optionally keep loaded content. The extension lifecycle
(install, worker suspension, restart, reinstall) keeps its stable scope, and
the IndexedDB-backed mere reopens cold retaining visits and edges. Permission
refusal and disabled capture are handled, and the chosen mere's forget operation
has tested scope (browser deletion does not silently dictate mere deletion, and
remote erasure is not inferred). Browser persistence state, quota failure and
backup or export are visible. Ordinary capture starts no crawl. Each receipt
names its source, target, feature set and supported limits; other browsers need
their own adapter and evidence review.

### P6. Qualify storage, custody, retention and exchange

Make selective replication of a portable collection a forcing consumer,
following P2 and P3.

**Portable-collection gate:** a selected collection containing a note, a
document clip with a required image, and one recognized structured export moves
between native and browser-hosted meres. With the source apps and origin services
stopped and the receiver restarted, it still renders and inspects supported
content, resolves its parts and selectors, and shows preserved provenance and
relationships. An unselected item is omitted, an explicitly external relation is
retained, a missing required asset and an unsupported schema are exercised, and
a retry and local derivative keep their declared identities. Required bytes must
actually be present at the receiver before it reports a complete offline copy.
Assembly uses bounded, cycle-aware traversal and existing bundle resolution and
hash verification; `verify_required_members` checks direct members only
(`crates/eidetic-core/src/bundle.rs:144-174`), so qualification uses
`verify_bundle_closure` for the recursive dependency walk. A two-device receipt qualifies peer delivery separately; source
review, generic cards or blob transfer alone do not pass.

**Manifest v2 (2026-12-13, implementation in progress).** Mere's
document-checkpoints D5 below applies to all Eidetic manifest users. The
checkpoint is a consumer, not a private storage fork. Keep v1 IDs readable.

| Record | Invariant |
| --- | --- |
| Content | Verify cleartext digest and size independently of manifest identity. |
| Manifest v2 | Bind the versioned hash to content digest, schema reference, privacy class and stable custody scope. Two Moots with the same class are distinct. Exclude access times, locators, act metadata, seal epochs and randomness. |
| Physical copy | Resolve under the authorized scope and content digest. Distinguish clear from sealed, seal format, key epoch and concrete stored representation. Keep source locators, seal marker, stored hash and byte accounting with the copy. Replacing a seal must not rekey a historical root. |
| Act or evidence | Attribute retention, acquisition, derivation, time, causal parents and trigger to the relevant operation or evidence. Bind signatures to what was attested. Later trust, moderation and revocation remain separately attributable. Do not overwrite a shared manifest to record them. |

The existing [save path](../../../crates/eidetic-core/src/payload.rs)
derives both keys from cleartext. [Retained copies](../../../crates/eidetic-core/src/retention.rs)
already have owner-scoped slots and receipts, but their verifier requires
manifest ID equality with the content digest. Update version dispatch in
the generic store, sealed and remote resolution including fetch-cache writes,
typed reads, schema discovery, bundles, retained copies, capture preflight,
[acquisition checks](../../../crates/eidetic-core/src/capture/source_document/verify.rs),
indexes, export and reclamation. Preserve per-acquisition evidence for equal
content. A storage receipt does not replace the causal retention operation.

Compatibility: [the manifest reader](../../../crates/eidetic-core/src/manifest.rs)
dispatches before checking the ID. Absence always selects v1. The legacy
unscoped writer still emits v1: it does not know a stable persona or Moot ID.
Existing v1 schema references keep their content addresses. Migrate writers
through explicit custody rather than inferring a scope from an epoch or the
privacy class alone.

**Done when:** open v1 records (including absent version fields), old schema
references and nested bundles unchanged beside v2; preserve D24 fixtures.
Verify the ID and bytes under their own version rules. Reject unknown or
tampered identities rather than guessing by hash shape. Exercise equal bytes
across schemas, custodians, public and private disclosure, multiple acts,
and two key epochs. Verify one physical copy can serve compatible references
and survive release of one root. Check quota, restart, changed grants, lost
keys and interrupted rotation without misreporting availability. Rotation
policy and historical key retirement remain with the custody owner.

**Document checkpoint gate (2026-12-13, open):** receive Mere's D1–D22
(`mere/design_docs/mere_docs/implementation_strategy/2026-12-12_document_checkpoints_plan.md`, P3 and P4).
The root is an `eidetic.Bundle/v1` profile, not an opaque payload whose
references a generic walker cannot see. Keep the document-specific schema
in Mere. Share one bounded traversal for dependency checks, retention and
offline transfer. Distinguish optional omissions from inaccessible required
members. Repeated references to one asset are not a cycle.

Use the [scoped writer](../../../crates/eidetic-core/src/custody.rs) with
`Bundle` and the [authorized closure walk](../../../crates/eidetic-core/src/bundle/closure.rs)
for sealed roots and descendants. The older `save_bundle` and direct
`verify_required_members` remain available for legacy consumers.
Flush and protect all required bodies and manifests before the originating
operation names the root. Hold staging leases across stores through admission;
test crash, retry, collection, delayed fetch and restart on transactional and
non-transactional backends. A remote log entry alone proves only recording.

Test identical cleartext with two private provenances, two sealing contexts
and a disclosed copy. `payload.rs` derives identity from cleartext and
`manifest.rs` stores one manifest per ID. Deduplicate only compatible records;
isolate conflicting writes or refuse before mutation. Emit disclosure in a
separate outgoing store, rebuild its references and inspect the delivered
manifests as well as the bytes. Verify private metadata, ciphertext and
authorized reopen remain unchanged. Distinguish an observation with only
a digest from a retained root and from a replica awaiting a fetch. Include
selected interpretation outputs and their declared input dependencies in
offline verification and disclosure checks. A missing required input fails
the completeness claim.

**Capture and release (D9–D12).** Separate owner-local recovery state from
verified retention. Before normal on-save acknowledgement, the origin has
secured exact inputs and durable holds under a request ID. Include any
pinned replay dependencies and the effective evidence selection, not just
a cursor and current profile name. Reopen after process death and finish
without rereading mutable sources. Do not announce a root until verification
and causal admission succeed. Replaying a request does not double-charge.

Under configurable per-domain thinning, manual claims persist until explicit
release. Fold replicated releases by retention event ID. A physical copy is
reclaimable only when no protected dependency needs it. Account for working
bases, pending jobs, recorded inputs, other versions and consumers, and
historical key requirements. Cache eviction cannot discharge an origin hold.

**Done when:** a manual and automatic claim share a root; release the latter
twice, also while a peer is offline. Reopen the former on both devices.
Exercise a Save As descendant sharing content, changed profile after capture,
a crash before acknowledgement and after acknowledgement, and exhausted quota.
No pending request becomes a false success or loses its still-required bytes.

**Independent claims and quota (D18–D19, D21).** A stored-copy receipt is
not the roster of claims. Bind each claim to a person or authorized domain,
event and root. Validate releases against that claimant. Keep all dependent
parts and key holds reachable until every applicable claim and dependency
clears. Apply D21's configurable bands only to eligible automatic claims.
Protect the newest version and manual history. Test cross-owner refusal and
a release freeing zero bytes because a citation or second claimant survives.

Report actual post-thinning capacity, not an estimate from released roots.
An exhausted retention budget is distinct from a failed source write. Let
the owner report D18's partial outcome without announcing a kept version.
An independent manual Keep fails visibly rather than saving the source.

**Review, historical access and RDF (D13–D16, open).** Queue held proposals
in the person's replicated domain before [gate submission](../../../crates/servitor/src/gate.rs).
The gate returns commit or refusal. Do not count queueing as execution.
Retest authority, scope and expected revision on acceptance. Preserve
petitioner evidence separately from approving principal and signing key.
Reconcile retries and simultaneous peer decisions by proposal identity.
Pending review is excluded from checkpoint bundles and disclosure. Under D20,
use causal comparison rather than delivery order. Equal decisions converge;
concurrent opposites remain conflicted with both records and any application
receipt. Exercise interrupted acknowledgement, acceptance on two peers,
concurrent refusal and an authorized compensating change. A peer must not
reapply or erase a committed change during reconciliation.

Use current group keys for new material. Keep prior epochs needed for
continuing authorized access unless all dependent copies have been resealed
and verified. Apply [epoch hold reasons](../../../crates/stickleback/src/epoch_retention.rs)
for decryption reachability, authority reevaluation, pending causality and
offline recovery before retirement. Rotation alone does not require resealing
the entire archive. The present
[private-lane helper](../../../crates/eidetic-core/src/seal.rs) does not seal
`MootScoped` by itself. Require the appropriate group protection and current
authority for both content and revealing metadata. A new member needs an
explicit history grant; never hand over an entire old epoch for one version.
Prove selective historical access, denied siblings and crash-safe rotation
without changing D5 identities.

`custody::holds::held_seals` supplies the physical part of that check. It
reads pending stages, surviving independent claims and supplied external
roots in one transaction. It retains each distinct seal of held content,
even after a replacement is written, until the owner verifies and retires
the old physical copy. The owner supplies every member of externally held
closures, checks the other three obligations, and holds its writer guard
through retirement. A store inventory neither opens the bytes nor grants
access.

Store D16 context as a typed, versioned member. Mere owns RDF decoding,
attribution and equivalence checks. Do not use dictionary slots as portable
term IDs or confuse a storage hash with RDF canonicalization. Verify the
authorized receiver can recover exact context bytes and pass D16 after
transfer. Evidence never conveys permission to run a D15 directive.

**Knot/Redshank host gate:** a real shared host receives a Knot selection and a
Redshank text or voice note and reopens with both source apps stopped. Private
backing is retained where available and absent from selection-only sharing.
Voice-body bytes are present; missing recording bytes give an honest
playback-unavailable state. Explicit excerpt export is exercised separately.
Verify selector units, unknown-schema retention, two tag concepts with equal
labels but different owners, exact asserter provenance, and acceptance of an
engine tag suggestion. Queue one supported edit while its owner is absent;
reconnect shows review, re-resolves the source and refuses stale or denied
requests. A current reviewed edit has an owner-issued durable outcome, with
retry and deduplication qualified apart from message acceptance.

**`Backend::transact` checkpoint.** Muniment's Redb, directory and IndexedDB
backends implement `transact`; Fjall inherits the default `NotTransactional`
refusal and ZIP refuses explicitly (see Findings). Decide, before consumer
adoption of any additional adapter, whether adoption requires `transact` or the
default is acceptable for that backend. Browser storage availability alone does
not settle it. The archived-plan-tails checkpoint is at
`mere/design_docs/archive_docs/2026-10-28/2026-07-03_archived_plan_tails_plan.md`.

**Deletion and reference semantics.** Define how encounters, captures, schemas,
model and corpus references, tombstones and derived indexes participate in
retention. Preserve named checkpoints for deletion and shared-reference
semantics before implementation. Reuse current signature, schema and transport
admission for exchange; disclose unfamiliar payloads without claiming to
interpret them. Community recall starts from admitted source records and local
reminting. The former `EngramDirectory` proposal needs a concrete large-corpus
consumer and a fresh comparison before returning as a dependency.

Storage comparisons of native and browser backends use equivalent durability
requirements; the June OPFS-versus-Fjall numbers used different flush behavior
and cannot select a backend. An additional OPFS adapter or packed layout needs a
demonstrated unmet workload and belongs below Eidetic. Requesting persistent
browser storage can be refused.

**Done when:** real backend close/reopen and failure fixtures preserve atomic
admission; quota and persistence refusal have supported outcomes; collection
cannot remove material still required by an admitted retained reference under
the selected policy; a supported export and import round trip retains encounter
identity and evidence; for any peer consumer, existing admission rejects altered
or unadmitted input and preserves supported foreign fields; backend and format
migrations include recovery and measured gates, owned jointly with their
existing migration plans; remote erasure is not inferred from local forgetting;
and the three gates above and the `transact` decision are recorded.

## Order

P4's remainder is the next milestone (D2). Populate the P0 ledger rows it
touches first. Then the original dependency order holds: P1, then P2 with the
bounded visit-preservation slice, with P3 able to follow the identity and
admission contract; P5 first qualifies metadata intake after P2, then content
capture after P3. P6's storage and custody review accompanies every durable
change; new backends and federated consumers wait for a demonstrated need; the
selected-copy gate follows P2 and P3. This core portability result does not
depend on the inference or community-search slices.

## Open questions

The archived plan's six decisions still to make, with where each stands. None is
decided here.

1. **Portable encounter envelope and its mapping to native Stemma identity**;
   supported old records and handling of malformed or contradictory parent
   facts. The source scope, parent states and `admit_visit` seam exist; the
   full envelope, old-record migration and contradictory-parent handling are
   P1's open items.
2. **Session and domain scope of imported and live encounters**, destination
   selection and configurable retention defaults. Engine website storage stays
   under the native session-store plan
   (`mere/design_docs/archive_docs/2026-10-28/2026-06-23_native_session_store_plan.md`,
   archived with no live cut).
3. **The first engine pair, the embedding-envelope consumer and the Distillery
   inference host**, including device injection and browser executor support.
   The host is ruled (2026-10-15): djinn's resident, with recall over retained
   material as its forcing consumer
   (`mere/design_docs/archive_docs/2026-10-28/2026-10-15_resident_inference_and_recall_plan.md`;
   live cut `2026-10-28_resident_inference_plan.md`), and the envelope consumer
   has qualified (I10). The engine pair and the browser executor remain open.
4. **Deletion and reference semantics, any demonstrated backend gap,
   accepted-schema discovery and the first exchange consumer.** Named
   checkpoints (P6); the plan chooses no universal database or automatic
   sharing policy. Manifest v2 identity is settled by Mere D5 above;
   D11 and D18–D21 settle thinning, independent claims and native-save quota
   behavior for documents. Physical reclamation and quota accounting still
   need qualification with competing claimants.
5. **The first portable-content profile**, supported receiver formats and
   operations, required dependency rules and preservation of collection
   relationships. A selected snapshot and an ongoing synchronized collection
   have separate gates. Knot and Redshank supply the first pair; exact wire
   fields and capability promises remain draft choices; CP1 to CP4 have settled
   their named policies (`mere/design_docs/2026-08-12_family_composition_thesis_brief.md`,
   "Clip policy rulings").
6. **Source-tag copying onto derivatives**, rights and revocation, deletion and
   reference consequences, and measured backing and queue budgets. The safe
   draft preserves source tags as related facts and creates new clip
   assertions only through an attributable action.

## Decisions

- **D1, cut the plan, draft first (2026-11-01):** Mark: "Cut it, draft first".
  The 1,956-line `2026-10-11_eidetic_development_plan.md` is archived whole at
  `design_docs/archive_docs/2026-11-01/` with a Superseded header and its stale
  statements corrected, and this plan carries every open item. The cut is staged
  for review, not committed.

  Links: area docs · plans memory_gates · summary The development plan is cut into this plan and archived whole; the cut is a draft for review.

- **D2, P4's remainder is next (2026-11-01):** Mark: "P4 remainder". After the
  completed P4a (M1-M5), the next milestone is P4's remainder: the goal/query
  consumer over Fleece and ESP, plus tag suggestions. This supersedes the
  archived plan's 2026-10-26 priority line, "P4a is the next milestone".

  Links: area recall · draws on eidetic_development D1 · plans P4 · summary The next milestone is P4's remainder: the goal/query consumer over Fleece and ESP, and tag suggestions.

- **D3, run outputs leave the repository (2026-11-01):** Mark: "Move out of the repo".
  The M1-M5 run outputs tracked under `design_docs/archive_docs/2026-10-29/` and
  `2026-10-30/` (2,773 files, 192,628,541 bytes) are copied to
  `Code/testing/eidetic/` with their relative layout and removed from the
  tree. The receipts file stays in the repository, with its links into those
  folders turned into path cites (`Code/testing/eidetic/...`) and its recorded
  hashes and index entries unchanged.

  Links: area docs · plans memory_gates · summary The M1-M5 run outputs live under Code/testing/eidetic/; the repository keeps the receipts file.

- **D4, the M5 harness follows the outputs (2026-11-01):** Mark: "Move it too".
  The frozen M5 harness bundle (48 files of Python, shell, fixtures and its
  source manifest), which the archived plan had kept in the repository, moves to
  `Code/testing/eidetic/2026-10-30/model-free-m5/harness/`; the copy was compared byte for byte (48 identical) before removal.

  Links: area docs · draws on memory_gates D3 · plans memory_gates · summary The frozen M5 harness lives with the run outputs under Code/testing/eidetic/.

- **D5, P4 continues with S2 and the tag draft's admission (2026-11-05):**
  Mark: "S2 plus tag draft admission". After S1 and S4's Eidetic half, build
  the Fleece adapter (S2) and admit `PersonalTagAssertionDraftV1` as a personal
  assertion in Mere's graph (S4's Mere half).

  Links: area recall · draws on memory_gates D2 · plans P4 · summary P4 continues with the Fleece adapter and admission of accepted tag suggestions into the owning graph.

- **D6, browser followers queue edits (2026-11-05):** Mark: "Followers queue
  edits". A Graphshell follower holds `IndexedDbBackend::read_only()` and hands
  its edits to the lock-holding writer instead of writing; the writer admits
  them. Answers the posture brief's decision 2.

  Links: area storage · plans P1 P5 · summary Browser followers read through the read-only handle and queue edits for the writer to admit.

- **D7, the writer lock stays in Graphshell (2026-11-05):** Mark: "Graphshell
  only (as now)". Muniment supplies the read-only handle and no lock helper.
  Answers the posture brief's decision 1.

  Links: area storage · plans P5 · summary The browser writer lock and its page protocol stay host-side in Graphshell.

- **D8, migrate native redb to file format v3 (2026-11-05):** Mark: "Migrate
  native redb". Native databases move to redb's v3 format through redb 2.6's
  `Database::upgrade()`, independent of OPFS: first a Muniment release that
  upgrades on open and creates v3, then, once consumers have opened their
  files with it, the crate bump past 2.x. Answers the posture brief's
  decision 7; OPFS adoption stays behind its gate.

  Links: area storage · plans P6 · summary Native redb databases migrate to file format v3 via upgrade-on-open before the crate moves past 2.x.

  *Replaced by D25 (2026-12-08): `b793dd1` (2026-11-13) moved muniment to
  redb 4, removed the upgrade-on-open path and refuses a redb 2 file.*

- **D9, the Mere half rides the p2mere 0.9 repin (2026-11-05):** Mark: "Ride
  the 0.9 repin". Eidetic main reached p2mere 0.9 (`4aaa64d`) while the family
  still builds on 0.8, so no Eidetic rev with this round's APIs builds in the
  family yet. The Mere work waits as `agent/*` branches and merges once the
  release-log lane's 0.9 repin lands; no separate Eidetic repin runs.

  Links: area dependencies · draws on memory_gates D5 D6 · plans P4 P5 · summary This round's Mere work merges after the family's p2mere 0.9 repin instead of a separate Eidetic repin.

- **D10, S5's host is Graphshell native (2026-11-05):** Mark: "Graphshell
  native". The goal surface and its headed receipt are built in Mere's native
  Graphshell viewer over its retained captures, which already builds on this
  round's Eidetic; Turnstone and the resident host are not used for S5.

  Links: area recall · draws on memory_gates D5 · plans P4 · summary P4's goal surface and headed receipt are built in Graphshell's native viewer.

- **D11, proposals wait for Alembic's move (2026-11-05):** Mark: "Wait for the
  move". S5 shows cited results and traversal explanations; routing proposals
  through Alembic's workshop follows its move from Mere to Distillery.

  Links: area recall · plans P4 · summary Goal-run proposals route through Alembic's workshop only after it moves to Distillery.

- **D12, fetch the pinned MiniLM for S3 (2026-11-05):** Mark: "Yes, download
  it". The pinned all-MiniLM-L6-v2 artifacts live at
  `Code/testing/eidetic/models/all-MiniLM-L6-v2` (sha256 matches
  `MINILM_ARTIFACTS`), for S3's real-model run and threshold calibration.

  Links: area recall · plans P4 · summary S3 runs on the pinned MiniLM artifacts kept outside the repository.

- **D13, the goal surface moves into graphshell-mere (2026-11-05):** Mark:
  "Idk, 2, but i feel like we're gonna revisit these boundaries later anyway".
  P4's native host is the ordinary `graphshell-mere` viewer, through the
  lightest retained-text read over the resident door; the boundary is expected
  to be revisited, so no general retained-content API is built for it.

  Links: area recall · amends memory_gates D10 · plans P4 · summary The goal surface moves into graphshell-mere through a minimal resident-door read of retained text.

- **D14, close P4's remaining gaps (2026-11-05):** Mark chose all four: S1
  polish (stop words, one snippet per passage), a run over real retained
  content, the model path in the surface, and tag suggestions that survive a
  restart.

  Links: area recall · plans P4 · summary P4's remaining gaps are S1 polish, a real-content run, the model path in the surface and durable tag suggestions.

- **D15, the real-content goal run uses the browser mere (2026-11-05):**
  Mark: "Use the browser mere". Real retained captures land in Graphshell's
  extension IndexedDB, so the real-content goal surface and receipt are taken
  there; the native receipt stays on its fixture.

  Links: area recall · amends memory_gates D13 · plans P4 P5 · summary The real-content goal run is taken in Graphshell's browser mere over its IndexedDB captures.

- **D16, native retained text: plan now, build after (2026-11-05):** Mark:
  "Plan it now, build after". The native equivalent (S6) is planned here and
  built after the browser-mere goal surface lands.

  Links: area recall · plans P2 P3 P4 · summary Native retained text in Mere is planned as S6 and built after the browser goal surface.

- **D17, promote Turnstone's capture core into Eidetic (2026-11-05):** Mark
  asked "Why wouldn't we promote turnstone's to the stack?", then chose "Yes:
  core to Eidetic". S6 promotes `trail_memory`'s storage-agnostic capture core
  into Eidetic instead of writing a second native writer in Mere.

  Links: area recall · amends memory_gates D16 · plans S6 P2 P3 · summary Native retained text comes from Turnstone's capture core promoted into Eidetic.

- **D18, real captures come later (2026-11-05):** Mark: "None yet". There are
  no real Graphshell captures to run against; the browser-mere goal surface is
  built and proven on a fixture profile, then Mark installs the build and
  browses, and the real-content receipt is taken after that.

  Links: area recall · draws on memory_gates D15 · plans P4 P5 · summary The real-content goal receipt waits until Mark has browsed with the new extension build.

- **D19, page text on both sides, in parallel (2026-11-06):** Mark: "Both, in
  parallel". S6's promotion of Turnstone's capture core and the browser
  extension's optional "keep page text" control proceed together; both write
  Eidetic's existing `PageTextStore`/`ResourceCaptureStore` records so the two
  writers share one format.

  Links: area recall · draws on memory_gates D17 · plans S6 P5 · summary Native capture promotion and browser keep-content proceed in parallel over one page-text format.

- **D20, native capture keeps an explicit fetch (2026-11-06):** Mark: "Keep
  explicit fetch". graphshell-mere has no engine capture of loaded pages, so
  the native writer fetches the one address a person types, on their action,
  reduces it to visible text, keeps it, and records the fetch; no links are
  followed.

  Links: area recall · plans S6 P3 · summary Native page text comes from an explicit, recorded one-page fetch with no link following.

- **D21, retained text is sealed before landing (2026-11-06):** Mark: "Wire
  sealing now", then "Custodian payload (Recommended)", "Shared retained
  lane" and "Acceptable for now". `retained.redb` values are sealed through
  djinn's custodian (`ResidentCustody::payload`), so keys stay with the
  custodian and a locked vault visibly pauses writes; one retained-text lane
  is shared by Graphshell and Turnstone; hashed page-text keys stay visible, a
  recorded limit.

  Links: area custody · plans S6 P2 · summary Native retained text is sealed per value through the custodian in a lane shared by Graphshell and Turnstone, with hashed keys visible.

- **D22, rewrite Murm and gemot history (2026-11-06):** Mark: "Rewrite both".
  Build output committed by mistake (Murm `e58031d`, gemot `bd17bb7`) was
  filtered out of history and both mains force-pushed (Murm `ce85204c2`, gemot
  `bea700941`), with every family pin remapped to the rewritten SHAs.

  Links: area dependencies · summary Murm and gemot history were rewritten to drop committed build output, and family pins remapped.

- **D23, keep 220; fix the calibration test (2026-11-06):** Mark: "Keep 220, fix
  test". `MINILM_L6_V2_MATCH_SIMILARITY_MILLI` stays 220 (the drift findings,
  Findings 2026-11-06, and Progress). The ESP test
  `calibrate_match_similarity` (`distillery/crates/esp/tests/goal_model_minilm.rs`,
  Distillery `4e53e7d`) now asserts that the constant's `Or` F1 is within 0.01
  of the sweep's best (compared in thousandths: the unrounded gap is 0.0101) and
  that it lies inside the margin window (`MARGIN_MILLI` 75 from the highest
  unrelated and lowest paraphrase score; 211 to 224 today), instead of equalling
  the sweep's middle pick. Each run prints its identity: stop list
  `eidetic.stop-words/en-v1`, S1 operation `eidetic.goal-assessment/v2`,
  chunker `eidetic.goal-chunk/v1/chars=1000/overlap=100/max=16`, corpus sha256,
  the three model-file sha256 values and the space name. With the MiniLM files and
  `--include-ignored` both ESP model tests pass (2 passed, 160 s).

  Links: area recall · plans P4 · summary The MiniLM threshold stays 220; the calibration test now checks F1 within 0.01 of the best and the margin window, and prints the stop-list id and calibration identity.

- **D24, freeze the tooling stamp on seeds and browsing segments (2026-11-15):**
  Mark chose "Freeze stamp to a const" over neutral `/v1` stamps, a
  test that ignores `tooling`, and regenerating the goldens each release.
  Bumping `eidetic` to 0.0.4 failed two `capture_golden` tests (7 of 7 pass
  unbumped) because `provenance.tooling` followed `CARGO_PKG_VERSION` at five
  sites in `eidetic-core`. Ids never moved (a schema id is the hash of its
  payload; the failing `manifest:41f9...` key is present in both runs), but
  eight golden manifest values hold `eidetic/0.0.3` or
  `eidetic-browsing/0.0.3`, and the fixtures README rules out regenerating.
  Two consts in `schema.rs` now hold those strings (`SEED_TOOLING`,
  `BROWSING_TOOLING`), so 0.0.3 stores rewrite byte-identically, no store ends
  up mixed, and a bump never touches stored bytes. The stamp no longer says
  which release wrote a record; nothing reads `tooling`. `eidetic-search`
  (`spec.rs:86`, `:173`) still stamps its own workspace version and was not
  part of the ruling.

  Links: area recall · draws on memory_gates D17 · plans S6 · summary The tooling stamp on schema seeds and browsing segments is frozen at the 0.0.3 strings so version bumps leave stored manifest bytes unchanged.

- **D25, redb 4 with no migration; a redb 2 file is refused (2026-11-13,
  recorded 2026-12-08):** Mark: "No migration, new format only". Muniment's
  redb backend moved from redb 2 to 4 in `b793dd1`. `RedbBackend::open`
  creates and reads file format v3, which muniment has written since D8's
  phase 1, so existing stores open unchanged; a file in redb 2's format is
  refused with `StoreError::Unsupported` (`crates/muniment/src/redb_backend.rs`).
  The upgrade module, `RedbOpenOutcome`, `open_reporting` and `open_outcome`
  were removed; no consumer used them. Replaces D8.

  Links: area storage · replaces memory_gates D8 · plans P6 · summary Muniment is on redb 4 and refuses a redb 2 file instead of migrating it.

- **D26, explicit scoped manifest v2 and v1 compatibility (2026-12-13):**
  Mark: “Keep the old API readable, use an explicit versioned custody record
  and canonical CBOR identity for scoped writes (Recommended). Reject
  mismatched identity and scope.” Applies Mere document-checkpoints D5 and
  records its D25 transition ruling here.
  V1 schema references stay readable; an unscoped call does not imply a
  stable custodian. The v2 JSON manifest uses the reserved
  `_eidetic_custody` record to preserve the existing `BlobManifest` API shape.
  Its identity is BLAKE3 over the canonical CBOR array
  `["eidetic.manifest", 2, content digest, schema reference, privacy, scope]`.
  Digests use the family tagged text hash form, privacy names are kebab-case,
  and scopes use `persona/<hex>`, `moot/<hex>` or `public`. A physical
  copy binds the scope again when sealing and may change without a new root.

  Links: area storage · plans P6 · summary Explicit scoped v2 writes bind canonical identity and reject custody mismatches without breaking v1 reads.

## Findings

- 2026-12-13, P6: A scoped v2 save separates the logical JSON record from
  `PhysicalCopy` bindings keyed by scope, privacy, content digest, seal
  epoch/format and stored hash. The body seals a scope-bound frame; the reader
  verifies the body and its independent plaintext identity. Advisory public
  fetch locators are separate from immutable manifests. V2 slots use slash
  paths and filesystem-safe digest segments: Directory rejects the colon in
  the v1 key, which remains readable on stores that can address it. Required bundle
  traversal checks grants before opening bodies, deduplicates repeated
  references and rejects excessive depth, references or logical bytes.
  The local transactional hold ledger separates stages, causal claims and
  releases, and checks real per-scope stored bytes. Authoritative release,
  historical grant policy and disclosure selection remain with the owner.

Verified 2026-11-01 against the current tree unless marked otherwise.

- The embedding envelope exists: `EmbeddingEnvelopeV1` at
  `crates/eidetic-core/src/models/embedding.rs:113`, `ensure_compatible` at `:126`;
  ESP's `compatibility_space()` at `distillery/crates/esp/src/embed/provider.rs:75,117,156`.
- Stemma keeps entries, visits and owners as distinct arena keys
  (`crates/chartulary/src/stemma/mod.rs:60-62`). `visit_entry` takes the
  owner's current visit as parent and moves the cursor
  (`crates/chartulary/src/stemma/mutations.rs:99-125`); `admit_visit` admits a
  historical occurrence with an explicit parent and leaves live cursors alone
  (`mutations.rs:163`).
- `ImportedHistoryVisitItem` carries `source_scope`, `parent` and
  `visited_at_unix_micros` (`crates/eidetic-core/src/import/mod.rs:136-156`), but
  `history_event` still produces a URL-based `TraceEvent` with no source handle
  (`crates/eidetic-core/src/import/history.rs:55-81`).
- `verify_required_members` checks direct required members and does not walk a
  recursive dependency set (`crates/eidetic-core/src/bundle.rs:144-174`).
  `BlobManifest` records integrity, schema, source, provenance, privacy and trust
  metadata (`crates/eidetic-core/src/manifest.rs:75`).
- Muniment transactions: Redb `crates/muniment/src/redb_backend.rs:150`, directory
  `directory_backend.rs:906`, IndexedDB `indexeddb_backend.rs:261` (feature
  `indexeddb`, `crates/muniment/Cargo.toml:111`). The trait default refuses with
  `StoreError::NotTransactional` (`backend.rs:139-146`), which Fjall inherits
  (`fjall_backend.rs` has no override); ZIP refuses explicitly
  (`zip_backend.rs:299-301`). An IndexedDB implementation or a browser compile
  pass is not a headed durability or quota receipt.
- Lexical recall is an in-tree weighted BM25 (`crates/eidetic-search/src/lib.rs:20`,
  `bm25.rs`); no manifest in the workspace depends on Tantivy.
- Structured records live in `crates/eidetic-core/src/records/` and
  `crates/eidetic-search/src/records/`; comparison and query in
  `crates/eidetic-search/src/{compare,query,recall}.rs`. The archived plan's
  file-ownership table is a 2026-10-26 proposal, not this layout.
- Fleece's portable-clip check refuses schema-bearing parts
  (`mere/crates/fleece/src/portable_clip.rs:88`).
- Community collections retain causal membership over signed contribution
  references (`gemot/crates/gemot/src/moot/records/collection.rs:18-34`); that
  authority is distinct from an arbitrary private collection's selection and
  admission.
- Alembic source selectors use UTF-8 byte offsets; Eidetic passage selectors use
  Unicode scalar offsets (archived plan, M2 findings, 2026-10-29).
- Turnstone's `semantic_challenge_20261026` records 8/15 semantic passes against
  15/15 structural passes, over synthetic PageText sources; neither that failure
  nor the four-case success is a verdict on all models. `SemanticReview::Unreviewed`
  stays for existing model judgments (archived plan, M1 findings, 2026-10-26).
- 2026-11-01: the dead citation `Code/output/graphshell-components/validation-resumed/`
  in the archived plan's 2026-10-26 Progress entry no longer exists in the
  workspace; it stays there as history.
- 2026-11-05: browser writers are Graphshell extension pages only; the MV3
  service worker queues in `chrome.storage.local` and opens no IndexedDB. A
  host Web Lock (`mere/ports/graphshell/web/extension-profile.js:27`,
  `claimWriter`) already makes one page the writer and the rest followers;
  followers do not yet hold `IndexedDbBackend::read_only()`. See
  `../research/2026-11-05_browser_storage_posture_brief.md`.
- 2026-11-05: `IndexedDbBackend::list`/`scan` narrow `getAllKeys` with an
  `IDBKeyRange` when a bound is made of characters below U+D800, where UTF-16
  and code-point order agree (`crates/muniment/src/key_range.rs`); otherwise
  they enumerate every key. Results are post-filtered in Rust either way.
  `transact` still snapshots the whole store per call.
- 2026-11-05: in production, neither Mere's resident nor graphshell-mere
  opens a `PageTextStore` or `ResourceCaptureStore`; the opens are the goal
  surface fixture and proof host, `capture_resources.rs` tests and
  `mere-resident` tests that lend a `PageTextCorpus`. The resident door
  (`chirograph` `CarrierRequestBody`) has no data-returning read for retained
  text; `IntentResult` carries no payload. Turnstone's `trail_memory` writes
  both stores natively over Fjall.
- 2026-11-05, S6 inventory of Turnstone `src/trail_memory/` (about 14.5k
  lines): about 3.6k lines of stack core (1.7k clean: `sealed_capture`,
  `sealed_records`, `capture_source_document_in`, `verify_source_document`,
  `preflight_source_artifact`, `recall_index_mint`, `page_corpus`; 1.9k
  entangled with Turnstone types: `saved_sources`, the `*_receipts` and
  `emit_*_recovery` files) plus about 3.6k of tests that move with it; about
  5.7k Turnstone-specific (worker, `record_actor`, `open_memory`, M5
  inspection and inventory, inference owners, `structured_bounded_store`).
  No `Backend::transact` use: it relies on ordered apply, idempotent writes
  and receipt-then-recover. Seams: `muniment::Backend`, Eidetic's existing
  `PayloadSealer` (`crates/eidetic-core/src/seal.rs:93`, so no Dramatis
  dependency), a clock trait, Eidetic-owned neutral request and document
  types, and a capture error over `StoreError`. Thin wrappers (`page_corpus`,
  `keep_page_text`, `navigation`) collapse into `eidetic::browsing` rather
  than being copied. Risks: stored bytes (sealed markers, receipt envelopes,
  key layouts) must stay readable, so freeze golden fixtures from a real
  session first; it is proven only on Fjall, so the fault-at-each-write suite
  runs on the reservoir too; and two writers for the same keys if it is not
  reconciled with `BrowsingMemory`/`PageTextStore`. Turnstone repins from
  Eidetic `1fcdb359` after the landing.
- 2026-11-05: Fleece's `run_traversal` bounds nodes, depth, fan-out and
  pending candidates (`mere/crates/fleece/src/traversal.rs:41-49`); it has no
  request or byte limit and its `GoalDecision` carries no explanation, which
  S1's `GoalRecord` supplies.
- 2026-11-05: redb 2.6.3 creates v2 files by default
  (`Builder::create_with_file_format_v3`, `db.rs:1149`); `Database::upgrade`
  (`db.rs:459`) rewrites the commit headers in place with no documented crash
  atomicity; the format has no public reader, so Muniment reads the primary
  commit slot's version byte (`header.rs:44-76`). redb 2.6.3 panics instead of
  erring on some damaged files at open (`page_manager.rs:243`,
  `region.rs:333`); Muniment catches that as corruption. Every consumer in the
  family opens Muniment's redb files through `RedbBackend`; gemot declares an
  unused `redb = "2"` (`crates/gemot/Cargo.toml:49`) that phase 2 must drop.
- 2026-11-01: the archived plan's browser-intake source findings (latest-only
  visit selection, same-URL window dropping, Firefox exporter precision, transition
  vocabulary) were repair targets of `8c490e23` and are not carried; only the
  recall-trace and custody gaps above are confirmed open.

- 2026-11-06, the MiniLM threshold drift (Mark: "Investigate first"; nothing changed):
  - **Commit.** 220 was set by `067e295` (2026-11-05, "Add MiniLM goal-model
    calibration test, frozen corpus and recommended threshold") and justified
    by that commit's own sweep and the Progress entry for it: best F1 0.800 on
    the flat plateau 140 to 290, middle chosen. The sweep stopped agreeing at
    `8960601` (2026-11-05 21:59, "goal: drop stop words from goal terms and
    merge matches into passages"). Re-run on the model files at
    `Code/testing/eidetic/models/all-MiniLM-L6-v2`: `067e295` and its child
    `acc9ade` choose 220 (plateau 140 to 290, F1 0.800); `8960601` chooses 290
    (best F1 0.810 at 280 and 290) and the test fails; the drift is unchanged on
    Eidetic main and in ESP. The corpus file has no commit after `067e295` and
    the scorer is untouched. Separating the two halves of `8960601`: the same
    commit with `ignore_stop_words = false` (scratch edit, not committed)
    reproduces `acc9ade`'s 56 rows exactly and chooses 220, so the stop list
    alone moves it; the passages change cannot (it touches no verdict).
  - **Mechanism.** Similarities did not move: the embedder takes the raw goal
    text, not its terms, and every one of the 56 `sim` values is identical
    before and after (distributions: lexical 698 to 893, paraphrase 299 to
    536, near-miss 195 to 716, unrelated -55 to 136). Only S1 changed. Stop
    words were goal terms, so near-misses that share only function words
    ("the", "my", "while", "on") with the goal reached `s1_match` through
    coverage; without them S1 coverage changed on 39 of the 56 pairs (most
    paraphrases fall to 0), S1 fires on 12 rather than 15 of the 24 irrelevant
    sources, and still on 16 of 32 relevant ones. Three near-misses stopped being S1
    matches: g01-f (sim 275), g01-e (336) and g02-f (407). Under `Or` an S1
    false positive is a false positive at every threshold; a model-only one
    disappears above its similarity. The sole one the sweep can see is g01-f
    at 275: the others sit above the paraphrases' floor (299), where raising the
    threshold loses recall. So 280 and 290 now drop one false positive that 140
    to 270 keep. Before the change nothing the model could do shed any.
  - **Numbers** (calibration corpus, 32 relevant, 24 irrelevant, `Or`):
    at 220: 32 tp, 16 fp, 0 fn, precision 0.667, recall 1.000, F1 0.800; at
    290: 32 tp, 15 fp, 0 fn, precision 0.681, recall 1.000, F1 0.810; 300
    already loses the 299 paraphrase (recall 0.969). The generic 500: 18 tp,
    12 fp, recall 0.562, F1 0.581 (0.554 before the change). The two thresholds
    differ by one pair, g01-f, in a corpus of 56 hand-made pairs.
  - **Margin.** 290 sits 9 below the lowest paraphrase (299). The test's own
    `MARGIN_MILLI` rule (75 to the nearest labelled score on each side) allows
    only 211 to 224 (unrelated max 136, paraphrase min 299), and 220 is inside
    it. The "middle of the tied thresholds" pick landed on 290 because the tie
    set shrank to two points, not because 290 separates better.
  - **Consequence.** Goal surface: the model-path receipt
    (`Code/testing/eidetic/goal_model_20261106/wide/qualification.json`, goal
    "preserve my sourdough while I am on holiday") scores its five pages 153,
    425, 311, 191 and 130; the matches (425 and 311) are the same at 220 and at
    290, since nothing falls between 220 and 290. The lexical S1 to S5 receipts
    never used the model. Where they could differ: a source scoring 220 to 289
    is a match at 220 only, which is how g01-f (275) behaves, and that is a
    near-miss, so 290 would show fewer such near-miss matches and sit
    9 under the paraphrase floor, where an unseen paraphrase scoring 280 would
    be lost.
  - **Recommendation.** Keep 220; do not recalibrate to 290. The F1 gain is one
    near-miss on a synthetic 56-pair corpus; the cost is the margin the test
    itself demands. Fix the test, not the constant: replace the "max F1, middle
    of ties" assertion with "F1 within 0.01 of the best and inside the margin
    window" (211 to 224 today), so S1 preprocessing changes that only move
    S1's side of the sweep cannot fail it. A per-preprocessing threshold is
    not needed now: similarities are independent of S1, and a threshold keyed to
    the stop-list id would be churn for a one-pair effect. If the embedder's
    input, the chunker or the corpus changes, recalibrate; record the stop-list
    id (`eidetic.stop-words/en-v1`) beside the calibration run so a later S1
    change names itself. Recalibrate on real retained sources before
    relying on it (as the 2026-11-05 entry says). Any code change is Mark's
    call; this entry changed none.

## Progress

- 2026-12-13, P6: Mere's Pandect disclosure tests and
  `examples/checkpoint_browser.py` moved a selected public note, nested
  document clip, required SVG, passage selector and named-graph N-Quads
  from native storage to a new Chrome profile. With the outgoing route
  disabled, a second process reopened the collection from IndexedDB,
  rendered the note and image, targeted the passage and checked attribution
  and the external link. Its re-export matched the original rows and reopened
  in a new native directory. Native controls include schema and grant refusal,
  missing and damaged assets, traversal budgets, unselected data, a new
  derivative identity, unchanged private seals and replay. Six bundle tests
  passed here, including recursive re-entry at an active ancestor. That
  control enters the walk directly: a valid self-referencing content address
  cannot simply be authored as a fixture. See Mere's document-checkpoints
  plan, P4 and Progress, for the commands. Pandect also passed 32 cuts
  around public replica writes and 28 around private replica resealing and
  retirement. Every visible public root verified; at least one full epoch
  remained readable after every private cut.
- 2026-12-13, P6 peer delivery passed separately. A Windows sender sent
  the browser-returned selection directly over LAN-only Murm. A Fedora
  receiver verified the nested collection and acknowledged it. With both
  participants stopped, a new process on Fedora reopened the retained root
  offline. See Graphshell's engine binding plan E6 for the controller,
  the acknowledgement timeout on the first attempt and its correction.
  This uses a test protocol for public disclosure, not the private sync log.

- 2026-12-13: P6's scoped manifest, recursive closure and local hold
  ledger implemented and exercised natively, including the persisted v1
  capture fixtures. A restarted Directory recipient opens the specifically
  granted old root with a new seal epoch while its sibling stays absent.
  This earlier storage check alone did not qualify collection transfer,
  host adoption or historical key retirement.

- 2026-11-01: cut from the Eidetic development plan (D1). The archived copy
  carries a Superseded header, marks the embedding envelope, the P4 first
  done-clause and the M4 storage extension as landed, annotates the 2026-10-26
  priority line as superseded by D2, and repoints its links to the extracted
  crates into this repository and to the `esp` and `gemot` repositories. The
  M1-M5 run outputs moved to `Code/testing/eidetic/` (D3). Draft, unreviewed.
- 2026-11-05: P4 S1 landed: `crates/eidetic-search/src/goal.rs`, ten focused
  tests, wasm32 check. P6 storage: IndexedDB `list`/`scan` key ranges
  (`d2ebdf3`, bound arithmetic tested natively; no browser run) and crate docs
  corrected to say IndexedDB is the shipped browser backend and OPFS is not
  (`496ad9d`). P4 S4's Eidetic half landed (`c96092d`):
  `records::suggestions` holds `TagSuggestionV1` (id = BLAKE3 over the whole
  record, so a regeneration is a new suggestion), the append-only
  `TagSuggestionReviewV1` (latest review wins; a later reject does not
  retract an accepted draft), `PersonalTagAssertionDraftV1` citing the
  suggestion, `KeepingTier` (runtime, rebuildable, retained) and a query
  helper, with schemas seeded by `bootstrap_record_schemas`. Eidetic-search's
  `TagId` is now `records::TagIdentity`. Admission of the draft into the owning
  graph is open.
- 2026-11-05: D8 phase 1 landed (`26c5efa`, `0cd9047`): `RedbBackend::open`
  creates format v3 and upgrades a v2 file on open after a durable
  `<file>.pre-v3` backup, restoring it if the upgrade fails;
  `open_reporting` returns `RedbOpenOutcome` (created, current, upgraded).
  Interrupted-upgrade cases are fault-tested with injected failures, not a real
  crash. Phase 2, the crate bump past redb 2.x, waits until consumers have
  opened their files with this release.
- 2026-11-05: P4 S2 and S4's Mere half built on Mere branch `agent/p4-s2`
  (`c03040746`, `f99169bee`), unmerged per D9. Fleece feature
  `retained-traversal`: `run_retained_traversal` drives `run_traversal` with
  S1's selector and assessor over a host `RetainedProvider` that never fetches,
  refuses version or source mismatches, enforces request and byte budgets
  through the cancel seam (`RetainedStop::RequestBudget`/`ByteBudget`), and
  emits a serializable receipt with the `GoalRecord`; 13 tests, wasm32 check.
  Graph-kernel `admit_accepted_tag_suggestion` writes a personal `taggedWith`
  citing the suggestion as basis evidence `urn:eidetic:tag-suggestion:<hex>`
  under method `urn:mere:method:accepted-tag-suggestion`; idempotent per
  asserter; 7 tests. The host maps `RecallSourceId` to a resource and the
  reviewer string to an agent IRI. Both checked against Eidetic `8b4b3ec`.
- 2026-11-05: D6 built on Mere branch `agent/follower-queue` (`dc2a5d13d`,
  `7fde6d7c6`, `a69301d58`), unmerged per D9. A Graphshell follower opens its
  store with `IndexedDbBackend::read_only()` and queues adds, titles and tags
  to the writer, which admits them through its own save funnels, refuses stale
  or changed bases with a reason, and replays a repeated request id's answer.
  Checked by Graphshell lib tests, the writer-handover smoke and a partial
  headed Chromium run; not qualified. Its detail and open items are in Mere's
  application experience plan on that branch.
- 2026-11-05: IndexedDB lifecycle (`aea66e8`): an open connection closes
  itself on `versionchange` and later calls fail with a reopen error
  (`IndexedDbBackend::is_closed_for_upgrade`); an open that is `blocked` by an
  older connection fails instead of hanging. Pure logic tested natively;
  browser events unexercised. Dormant until `DATABASE_VERSION` moves past 1.
- 2026-11-05: `agent/p4-s2` and `agent/follower-queue` merged into Mere main
  by the release-log lane after Mere moved to Eidetic `5182e4e`; a hidden
  writer's queued edits now drain without animation frames (`8131e527a`).
  Fresh clone of Mere `d952835f9`: mere-fleece (retained-traversal) 20,
  mere-kernel 535, graphshell 330 pass.
- 2026-11-05: P4 S3 built, stub-only (`365f569`):
  `eidetic_search::goal_model::ModelGoalAssessor` wraps S1 over a
  `GoalEmbedder` (query and document roles), records S1's `GoalRecord` beside
  per-step model scores, the combination rule and an `EmbeddingEnvelopeV1`
  naming the space, the `eidetic.goal-chunk/v1` chunker and the sources read.
  Selection defaults to model ranking; assessment defaults to S1-or-model
  (similarity at least 500 thousandths, to be calibrated per space); an
  embedder failure falls back to S1 for that step and is recorded.
  `EspGoalEmbedder` (features `bert`/`recall-example`; `bert` now enables
  ESP's `persistence` for `compatibility_space`) compiles but has not run a
  real model, so S3 does not yet count toward P4's done-clause: that needs a
  local BERT model, a calibrated threshold and a run through Fleece's
  `run_retained_traversal`.
- 2026-11-05: `PassageSelector::to_byte_range`/`from_byte_range`
  (`models::selector_units`, `d2a8673`) convert scalar selectors to UTF-8 byte
  ranges and back against the exact text, refusing reversed, out-of-bounds and
  mid-sequence offsets.
- 2026-11-05: S3's first real-model run (`067e295`): pinned all-MiniLM-L6-v2
  through `EspGoalEmbedder` on CPU (`esp.bert-f32`, 384 dimensions, no query or
  document prefix). On a synthetic, hand-labelled corpus of 8 goals and 56
  sources (`crates/eidetic-search/tests/fixtures/goal_calibration/`), S1 finds
  no paraphrases (0/16) and fires on every near-miss; the `Or` rule at 220
  thousandths lifts recall from 0.50 to 1.00 and F1 from 0.51 to 0.80
  (precision 0.67), on a flat F1 plateau from 140 to 290; the generic 500
  default gives recall 0.56. Near-misses (195 to 716) overlap paraphrases
  (299 to 536), so no cosine threshold restores precision.
  `recommended_match_similarity_milli` returns 220 for the pinned weights,
  opt-in; the default stays 500. Recalibrate on real retained sources before
  relying on it. Debug CPU: load 1.7 s, 56 pairs 51 to 78 s.
- 2026-11-05: family on Eidetic `86e78dd`: Murm `98f79b4`/`2070296`, gemot
  `f4c1b60`, Knot `b41853a`/`0c458c0`, Distillery `25db074`, Mere `b38abf4`
  (goal surface tests updated for stop words; `model.rs` uses
  `PassageSelector::to_byte_range`). Cleromancy, Isocosm and Turnstone remain
  on older Eidetic revs.
- 2026-11-06: browser-mere goal surface and durable tag suggestions merged
  into Mere main (`ad3e17b00`, `1b9fcc229`, merge `0312a8631`). The browser
  keeps no page body: `BrowserVisit` carries URL, title and transition, and
  nothing in the web path writes `PageTextStore`, so the provider reads one
  record per graph object ("title. address", BLAKE3 version, opt-in
  `RetainedPages::load_facts(.., records: true)`) and stored page text wins
  where present. A browser goal therefore matches titles and addresses only;
  keeping loaded page text in the browser (P5's "optionally keep loaded
  content") is unbuilt. Tag suggestions: `suggest_tags` over the graph's
  concepts, a `SuggestionLedger` on the IndexedDB store (writer only;
  followers read-only), accept through `admit_accepted_tag_suggestion` then
  the review. Headed Chrome 156 on a fixture profile: goal run, four
  suggestions, one accepted and one rejected, regeneration not re-proposing the
  held tag, and a cold reopen keeping all seven rows with their review states
  (receipt `mere/ports/graphshell/docs/receipts/browser_goal_20261105/`,
  captures under `Code/testing/eidetic/browser_goal_20261105/`, checked by
  eye). Not run: Firefox, real data, a follower queueing reviews. 346
  Graphshell lib tests.
- 2026-11-06: the Distillery resident-test flake ("Database already open")
  predates this round. p2mere-net's sync manager drained a topic-manager actor
  without waiting while that actor held the store, so `leave_and_wait`
  returned early. Fixed on p2mere's `p2mere` branch (`436da84f`, one line:
  `drain_and_wait`) with a `p2mere-net` 0.9.1 bump (`4bd620af`); consumers
  pick it up after the crates.io publish, which Mark holds.
- 2026-11-06: S6a landed (`9dcb2c8`, `a799cdd`, `ec516fc`, `0b615d4`).
  Golden fixtures in `crates/eidetic-core/tests/fixtures/capture_golden/`
  were produced by running Turnstone `cc9cc6d2` (Eidetic `1fcdb359`) on
  synthetic input, since no M1-M5 session directory survives on this machine;
  they use Turnstone's XOR test sealer, and Eidetic re-writes every fixture
  byte for byte. `eidetic::capture` holds sealed and unsealed capture,
  verification, preflight and structured deposits over `Store`, with
  `PayloadSealer`, `CaptureClock`, `BoundedRead` and `SourceAnnotator`
  seams; the annotator seam exists because the core used Fleece and
  `genet_static_dom`, which sit above Eidetic. `eidetic_search::recall_mint`
  and `records::sealed` hold recall minting and sealed results. Collapsed
  into `eidetic::browsing`: title overlay (`BrowsingMemory::traces_with_titles`)
  and `PageTextStore::load_all_or_empty`; `BrowsingMemory::flush` now keeps a
  segment whose write failed. Fault-at-each-write runs on memory, Fjall and
  Redb (the directory backend refuses `:` in keys). Deferred: `saved_sources`,
  the receipt files and the recovery emitters, which need
  `BoundedRead::list_inventory`, a sealed content reader on the annotator and
  plain serde receipt types. Turnstone's switch-over: repin past `0b615d4`,
  implement `SourceAnnotator` over Fleece, convert its types, and rerun the
  M5 checks; extra seeded record schemas may move a count-based M5 inventory.
- 2026-11-06: browser "Keep page text" merged into Mere main (`fe283b6d4`,
  merge `7f9ea7cf6`): off by default and separate from remembering visits;
  `scripting` and `<all_urls>` are optional permissions requested at enable
  time; text of pages the person loads (never background fetches; private
  windows, excluded origins and non-HTML skipped) is extracted in the page,
  bounded (32, 128 or 256 KiB), queued by the service worker and recorded by
  the writer page through `PageTextStore` (`blob/<hash>`,
  `page-text/<url hash>`, `resource-capture/<id>/page-text/<hash>`; version =
  BLAKE3 of text), idempotent per version, acknowledged after the write.
  Headed Chrome 156 on a local fixture server: a body-only goal matched 0 of 3
  before and 1 of 3 after keeping, citing body passages; a cold reopen kept
  it; the server saw no unrequested fetch. Not qualified: the real permission
  prompt (the run installed the permissions), Firefox, quota and incognito
  headed, real data. Kept text and visits are not committed atomically
  together. Seen in captures: empty highlight boxes in the browser presenter,
  and one snippet per term because the surface does not yet use
  `GoalAssessment.passages`.
- 2026-11-06: both defects fixed on Mere main (`1200dfe95`, merge
  `19bce7f4f`): the goal surface renders one snippet per
  `GoalAssessment.passages` entry with every hit highlighted (selectors via
  `PassageSelector::to_byte_range`); the empty boxes were Genet's inline
  layout painting a `<mark>` that starts a wrapped line without its text (the
  DOM was correct), worked around in the goal surface's native and browser
  stylesheets (`mark{display:inline-block}`, `white-space:pre-wrap`).
  Confirmed in the native proof host at 1280 and 520 px
  (`Code/testing/eidetic/goal_surface_20261106/`); the browser presenter was
  not re-run. The Genet layout bug itself is unreported upstream. Graphshell
  web's lock: relocked and pruned to 0 unused patches (`84972c7cd`), then
  `md-5` and `sha1` moved to 0.11 so `spareval` sees one `digest` generation
  (`37f5813f0`).
- 2026-11-06: the model path is in the goal surface (Mere `f78c0ff91`, merge
  `b82e62ed4`): opt-in feature `goal-surface-model` (+112 crates, native
  only), "Use the model" off by default, model folder from
  `GRAPHSHELL_GOAL_MODEL_DIR` with pinned SHA-256 checks, a worker thread
  owning the embedder, threshold from `recommended_match_similarity_milli`
  (220 for the pinned MiniLM) with the `Or` rule by default. Fleece gained
  `RetainedGoal` and `run_retained_traversal_with`, so S1 and S3 drive the
  same bounded traversal; the receipt carries the `ModelGoalRecord`. Headed
  native receipt (`mere/ports/graphshell/docs/receipts/goal_model_20261106/`):
  for "preserve my sourdough while I am on holiday", lexical 0 of 5, model on 2
  of 5 (0.425 and 0.311), checked by eye. Gap: model-only matches show no
  cited passage although the record names the best chunk.
- 2026-11-06: p2mere-net 0.9.1 is published (tag `p2mere-0.9.1`) and locked
  across Murm, gemot, Knot, Distillery, Mere, Turnstone and Isocosm;
  Distillery's workspace passed 5 of 5 runs with no "Database already open".
  The family then moved to Eidetic `98f2c69` (Murm `68f9a83`/`feeb14c`, gemot
  `204ee03`, Distillery `01268ae`, Knot `28ccb30`/`78beeeb`, Mere `e9ac10d`,
  Turnstone `bd5fb52`, whose lock is deterministic again). Pre-existing:
  Turnstone's `bulk_projection_matches_point_geometry_after_scoped_retained_changes`
  panics in Genet paint at `7095acc`; Isocosm's roots and Murm
  `testing/secure-sessions-n3` still carry several unused patches. Build
  output was committed and removed in Murm `e58031d` and gemot `bd17bb7`
  (history not rewritten).
- 2026-11-06: Turnstone runs on the promoted capture core (Turnstone
  `9f01378a`, src +763/-1514): `capture_core.rs` implements `SourceAnnotator`
  over Fleece and the type conversions; `sealed_capture.rs`,
  `sealed_records.rs` and recall are thin wrappers over `eidetic::capture`,
  `eidetic_search::records::sealed` and `recall_mint`. Turnstone's real Fleece
  annotator reproduces Eidetic's golden fixtures byte for byte (4 tests).
  Default lib 1389 passed, authoring 1427 passed, each with the one
  pre-existing Genet paint failure; M5 inspection, integrity and inventory pass
  under `authoring` with no inventory change. Still in Turnstone:
  `saved_sources`, the receipt files, the recovery emitters and
  `sealed_capture::content()`.
- 2026-11-06: the wrapped-highlight bug is fixed in Genet (`dda323e3c`): the
  shaped text of an inline group drained before a decoration that starts on a
  later line, whose background then covered it (regression from Genet
  `418bbd653d5`); text runs on or after a pending deferred decoration's line
  now wait for it. Regression test in `genet-livery/tests/paint.rs`; livery
  809 pass; CSS2 linebox reftests 164 (one more pass). Mere's goal-surface CSS
  workaround can go once Mere locks this Genet. The Turnstone
  `resolve_color` panic ("C3 resolves every paint color") is a separate,
  uninvestigated colour-resolution failure.
- 2026-11-05: P4 S5, lexical path, merged into Mere main (`ea317d523`,
  `0b806729d`, merge `f23ddcc0e`). Graphshell feature `goal-surface`: a
  `RetainedProvider` over a snapshot of `PageTextStore` and
  `ResourceCaptureStore` (source = chartulary resource id, version = BLAKE3 of
  the page text, links from `projected_relations`), a native goal surface
  with cited passages and a per-step "how the walk chose" explanation, view
  state only; 9 tests. Headed receipt
  `mere/ports/graphshell/docs/receipts/goal_surface_20261105/` (Apple M4,
  macOS 26.5.1, Eidetic `5182e4e`, captures under
  `Code/testing/eidetic/goal_surface_20261105/`), checked by eye: two cited
  results with versions, terms and highlighted passages, and the
  explanation including an unretained target reported as not fetched.
  Limits: synthetic five-page fixture, harness-driven input, the port's
  shared native host rather than `graphshell-mere` (whose door serves
  projection cards, not retained text), no model path, no proposals (D11).
  Seen in the capture: S1 counts the stop word "a" as a goal term, and each
  matched term gets its own snippet of the same sentence.
- 2026-11-05: S1 polish (`8960601`): goal terms drop a 63-word English stop
  list (`eidetic.stop-words/en-v1`, recorded in `GoalRecord`) unless the goal
  is only stop words; `GoalAssessment.passages` merges hits within 40 scalars
  and adds 60 of context; operation `eidetic.goal-assessment/v2`. Tag
  suggestions are durable (`4a6c3c3`): `records::SuggestionLedger` journals
  suggestions and reviews through Muniment (runtime tier in memory only),
  reopened on Redb and directory backends in tests. Lexical producer
  (`cb90383`): `eidetic_search::suggest_tags` proposes concepts whose label
  terms all occur in a source, with evidence selectors.
- 2026-11-06: the ESP adapter left Eidetic (Mere cycle breaks P4, D2). ESP took
  `goal_model_esp.rs` as `esp::embed::goal_model` (behind the new `goal-model`
  feature), the MiniLM calibration test with its corpus, the lexical n-gram
  recall receipt and the `eidetic-recall` example (feature `recall-example`),
  in Distillery `e33bbaf`; Eidetic then dropped them with the `bert` and
  `recall-example` features, the `esp` dependencies and the workspace `esp` row,
  and its lock holds no `esp` (Eidetic commit recorded in Mere's cycle breaks
  plan). `eidetic-search` default tests unchanged: 74 lib passed, 1 ignored.
  The moved tests have the same counts in ESP: lexical receipt 2 passed, 1
  ignored (4 passed with `bert` and `--include-ignored`), example 4 passed,
  `adapter_end_to_end` passed. Open, unchanged by the move: `calibrate_match_similarity`
  already failed on Eidetic main before the move and fails identically in ESP:
  the sweep's best F1 for `Or` is 0.810 at 280 to 290 and the test picks 290,
  not the recorded 220 (`CALIBRATED_MILLI` and
  `MINILM_L6_V2_MATCH_SIMILARITY_MILLI`). The F1 plateau the 2026-11-05 entry
  records (140 to 290, 0.800) predates the stop-word S1 polish, which changes
  S1's matches; the threshold stays 220 until Mark rules whether to recalibrate
  (the test is ignored by default).
