# Mission M1b Measurements, MediaCue Proof & 6-World Qualification (`The Relay`)

> **Caveat:** All binary sizes below are preliminary desktop Linux (`x86_64`) measurements for the experimental M1b core (`thinkbrain-core-exp-0`). They are **not** Android APK or browser WASM measurements (deferred to M2).

## 1. Environment, Baseline & Dependencies

- **Baseline `main` Commit:** `a1f5db4a54e4302a8106497075b07e6031aa0f5aa585f774a76e008df7ba6d51` (M1a merged, post-merge CI `#47145396711`)
- **Pinned Rust Toolchain (`rust-toolchain.toml`):** `rustc 1.100.1` (`rustfmt`, `clippy`)
- **Safety Policy:** `#![forbid(unsafe_code)]` in both `thinkbrain-core` and `thinkbrain-cli`
- **Dependencies:** Zero new external crates added (`Cargo.lock` remains at 20 external crates + 2 workspace crates)
- **Release Profile:** `opt-level = "z"`, `lto = true`, `codegen-units = 1`, `panic = "abort"`, `strip = true`

## 2. Optimized Release Footprint (Stage 2 → M1a → M1b)

| Artifact | Stage 2 | M1a | Mission M1b | Delta vs. M1a |
| --- | ---: | ---: | ---: | ---: |
| Optimized CLI ELF (`target/release/thinkbrain`) | 614,408 B (600.0 KiB) | 666,824 B (651.2 KiB) | **672,248 B (656.5 KiB)** | +5,424 B (+5.3 KiB) |
| Optimized CLI ELF (`gzip -9`) | 290,839 B (284.0 KiB) | 312,099 B (304.8 KiB) | **314,297 B (306.9 KiB)** | +2,198 B (+2.1 KiB) |
| Unlinked core library (`libthinkbrain_core.rlib`) | 3,974,618 B (3.79 MiB) | 4,697,868 B (4.48 MiB) | **4,847,572 B (4.62 MiB)** | +149,704 B (+0.14 MiB) |

## 3. Six Qualified Micro-Worlds (`thinkbrain-core-exp-0`)

> **Digest stability check:** Canonical digests for the four unchanged Stage 2 worlds remain bit-for-bit identical to M1a. *Merchant's Stall* updated deterministically with M1b playful experimentation actions and cues; *The Relay Tape* is new.

| # | World | Fixture | Canonical `world_digest` | Status |
| :---: | --- | --- | --- | --- |
| 1 | *The Locked Door* | `fixtures/scenarios/locked_door.json` | `e4171188dbd1b61b45b00a45134fb05af2f1b9bc7b351d9eab742a0d2bc2011a` | Qualified |
| 2 | *The Errant Record* | `fixtures/scenarios/errant_record.json` | `431a3f66e8fe276fed265bac053b22cf73fcc77921b2339663c73de1537b84ba` | Qualified |
| 3 | *The Witness* | `fixtures/scenarios/the_witness.json` | `4b3d8e368db8299db56e13af5e9f97ab84169dc71608ad158d11827ac29ddd00` | Qualified |
| 4 | *Old Mill Lock* | `fixtures/authoring_trial/trial_world.json` | `b164b62927ab2e77af487bbbd3eb83bc10909111530255f19842032a3b271709` | Qualified |
| 5 | *Merchant's Stall* (extended Secret-style probe) | `fixtures/scenarios/merchants_stall.json` | `7c0c9e53971bcf3967e7c5183459f084485b917647bca6d9e01301501cfe220e` | Qualified |
| 6 | *The Relay Tape* (new Energy-style probe) | `fixtures/scenarios/the_relay_tape.json` | `dcd97c12d7a3d1d13a168be350a7ae1498a0a81ef49666e301a74a20307b66ad` | Qualified |

## 4. Transactional `MediaCue` Contract Summary

