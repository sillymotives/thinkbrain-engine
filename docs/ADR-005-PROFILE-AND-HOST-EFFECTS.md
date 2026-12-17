# ADR-005: Deterministic Profile Context and Post-Commit Host Effects (PROPOSED)

Status: proposed, for independent review and owner approval. No Core, snapshot, or host implementation changes are included in this document.

## Context

ThinkBrain Core (`thinkbrain-core`) is intentionally isolated from filesystem I/O, clocks, network state, and cross-session storage (ADR-001, ADR-002). A `Session` is a pure deterministic state machine driven only by a compiled world, an explicit initial `u64` seed, and an ordered stream of `Event`s.

Across multi-ending interactive fiction and workshop adventures, two cross-session host patterns recur that cannot be expressed cleanly inside a single isolated run:

1. **Read-only cross-run unlocks or meta-progress:** a world may wish to alter opening prose, reveal an optional branch, or offer a veteran-mode choice when the host knows the player has previously completed an ending or unlocked a milestone in an earlier run.
2. **Idempotent host-side notifications on committed transitions:** a world may wish to signal to the embedding host (CLI, Web/WASM Reader, or Android Reader) that a milestone, badge, or cross-run unlock was reached during a committed step, so the host can persist it in its own local profile store or display a host-native toast.

Ad-hoc workarounds — such as mutating world files on disk per player, injecting synthetic setup events before step 0, or scraping narrative prose for magic substrings — break world-hash provenance, pollute replay logs, or couple hosts to prose wording.

## Non-Goals

- **No I/O in `thinkbrain-core`.** Core must never read files, inspect system clocks, or invoke host callbacks during step execution.
- **No mutable cross-session state inside Core.** A single `Session` must not mutate the host profile directly; profile persistence remains exclusively the host's responsibility.
- **No weakening of replay determinism.** Restoring a snapshot or replaying an event log must reproduce identical outcomes even if the player's external host profile has changed since the session started.
- **No mandatory profile store.** Passing an empty `ProfileContext` must be the default and must behave identically to today's `Session::new(world, seed)`.
- **No game-specific vocabulary.** The mechanism must carry only typed, bounded, domain-general keys and values, not hardcoded achievement or ending names.

## Proposal

Introduce two strictly separated, bounded boundaries at the `Session` edge: an immutable **input** (`ProfileContext`) supplied at session creation, and a post-commit **output** (`HostEffect`) emitted inside `StepOutcome::Committed`.

### 1. Read-Only `ProfileContext` Input

A host may supply an optional `ProfileContext` when creating a new `Session` (e.g. `Session::new_with_profile(world, seed, profile)`), with `Session::new(world, seed)` supplying `ProfileContext::empty()`.

- **Data model:** a bounded flat map `BTreeMap<String, ProfileValue>` where `ProfileValue` is a closed scalar enum (`Bool(bool)`, `Int(i64)`, `Text(String)`), using the same strict identifier rules as Core property names (`[a-z][a-z0-9_]*`).
- **Bounds (illustrative initial ceilings, subject to ADR-003 measurement):**
  - Maximum entries per context: `64`.
  - Maximum key length: `64` bytes.
  - Maximum `Text` value length: `128` bytes.
  - Total serialized context ceiling: `8 KiB`.
  - Unknown keys or keys not declared in the world's optional `profile_schema` are ignored or rejected deterministically according to the chosen admission rule (see Open Questions).
- **World read access:** worlds may declare read-only predicates over declared profile keys (e.g. `profile_eq`, `profile_gte`, `profile_has`). Profile keys are **never** writable by effects, never participate in the mutable entity/relation store, and never count against `max_mutable_edges`.
- **Snapshot & replay equivalence:**
  - `ProfileContext` is frozen at session creation and captured inside the session snapshot (`thinkbrain-snapshot-exp-3` if/when snapshots advance; existing `exp-2` snapshots without a profile field restore with `ProfileContext::empty()`).
  - Restoring a snapshot always uses the snapshotted `ProfileContext`, never the host's current mutable profile. A save created on run #1 therefore replays identically even after run #2 unlocks additional milestones on the same device.
  - `Session` exposes no way to mutate `ProfileContext` mid-run.

### 2. Idempotent Post-Commit `HostEffect` Output

Actions or triggers may declare bounded, declarative `emit_host_effect` entries (analogous to existing `MediaCue` outputs) that are collected in the transaction buffer and emitted **only** inside `StepOutcome::Committed`.

