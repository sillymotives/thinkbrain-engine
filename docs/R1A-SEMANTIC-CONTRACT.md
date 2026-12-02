# R1a Semantic Contract & Acceptance Boundary (`RUST-002 / The First Nail`)

**Status:** Pre-implementation contract for R1a experimental prototype on `feat/rust-002-first-nail`.  
**Pinned Rust Toolchain:** `1.100.1` (`rust-toolchain.toml`, with `rustfmt` and `clippy`).  
**Safety Policy:** `#![forbid(unsafe_code)]` in `thinkbrain-core`.

---

## 1. Dependency Policy (Reviewed & Minimal)

| Crate | Purpose | Licence |
|---|---|---|
| `serde` (with `derive`) | Typed serialization/deserialization for story AST and external JSON DTOs | MIT OR Apache-2.0 |
| `serde_json` | Strict JSON parsing and machine-readable CLI/conformance JSON output | MIT OR Apache-2.0 |

No cryptography, ZIP/package verifiers, persistence signing, async runtimes, regex engines, GUI toolkits, or dynamic scripting dependencies are included in R1a.

---

## 2. Narrow Supported `declarative-story-v2` Subset (R1a)

R1a speaks the **exact `declarative-story-v2` JSON format** (`story_schema_version: 2`) without inventing a v3 format. Every undeclared or unsupported capability fails closed with `UnsupportedCapability`.

### Supported Capabilities in R1a
- `declarative_story_json` — rooms, items, aliases, scenery targets, `start_room`, `opening_lines`, `ended_lines`, `initial_inventory`, typed `flags` (`bool`, `int`, `str`; forbidding `_` and `$` prefixes).
- `declarative_lexicon_v1` (narrow R1a slice) — 0-arity and 1-arity creator verbs, conditions (`all`, `any`, `not`, `in_room`, `visited_room`, `has_item`, `item_in_room`, `item_absent`, `flag_is`, `flag_cmp`, `turn_cmp`, `resource_cmp`, `direct_is`), and effects (`set_flag`, `inc_flag`, `give_item`, `remove_item`, `place_item`, `move_player`, `say`, `end_game`, `modify_resource`, `set_resource`, `transaction`).
- `declarative_living_world_v1` (narrow R1a slice) — exit objects (`to`, `state: open|locked|hidden|disabled`, `when`, `blocked_text`), `unlock_exit`/`lock_exit`/`reveal_exit`/`hide_exit` effects, and named `endings`.
- `declarative_quartermaster_v1` (narrow R1a slice) — bounded integer `resources` (`initial`, `min`, `max`, `overflow_policy`, `underflow_policy`), `modify_resource`/`set_resource`, and atomic `transaction` blocks with deliberate rollback on rejection.
- `declarative_looking_glass_v1` (narrow R1a slice) — pure, zero-turn `Engine::observe()` (`&self`), `Engine::list_views()` (`&self`), and built-in read-only views (`status`, `inventory`, `help`).

### Explicitly Unsupported in R1a (Fail-Closed — Never Skipped Silently)
- `declarative_living_records_v1` (`records`, `record_actions`)
- `declarative_deductionist_v1` (`deductions`)
- `declarative_living_prose_v1` (`description_blocks`, `target_blocks`, `blocked_rules`)
- `declarative_audio_cues_v1` (`audio_cues`)
- Characters, dialogues, turn events, stackable items, equipment slots, authored Looking Glass views, and authenticated save persistence/migrations.

---

## 3. Core Semantic Guarantees

1. **Deterministic RNG (`SplitMix64`):**
   - Exact constants: `GAMMA = 0x9E37_79B9_7F4A_7C15`, `MIX1 = 0xBF58_476D_1CE4_E5B9`, `MIX2 = 0x94D0_49BB_1331_11EB`.
   - `next_u64(state: u64) -> (u64, u64)` uses wrapping 64-bit arithmetic matching Python `randomness.py` bit-for-bit.
   - `randbelow(state: u64, stop: u128) -> Result<(u64, u64), RngError>` accepts `1 <= stop <= (1u128 << 64)` using `u128` rejection bound `limit = (1u128 << 64) - ((1u128 << 64) % stop)` so the full `2^64` upper bound works without overflow or rounding.
   - **External JSON Integer Safety:** New Rust CLI/FFI/WASM DTOs serialize all `u64` seeds and RNG states as **decimal strings** (e.g. `"18446744073709551615"`) so JavaScript `Number` (`2^53 - 1`) never rounds them. The reference corpus test loader parses raw JSON `u64` numbers losslessly.