- **Schema:** `{ "op": "emit_cue", "asset_id": "<lower_id>", "channel": "sfx"|"ambience"|"music"|"voice"|"image", "alt_text": "<template>" }`.
- **Security & accessibility invariants:**
  - `asset_id` is strictly validated as `[a-z][a-z0-9_]{0,63}` (no URLs, paths, spaces, or host commands).
  - `channel` is a closed 5-variant presentation enum (`MediaChannel`).
  - `alt_text` is mandatory, non-empty after trimming, `<= 512` UTF-8 bytes (raw and rendered), and rejects ASCII control characters.
- **Transactional ordering & budgets:**
  - Emitted cues are buffered provisionally and released only on `StepOutcome::Committed` (each carrying its 0-based `order` relative to all committed `narrative` lines and `media_cues`, reconstructable via `StepOutcome::ordered_outputs()`).
  - Any refusal, error, or budget exhaustion discards all provisional cues completely.
  - Both cue count (`Limits::max_media_cues_step`, default `16`) and byte output (`asset_id` + `channel` + rendered `alt_text` under `Limits::max_narrative_bytes`) are enforced in `StepBudget`.

## 5. Automated Test Coverage (`cargo test --workspace --locked`: 37 passed, 0 failed)

- **Unit tests (7):** SplitMix64 vectors, `randbelow` $2^{64}$, `DecimalU64`, `DecimalI64`, strict JSON parser limits.
- **M1a Workshop tests (9 in `tests/m1a_workshop.rs`):** All preserved green (commerce conservation, rollback, clamping hazard, `prop_cmp_prop`, `adjust_int_by_prop`, `rel_has_any`, `ParamScope`, `discover_when: false` bypass, diegetic bound confidentiality, `DecimalI64`).
- **M1b Relay tests (4 in `tests/m1b_relay.rs`):**
  1. Extended *Merchant's Stall*: playful scoped `ring_counter_bell`, unadvertised `haggle_secret` & `tinker_combine` without affordance explosion, cue emission & ordering, cue discard on refusal, and exact coin conservation (`170`).
  2. *The Relay Tape*: environmental state & `rel_has_any` deck occupancy, contextual dialogue recall (`talk_to_maren`) without bespoke dialogue subsystems, deterministic interleaved output ordering across rules + `becomes_true` trigger + ending, accessible text-only play, complete cue rollback on overflow (`overdrive_relay`) and occupied-deck refusal, and midpoint snapshot export/restore deterministic continuation (including RNG).
  3. Compile-time negative matrix: rejects URLs, path traversal, commands, invalid identifiers, unsupported channels, missing/blank/over-length/control-character `alt_text`, and unknown keys.
  4. Runtime budget & rollback negative matrix: `max_media_cues_step`, `max_narrative_bytes` cue byte accounting, tainted RNG + cue + overflow rollback & scrubbing, blank rendered template `alt_text`, and >512-byte rendered template `alt_text`.
- **Stage 2 negative, security & invariant tests (13 in `tests/negative_and_invariants.rs`):** All preserved green.
- **Stage 2 scenario qualification tests (4 in `tests/scenarios_qualification.rs`):** All 4 worlds preserved green.

## 6. Remaining Limitations & Recorded M2/M3 Follow-Ups

1. **Host-side media resolution & playback (outside core by design):** `thinkbrain-core` emits declarative `MediaCue` records only; asset packaging, integrity verification, audio decoding, playback, and image rendering belong to M4 `.tbp` / host Reader layers (never the core).
2. **Recorded M2/M3 follow-ups (explicitly not implemented in M1b):**
   - **Canonical `DecimalU64` symmetry:** Align `DecimalU64` snapshot restore parsing with `DecimalI64`'s strict canonical rules (rejecting leading zeros such as `"007"`) before v1.0 format freeze.
   - **Separate Rust save namespaces:** Use distinct storage namespaces/filenames for Rust saves on Android/web hosts so pre-release prototype saves remain untouched without migration machinery.
   - **Parameter-independent guard hoisting:** Evaluate parameter-free outer clauses of `allow_when` / `discover_when` once before parameter enumeration in `observe()` where justified by larger multi-chapter worlds.
3. **Intentionally deferred out of M1b:** M1c CLI ergonomics (`observe` full rendering, readable `run`, interactive `play`), M2 Android/WASM qualification, `.tbp` packaging, and storefront work.