- **Data model:**
  - `effect_id: String` (strict identifier `[a-z][a-z0-9_]*`, max `64` bytes).
  - `kind: HostEffectKind` (closed enum, e.g. `UnlockFlag`, `SetCounterMax`, `RecordEnding`, or a single generic `RecordFact` with typed scalar payload).
  - `payload: Option<ProfileValue>` (bounded scalar, max `128` bytes for `Text`).
- **Transactional atomicity:**
  - If a step returns `StepOutcome::Refused` or `StepOutcome::BudgetExceeded`, **zero** `HostEffect`s are emitted.
  - Rollback discards buffered `HostEffect`s alongside buffered writes, narrative, and media cues.
- **Bounded per step:**
  - Subject to a new execution budget `max_host_effects_step` (e.g. `16`, matching `max_media_cues_step`), included in `ExecutionBudgets` and therefore hashed into `ExecutionProfile::id` (ADR-003 D1).
- **Idempotence & host ownership:**
  - Every `HostEffect` is defined to be idempotent under host replay (e.g. setting a boolean unlock flag or taking `max` of a counter). Replaying a saved turn or loading a checkpoint must not corrupt host state if the host re-applies an already-recorded effect.
  - Hosts are free to ignore `HostEffect`s completely (e.g. headless test runners, batch CLI `run`, or privacy-strict sandboxed play). Core never observes whether the host persisted or ignored an emitted effect.

## Security, Privacy, and Visibility Boundaries

- **No hidden-state leakage through `ProfileContext`:** `ProfileContext` values are never automatically inserted into `Observation` or `thinkbrain-text` output. Only authored views or narrative explicitly permitted by world rules can surface derived text.
- **Untrusted host profile hardening:** A host may pass corrupted or malicious profile values (e.g. edited local storage). Core validates every key, type, integer range, and byte ceiling at `Session::new_with_profile` and fails closed before step 0, preserving all `ExecutionBudgets`.
- **Control-character sanitisation:** Any `Text` value emitted in a `HostEffect` or rendered via `thinkbrain-text` remains subject to existing `plain()` control-character neutralisation at the presentation boundary.
- **No cross-world bleed:** Hosts MUST scope persisted profile stores by `(world_id, profile_namespace)` so one adventure's unlocked keys cannot accidentally affect another adventure.

## Alternatives Considered

1. **Synthetic pre-step-0 setup events:** Host injects hidden `Event::PlayerAction` steps before showing the opening screen to set flags.
   - *Rejected:* advances `step_count`, distorts event logs and replay transcripts, requires authoring special privileged setup actions that players must somehow be prevented from invoking manually, and breaks `step == 0` opening-narration invariants.
2. **Host-side state patching before restore:** Host edits a snapshot JSON to flip entity properties.
   - *Rejected:* violates snapshot integrity and couples host code to internal world entity/property schemas, breaking encapsulation and creator updates.
3. **Host callback trait injected into `Session::step`:** Core calls `host.read_profile(key)` and `host.write_profile(key, val)` live during effect execution.
   - *Rejected:* breaks rollback atomicity if a step later hits `BudgetExceeded` or `Refused`, destroys replay determinism if external profile state changes between steps, and complicates WASM/JNI FFI boundaries.

## Compatibility and Impact

- **Core maintenance mode:** Because Core is currently in maintenance mode while M4 Reader work proceeds, this ADR proposes **no immediate Core implementation**. Any future implementation will require a versioned execution-profile prefix bump (ADR-003 D1) and a snapshot schema bump (`exp-2` -> `exp-3`) with explicit backward-compatibility rules.
- **Existing worlds and hosts:** 100% unaffected when `profile_schema` and `emit_host_effect` are omitted.
- **WASM and Android Reader:** Cleanly serialisable across JSON/JNI/WASM boundaries as plain data (no callbacks, no async re-entrancy).

## Open Questions for Review

1. **Strict vs. permissive `ProfileContext` admission:** Should undeclared keys in `ProfileContext` be ignored (forward-compatible when a player upgrades a world) or rejected (strict validation)? Ignoring undeclared keys while strictly type-checking declared keys is friendlier to content updates without executable code.
2. **Namespace ownership:** Should `ProfileContext` live under an explicit world-declared `profile_schema` with typed defaults (so missing keys always evaluate deterministically), rather than optional/nullable lookups?
3. **Timing:** Should implementation wait until M4 Reader local storage design is settled, so Android Reader, Web Reader, and CLI share one concrete profile storage format?
