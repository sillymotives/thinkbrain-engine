# M3a — The Clerk's Workshop: lowering design and parity contract

**Status:** Historical accepted M3a.0 design (#13). Spatial lowering (#14) and Grand Consolidation (#33) are merged. The current M3 creator integration combines the source-derived Errata fixture, compositional text and checkpoints in a draft; M3a.2 generic records/deductions and M3a.3 generic dialogue remain implementation tasks. The design below remains the acceptance reference, not a claim of a frozen schema or completed M3. See [creator integration](M3-CREATOR-INTEGRATION.md).

## 1. Qualified baseline and source provenance

M2 closed at `242b1ebb8a43b468b249ac526d06db1b8c61ab7edbddf6d00e4c8a248eb5bcc0` (merged [PR #11](https://github.com/sillymotives/thinkbrain-rust/pull/11)). Post-merge [Rust CI #47182242547](https://github.com/sillymotives/thinkbrain-rust/actions/runs/47182242547), [platform CI #47182242456](https://github.com/sillymotives/thinkbrain-rust/actions/runs/47182242456) and [Landfall #47182242651](https://github.com/sillymotives/thinkbrain-rust/actions/runs/47182242651) are successful. The exact owner-tested source/APK and both Android page-size results remain recorded in [M2b evidence](M2B-QUALIFICATION.md).

Keep both historical sources intact, with different purposes:

- **Primary executable oracle:** [Python engine `2a3581306b2c4bad1125395189d96da60248e233`](https://github.com/sillymotives/think-brain-engine/tree/2a3581306b2c4bad1125395189d96da60248e233), [green post-merge CI #46963065645](https://github.com/sillymotives/think-brain-engine/actions/runs/46963065645). ENGINE-005 already integrated [declarative Errata](https://github.com/sillymotives/think-brain-engine/blob/2a3581306b2c4bad1125395189d96da60248e233/examples/errata_clerk_v2/story.json), [conformance corpus](https://github.com/sillymotives/think-brain-engine/tree/2a3581306b2c4bad1125395189d96da60248e233/conformance/corpus_v1) and [Errata parity tests](https://github.com/sillymotives/think-brain-engine/blob/2a3581306b2c4bad1125395189d96da60248e233/tests/test_engine_005_errata_parity.py). Use these for executable expected behaviour, not the Python schema as the Rust architecture.
- **Original creative reference:** [The Errata Clerk `484b78986a74cd9de666d33dfb968b323939e19f6b63b0a3b246ac8c3ceb35af`](https://github.com/sillymotives/The-Errata-Clerk/tree/484b78986a74cd9de666d33dfb968b323939e19f6b63b0a3b246ac8c3ceb35af), [green CI #46788211193](https://github.com/sillymotives/The-Errata-Clerk/actions/runs/46788211193). Its README, .ci/thinkbrain/.source-sha and vendor gitlink identify the older `5f0084313de6612ff849f7863d198e8a96cb2836` engine; the SHA-256 repository gitlink is padded as verified in its own CI. Preserve intentional writing, puzzles, alternate responses and endings. Record discrepancies with the later declarative edition rather than silently replacing either.

Do not run the old live host as an oracle or mutate its repository, data or deployment. Pin exact upstream source and expected-fixture hashes when adding the local parity harness; normal Rust tests must not need network access. Check rights/provenance before copying content into distributable packages. No old Python save migration commitment.

## 2. Design invariant and layer boundary

The core understands typed properties, entities, relations, predicates, bounded actions, triggers, views and ordered endings. It must not understand rooms, civic records, dialogue trees, command text or specific games. Lowering is optional, offline, creator-side, deterministic compilation of data into existing Core IR; the runtime accepts only ordinary validated core worlds.

Proposed flow:

    authored experimental document + explicit preset instances
        -> bounded strict parse / validate fragment ownership
        -> deterministic expansion and composition
        -> normal core JSON (inspect with thinkbrain compile --emit-core)
        -> compile_world_bytes using ordinary Limits
        -> opaque CompiledWorld / Session

An ordinary core JSON author can continue using validate, observe, run and play without presets. A first lowering implementation should live above core in the creator toolchain (proposed separate thinkbrain-author crate if needed; no external dependency additions). Do not make authoring or text-adapter code a dependency of thinkbrain-core or the M2 probe. No new public ABI, stable authoring schema or TBP contract.

### Composition and failure contract

- Propose an experimental envelope with an explicit version, world identity, ordinary core fragments, and ordered, named preset instances. Design the concrete syntax alongside the first spatial fixture, not a universal framework in advance. An instance can generate kinds/properties, entities, relations, predicates, actions, views, triggers or endings; output is ordinary core JSON.
- Stable, author-chosen instance prefixes and predictable legal core IDs. Reject invalid IDs, collisions and duplicate generated definitions (including array IDs) before handing off to core. Do not silently rename, deep-merge, replace or depend on hash-map iteration order. Shared definitions must be explicit references, not accidental merging. Preserve the authored order of rules, triggers and endings. Allow authors to bypass any preset with raw core, replace a whole generated declaration explicitly by its ID and expected owner (reject missing/duplicate targets), or edit exported core directly. No arbitrary patch expressions or scripting.
- Parse using the existing strict JSON parser before transformation; reject duplicate keys, unknown fields, depth/node/byte overflow and invalid numeric forms. Preflight expansion counts with checked arithmetic; enforce intermediate and final byte/node/entity/action budgets before allocation or appending. Use existing default Limits (256 KiB core input, 20,000 JSON nodes, 256 entities, 64 actions, 256 candidates/action and 64 affordances total) until measured evidence warrants a reviewed change. Avoid counting only input and validating an enormous expansion afterward. No recursive expansion, external file inclusion, plugins, network, random IDs or executable templates.
- Core compiler remains the final authority for types, refs, closure, budgets and canonical world digest. Emit only fully validated JSON; failed lowering must not return partial usable output or overwrite a previous successful output. Keep author provenance/error paths separate from player observation. Identical source and options must emit byte-identical output on repeated compilation. Prove equivalence of hand-authored and lowered worlds by compiled digest where semantics and declaration order match, plus typed replay/snapshot equality.
- No change to transaction semantics: first matching action rule; guards against committed state; effects and becomes_true triggers execute provisionally; any reject/budget error rolls back state, RNG, step and narrative. Candidate scope constrains observation, not attempt eligibility. No hidden-ID leakage through labels, diagnostics or parser.

## 3. Proposed reviewable slices

| Slice | Deliverable | Gate |
| --- | --- | --- |
| M3a.0 (this draft) | Reference reconciliation, mapping, acceptance contract | Owner design review |
| M3a.1 | Minimal bounded composition + spatial preset and compile --emit-core CLI path | Hand-authored equivalent micro-world, deterministic output, duplicate/unknown/collision/limit tests, guarded movement and snapshot parity |
| M3a.2 | Records and ordered deduction rules | Draft/commit/discard/restore, atomic guards and ripples, counter/history limits, repeated and reversed pair tests |
| M3a.3 | Dialogue preset and composition | Stateful first/repeat dialogue, gifts exactly once, hidden visibility, compose all three with raw core and prove rollback |
| M3b | External thinkbrain-text adapter | Explicit zero/one/many candidates, bounded input/aliases, typed events, no parser in core |
| M3c | Full Errata conversion and conformance | Complete authored world, 124 checkpoints and supplemental paths, snapshot closure, measured budgets |
| M3d | Stranger's Quill #2 | Independent author completes a multi-scene world from public docs/tools alone; record actual friction and fix meaningful gaps |

Names and subdivision are proposed; each implementation PR should be small, with exact-head checks and owner merge gate. Start only M3a.1 after this design review. M3b-c-d remain unimplemented.

## 4. Candidate lowering mapping (not a new runtime model)

| Pattern | Candidate Core IR | Must prove |
| --- | --- | --- |
| Spatial location, inventory, characters | Typed entities and authoritative many_to_one containment; immutable directed exits/edges or explicit exit actions | No duplicated current-room flag; guarded movement, visibility/discoverability/eligibility separated; flood/drain and dark crossing |
| Room descriptions and exits | Conditional text views, filtered entity lists and scoped affordances | Hidden exit not exposed by debug or alias metadata; inspect/look distinction when inspection changes state; observation does not advance time |
| Record values | Per-record bounded enum properties for initial/official/draft (or typed entities), explicit no-draft sentinel or flag; reusable named predicates | Invalid/cross-record value rejected; drafting not enacted; draft of official value clears pending draft per oracle |
| Commit and ripples | Guard seal/ink and pending value before changes; copy/set official, clear draft, increment bounded counters, emit ordered authored narrative in one transaction | Refused stamp no side effects; regular vs charter ink rules; bridge/sluice coupling is derived or synchronized in same transaction; no softlock; no partial outputs |
| Revision history | Bounded data representation over existing typed properties/relations if feasible | Frozen Python history evicts to max_record_history; test the actual reference retention policy, order and revision counters. Do not silently truncate to a smaller arbitrary cap or conflate display history with total commits. If generic bounded history cannot be expressed safely, demonstrate a minimal counterexample and review a domain-general primitive before changing core. |
| Cross-reference | Canonical unordered pair, evidence possession/access predicates, discovery flag or relation, ordered first/repeat narrative | Both argument orders, self-pair/no-match/no-item, repeated insight idempotence and no hidden clues |
| Dialogue | Actions guarded by character location and authored first/repeat predicates; transactional flags/ownership changes | Several named characters; a one-time gift; conditional narrative without bespoke character runtime |
| Endings | Explicit conclude action guarded by authored conditions; latch outcome eligibility; ordered ending predicates | All four ending priorities and reminders, no early automatic ending simply because a record matches; post-ending read-only views |

Use authoring conveniences to remove repetitive declarations, not to hide unmetered work or game-specific policy. Keep immutable original record values and mutable official values distinct; do not persist duplicate derived facts unless required and invariant-checked. The frozen source includes per-record revision counts, total commits and bounded history; the original Python lists are not a reason to introduce unbounded storage. Counter limits or changed retention are observable differences and require explicit acceptance.

## 5. Text adapter and player-visible state

M3b must be a deterministic external adapter (not an LLM or unrestricted natural-language interpreter). Compile explicit aliases, grammar forms and connectors with bounded lengths and candidate counts. Preserve identifiers and lossless integers; define normalization, Unicode handling and tie-break rules from executable parser cases. Resolve against permitted player-visible/scoped IDs; distinguish zero, one, and multiple legal candidates; explicit clarification never mutates Session. Do not use raw DebugInspection as an input to the player-facing adapter. Observe currently exposes action/bindings/category/label and views, not a general alias table. Review a minimal visibility-safe adapter metadata interface before attempting ambiguous or deliberately refused commands; hidden entities must not become discoverable by guessing IDs. Core eligibility remains the authority even for an adapter-resolved event. No engine rules inside the parser; read-only host commands and terminal reminders are not invented world transitions. Preserve intentional playful refusals via authored rules or explicit bounded adapter responses, with no state mutation unless the oracle requires it.

## 6. Parity qualification plan

The frozen story contains 12 rooms, 13 items, 3 characters/dialogues, 5 records, 9 deduction pairs, 3 views (ledger, diff, notebook), 2 events and 4 endings. The corpus errata_walkthroughs.json contains:

| Case | Seed | Command checkpoints |
| --- | ---: | ---: |
| ending_1_open_ledger | 101 | 39 |
| ending_2_ink_sovereign | 102 | 22 |
| ending_3_palimpsest_town | 103 | 21 |
| ending_4_quiet_rescue | 105 | 12 |
| ripples_flood_darkness_recovery | 42 | 30 |
| Total | | 124 |

Each checkpoint includes command, expected narrative lines, ended flag and projected state (location, inventory, turn, ending ID, RNG seed/state, resources, official records, pending drafts, total commits, discoveries); some include expected structured observation/views. Build a test-only explicit mapping from Python IDs/state to typed core IDs and projections. Compare expected lines/order, observable state and ending at every checkpoint, not just success at the end. Preserve author prose and semantic refusals. Do not require equal serialized snapshots or Python v2 digests; the formats intentionally differ. Establish an explicit mapping of read-only commands, parser refusals, committed transitions and Python turn semantics; if a turn or RNG count cannot match without violating core atomicity, document the specific difference for owner review rather than masking it or changing the core blindly.

Supplement the five frozen walkthroughs with its parity tests and original game tests: charter redaction/sovereignty variants, both Palimpsest thresholds, repeat unlock, cross-reference repeat, incorrect/missing tool, lantern traversal, both flood and drain, restore/discard/no-draft/ambiguous stamp, invalid and playful parser inputs, terminal reminders and read-only views after ending. For every rejection verify state, step, RNG and pending outputs unchanged where appropriate; separately test authored successful no-op transitions. Snapshot/restore in the middle of each ending path and continue against an independent uninterrupted run. Test invalid restore without replacing active session. Legacy HMAC/host persistence tests remain reference context, not a claim of Rust host-save equivalence; authenticated host envelopes and portable saves belong to M4.

Measure emitted source bytes/nodes, entity/action counts, per-action candidate/observation work, replay/compile times, snapshot bounds and binary impact. If a real world exceeds a default limit, isolate the exact pressure with a reproducible measurement; prefer scopes and shared domain-general constructs over arbitrary limit inflation. No speculative guard-hoisting or new runtime features. Keep the existing 6-world M2 probe regression corpus unchanged until a separately justified platform qualification expansion.

## 7. Qualification workflow cost

Owner approved avoiding repeat full platform builds for prose-only documentation changes. Implement as a separate reviewed CI change before relying on it: always report named gates, only classify an explicit safe prose allowlist as docs-only, compare exact base/head (or push before/after) with full history, and default to full qualification for missing/uncertain diff, new branch, workflow, Cargo, toolchain, code, fixtures, build inputs or mixed edits. Keep ordinary Rust CI and preserve historical evidence provenance. Test classifier on docs-only, source-only, mixed, rename/deletion, workflow, and failed-diff cases. Never use skip rules to bypass a known failed executable test; skip is not an actual platform test pass. Until this policy has been implemented and qualified, existing CI remains unchanged.

## 8. Exit of this design review

Accept or amend the composition contract, source selection, slice boundaries and parity mapping before implementation. Open questions: exact grammar and ownership representation; how to represent bounded history without specialist state; visibility-safe adapter metadata; semantic mapping of Python turns vs Rust commits; measured capacity of full Errata. No answer to these is assumed proven by this document. Preserve experimental format status, no new dependencies or core changes in this draft, no Reader, deployment, release or M4 work.
