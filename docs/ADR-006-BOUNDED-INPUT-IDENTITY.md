# ADR-006: Bounded Free-Text Input Identity (PROPOSED)

Status: proposed, for independent review and owner approval. No Core, text-adapter, or snapshot implementation changes are included in this document.

## Context

ThinkBrain cleanly separates free-text parsing (`thinkbrain-text`) from deterministic simulation (`thinkbrain-core`). When a player types a command, `thinkbrain-text` resolves it against the current `Observation` into one of:

- a typed `Event::PlayerAction { action_id, bindings }` (referencing only declared entities and action parameters),
- a read-only `Resolution::Display` (from `reads`, `selectors`, or `diagnostics`), or
- `Resolution::Unknown` / `Resolution::Ambiguous`.

Today, `thinkbrain-text` diagnostics can interpolate a player's own normalised unknown words (e.g. `{*topic}` or `{*word:word}`) into a read-only response without mutating world state. However, two recurring interactive-fiction patterns remain outside what purely stateless read-only diagnostics can express:

1. **Distinct-unknown-subject counting:** an adventure tracks how many *distinct* unrecognised topics, names, or phrases a player has tried with an NPC or puzzle (for example, escalating a character's reaction or offering a contextual hint after 3 distinct unsuccessful queries, while not double-counting repeated retries of the exact same unknown word).
2. **State-backed contextual unknown-target fallback:** an action needs to advance world state (increment a counter, consume a turn, or trigger an authored state change) in response to an unrecognised target while distinguishing whether the player already tried that specific normalised phrase earlier in the run.

Naive solutions — such as passing raw unbounded player strings into Core entity properties or storing an unbounded `Vec<String>` of typed inputs inside snapshots — would violate ThinkBrain's memory bounds (ADR-003), risk snapshot bloat, and introduce privacy concerns if raw user keystrokes are persisted verbatim in saves or telemetry.

## Non-Goals

- **No open-ended string programming in Core.** Core must not gain regexes, substring search, string concatenation, or arbitrary user-text storage.
- **No weakening of visibility or hidden-entity non-disclosure.** Unknown-input identity must never reveal whether a phrase matches a hidden entity's lexicon noun; hidden entities must continue to behave identically to nonexistent words.
- **No unbounded state growth.** Both in-memory session state and serialized snapshot size must remain strictly bounded under `ExecutionBudgets` and `PersistenceParameters`.
- **No host-dependent hashing.** Any identity digest must be 100% deterministic across native x86_64/arm64, `wasm32-wasip1`, browser WASM, and Android JNI (no `std::collections::hash_map::RandomState` / SipHash randomisation).

## Options Considered

### Option A: Bounded Deterministic Input-Identity Token (`InputToken` / Fixed-Width Digest)

`thinkbrain-text` computes a deterministic, domain-separated 64-bit digest (e.g. truncated `SHA-256` with a fixed domain prefix `"thinkbrain/input-id/v1\n"` over the already-normalised, `<= MAX_INPUT_BYTES` capture string) and passes it as a bounded scalar token (`u64` / fixed hex token) into an explicitly opted-in action binding or bounded Core set-counter primitive.

- **Data shape:**
  - Core never receives raw player text; it receives only a fixed-width deterministic token (or an explicit bounded set of at most `K` distinct tokens per declared tracker, e.g. `K = 16` or `32`, saturating cleanly once the authored threshold is reached).
  - Because `sha2` is already a workspace dependency in `thinkbrain-core`, computing a deterministic domain-separated digest requires zero new crates and produces identical values on every platform and endianness.
- **Properties:**
  - **Determinism:** identical normalised player inputs always yield the identical token across native, WASI, browser WASM, and Android.
  - **Privacy:** raw player keystrokes are never stored in Core state or persisted in snapshots.
  - **Bounded memory & snapshots:** a bounded fixed-capacity token set (e.g. `<= 16` `u64` tokens = 128 bytes in memory, ~288 bytes in JSON) cannot grow without bound regardless of how many distinct unknown words a player types.
  - **Rollback atomicity:** token recording happens inside Core's transactional step buffer; refused or budget-exceeded steps leave the recorded set untouched.
- **Trade-offs:**
  - Core cannot echo the unknown word back from inside a Core narrative template (though `thinkbrain-text` can still format any read-only diagnostic locally, or a hybrid output can combine committed state with the current turn's normalised capture).
  - Requires a small, carefully scoped Core addition (or snapshot format bump) if persisted inside Core state.

### Option B: Bounded Normalised Text Argument on Action Bindings

Allow an action parameter of type `bounded_text` (e.g. `<= 64` bytes, ASCII/normalised only) passed in `Event::PlayerAction.bindings`, stored in bounded Core properties or bounded string sets.

- **Properties:**
  - Core narrative could theoretically interpolate the normalised input directly.
  - **Risks:**
    - Persists raw player-typed strings into save snapshots (privacy surface, offensive/unintended strings stored in saves).
    - Requires defining string equality, normalisation, sanitisation, and byte-budget accounting inside Core itself, blurring the Core / `thinkbrain-text` architectural boundary (ADR-002).
    - Larger snapshot footprint per distinct entry than fixed-width tokens.

### Option C: Host / Text-Adapter-Only Ephemeral Session Tracking (No Core Change)

Keep `thinkbrain-core` completely unchanged and track a bounded LRU/set of normalised unknown-capture digests inside `thinkbrain-text` (or the host session wrapper), exposing only read-only diagnostic escalation.

- **Properties:**
  - Zero Core changes, zero execution-profile or snapshot bumps.
  - **Limitations:**
    - Cannot trigger genuine Core state transitions (e.g. unlocking a Core action, setting a world flag, advancing `step_count`, or reaching an ending).
    - Lost across save/restore unless the host persists separate sidecar session state alongside Core snapshots, which breaks single-file checkpoint portability (`thinkbrain checkpoint`).

## Recommendation

Adopt **Option A (Bounded Deterministic Input-Identity Token)** as the target architecture if/when Core opens for post-maintenance schema evolution, while keeping **Option C** strictly off the critical path (never splitting session truth across two disconnected save files).

Specifically, Option A should enforce these invariants:

1. **Normalisation boundary stays in `thinkbrain-text`:** input length checks (`MAX_INPUT_BYTES`), lowercase conversion, whitespace collapse, and trailing `?`/`!` stripping occur exclusively in `thinkbrain-text::normalise` before hashing.
2. **Collision and saturation bounds:** a 64-bit truncated SHA-256 digest over at most `K <= 32` distinct entries has negligible collision probability (`< 2^-54` by birthday bound at `K = 32`), and once a bounded tracker reaches its authored cap (e.g. `cap <= 32`), further distinct inputs saturate cleanly without allocating memory or failing the step.
3. **Visibility equivalence:** a pattern that binds a wildcard `{*unknown}` MUST only fire when no visible exact route, visible primary pattern, or visible entity match succeeded — identical to existing `diagnostics` precedence — so hidden entities produce the exact same unknown-input flow as nonexistent nouns.
4. **No raw-text persistence:** snapshots persist only the bounded set of fixed-width tokens (or saturated count), never raw player keystrokes.
5. **Transactional rollback:** recording a token participates in Core's atomic transaction and is discarded on `StepOutcome::Refused` or `StepOutcome::BudgetExceeded`.

## Security, Memory, and Platform Analysis

- **Worst-case memory (WASM / 3 GB Android):** bounded statically by `max_input_trackers * max_tokens_per_tracker * 8` bytes (e.g. `16 * 32 * 8 = 4,096` bytes total per session), negligible against ADR-003 targets.
- **Hostile input:** an adversary typing thousands of distinct 256-byte gibberish strings hits `MAX_INPUT_BYTES` per turn and saturates the bounded tracker at `K` entries in `O(K)` work per step; snapshot size never grows past its static bound.
- **Determinism across targets:** `SHA-256` over UTF-8 bytes of the canonical normalised string is bit-for-bit identical across x86_64, arm64, `wasm32-wasip1`, and browser WASM.

## Open Questions for Review

1. **Digest width and representation:** Is 64-bit truncated SHA-256 (16 lowercase hex chars in canonical JSON snapshots) sufficient for `K <= 32`, or should 128-bit be preferred to eliminate any birthday-bound concern even if `K` grows in a future profile?
2. **Keying / domain separation:** Should the hash domain prefix include `world_id` and `tracker_id` (preventing cross-world/cross-tracker correlation of saved digests), or only the protocol version prefix? Including `world_id` and `tracker_id` improves privacy at zero runtime cost.
3. **Wildcard action vs. Core-side saturation:** Should the bounded distinct-token set live as a dedicated Core primitive (`record_distinct_token(tracker, token)`) or as a generic bounded set property kind? A dedicated bounded primitive avoids exposing general-purpose set collections inside Core's expression language.
4. **Core maintenance timing:** Confirm this remains a post-M4 / next-profile proposal and does not reopen `thinkbrain-core` during M4 Reader delivery.