2. **Strict Bounded Parsing (Untrusted Content Boundary):**
   - Enforces `max_bytes`, `max_json_depth`, `max_json_nodes`, and **rejects duplicate JSON object keys** at every nesting level via a strict custom JSON parser/validator before AST compilation.
   - Rejects unknown root/entity keys, booleans masquerading as integers, invalid IDs, duplicate IDs, duplicate item placement, and broken references.
3. **Unified Action Execution Path:**
   - Typed `Action` enum (`Look`, `Move(String)`, `Inspect(String)`, `Take(String)`, `Drop(String)`, `Inventory`, `Help`, `Verb { raw, verb, target }`).
   - Both textual commands (`Engine::command(&str)`) and direct UI/structured actions (`Engine::execute(Action)`) converge on the exact same transactional execution pipeline.
4. **Transactional Atomicity & Rollback:**
   - `Engine::execute()` snapshots `GameState` before mutating.
   - Normal gameplay rejection (e.g. `underflow_policy = "reject"` inside a `transaction` or rule) rolls back all partial state changes atomically and returns structured rejection prose while advancing the turn.
   - Safety / budget errors (`EvaluationBudgetError`) roll back the entire turn including `turn` and `rng_state`.
   - Once `state.ended == true`, subsequent commands return the terminal reminder without advancing `turn` or mutating state.
5. **Pure Discovery-Filtered Observation:**
   - `Engine::observe(&self)` and `Engine::render_view(&self, view_id)` borrow `&self` immutably (compile-time purity guarantee), hide `hidden` exits, mask unvisited destination IDs/names as `None`, and never advance `turn` or `rng_state`.
6. **Unicode & Case Normalization:**
   - Text commands normalize whitespace (`split_whitespace().collect::<Vec<_>>().join(" ")`) and lowercase via Rust's Unicode-aware `str::to_lowercase()`, rejecting inputs exceeding `MAX_COMMAND_LENGTH` (1,024 chars). Known Unicode casefold vs. lowercase differences (e.g. German `ß`/`ss`) are documented for R2 `icu_casemap` review.

---

## 4. Reference Corpus v1 Coverage Plan (Honest Reporting)

| Corpus Suite (`fixtures/reference_corpus_v1/`) | R1a Status | Notes |
|---|---|---|
| `rng_vectors.json` | **SUPPORTED (100% pass target)** | All 6 seeds, `next_u64`, and `randbelow` verified bit-for-bit |
| `validation_cases.json` | **PARTIAL (explicit per-case reporting)** | Schema version, missing capability, broken exit reference, and unsupported-capability fail-closed checks run; full ENGINE-005 valid/record/deduction/prose cases reported `UNSUPPORTED_IN_R1A` |
| `observation_cases.json` | **UNSUPPORTED_IN_R1A** | Fixture declares `living_records`, `deductionist`, `living_prose` |
| `rollback_cases.json` | **UNSUPPORTED_IN_R1A** | Fixture declares `living_records`, `deductionist`, `living_prose` |
| `parser_unicode_cases.json` | **UNSUPPORTED_IN_R1A** | Fixture declares `living_records`, `deductionist`, `living_prose` |
| `persistence_cases.json` | **UNSUPPORTED_IN_R1A** | Persistence crypto explicitly deferred out of R1a |
| `errata_walkthroughs.json` | **UNSUPPORTED_IN_R1A** | Requires full ENGINE-005 (`records`, `deductionist`, `living_prose`) |
| **Portable Narrow R1a Fixture (`fixtures/narrow_r1a/beacon_tower.json`)** | **SUPPORTED — DIFFERENTIAL PYTHON + RUST** | Unrelated 4-room Lighthouse/Beacon Tower adventure exercising movement, inventory, flags, guarded exit, atomic resource transaction + rollback, deterministic RNG, terminal ending, failure/repeat paths, and pure observation — executed identically in both Python `2a358130` and Rust! |
