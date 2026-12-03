# Mission M1a Measurements, Commerce Proof & Limitations (`The Workshop`)

> **Caveat:** All binary sizes below are preliminary desktop Linux (`x86_64`) measurements for the experimental M1a core (`thinkbrain-core-exp-0`). They are **not** Android APK or browser WASM measurements (deferred to M2a).

## 1. Environment, Baseline & Dependencies

- **Baseline `main` Commit:** `5245d44685e8a3cf02bd1d2a7738eb87f5d405bec9e623e54efc1d4cffc20638` (M0 Consolidation, CI `#47134568553`)
- **Pinned Rust Toolchain (`rust-toolchain.toml`):** `rustc 1.100.1` (`rustfmt`, `clippy`)
- **Safety Policy:** `#![forbid(unsafe_code)]` in both `thinkbrain-core` and `thinkbrain-cli`
- **Dependencies:** Zero new external crates added (`Cargo.lock` remains at 20 external crates + 2 workspace crates)
- **Release Profile:** `opt-level = "z"`, `lto = true`, `codegen-units = 1`, `panic = "abort"`, `strip = true`

## 2. Optimized Release Footprint (vs. Stage 2 Baseline)

| Artifact | Stage 2 Baseline | Mission M1a | Delta |
| --- | ---: | ---: | ---: |
| Optimized CLI ELF (`target/release/thinkbrain`) | 614,408 B (600.0 KiB) | **666,824 B (651.2 KiB)** | +52,416 B (+51.2 KiB) |
| Optimized CLI ELF (`gzip -9`) | 290,839 B (284.0 KiB) | **312,099 B (304.8 KiB)** | +21,260 B (+20.8 KiB) |
| Unlinked core library (`libthinkbrain_core.rlib`) | 3,974,618 B (3.79 MiB) | **4,697,868 B (4.48 MiB)** | +723,250 B (+0.69 MiB) |

## 3. Validated Scenarios & Experimental Snapshot Compatibility (`thinkbrain-core-exp-0`)

> **Experimental snapshot & digest incompatibility:** `thinkbrain-core-exp-0` and `thinkbrain-snapshot-exp-0` remain unfrozen experimental formats. Introducing the tagged `Value` wire representation (`{"type":"int","value":"..."}`), `ActionDef` scope metadata, and strict canonical `DecimalI64` strings for snapshot `int` properties intentionally breaks compatibility with Stage 2 experimental snapshots and changes canonical `world_digest` values deterministically. Consistent with ADR-001's pre-release cutover policy, no legacy experimental-snapshot migration machinery is provided.

| World | Fixture | Canonical `world_digest` | Status |
| --- | --- | --- | --- |
| *Merchant's Stall* (new M1a commerce proof) | `fixtures/scenarios/merchants_stall.json` | `d110d309f98087c1de8367ed7323a8fb6f8398453b639bfadbea5d71518cf6d1` | Valid & qualified |
| *The Locked Door* | `fixtures/scenarios/locked_door.json` | `e4171188dbd1b61b45b00a45134fb05af2f1b9bc7b351d9eab742a0d2bc2011a` | Valid & qualified |
| *The Errant Record* | `fixtures/scenarios/errant_record.json` | `431a3f66e8fe276fed265bac053b22cf73fcc77921b2339663c73de1537b84ba` | Valid & qualified |
| *The Witness* | `fixtures/scenarios/the_witness.json` | `4b3d8e368db8299db56e13af5e9f97ab84169dc71608ad158d11827ac29ddd00` | Valid & qualified |
| *Old Mill Lock* | `fixtures/authoring_trial/trial_world.json` | `b164b62927ab2e77af487bbbd3eb83bc10909111530255f19842032a3b271709` | Valid & qualified |

## 4. Automated Test Coverage (`cargo test --workspace --locked`: 33 passed, 0 failed)

- **Unit tests (7):** SplitMix64 reference vectors, `randbelow` $2^{64}$ boundary, `DecimalU64`, `DecimalI64` full signed range (`i64::MIN..=i64::MAX`, $\pm(2^{53}+1)$) + strict non-canonical rejection, strict JSON limits & duplicate-key rejection.
- **M1a Workshop integration & negative tests (9 in `tests/m1a_workshop.rs`):**
  1. *Merchant's Stall* dynamic purchase proof: nonnegative prices, distinct buyer/seller, ownership check, dynamic `adjust_int_by_prop` transfer, exact total coin conservation, insufficient-funds diegetic refusal, recipient overflow diegetic refusal (`!tainted`), and room-scoped affordances.
  2. Atomic rollback & clamping hazard proof: buyer-first debit followed by recipient overflow rolls back buyer coins atomically and scrubs player refusal (`tainted == true`) while recording `int_overflow` in `StepReport.diagnostic`; negative price rejected at compile time; contrasting `clamp` world demonstrates why conserved balances must use `"reject"`.
  3. `prop_cmp_prop` (`lt`/`lte`/`gt`/`gte`) & `adjust_int_by_prop` (`add`/`sub`), absent 1-hop targets, extreme checked `i128` (`i64::MAX - i64::MIN`, `i64::MIN - i64::MAX`), multi-kind runtime `IncompatiblePropertyReference`, and compile-time type/mode validation.
  4. `rel_has_any` directed (`from` / `to`) and symmetric occupancy checks + compile-time validation (rejects both anchors, neither anchor, kind mismatch).
  5. Declarative parameter scopes (`ParamScope`): 40-item / 10-merchant world succeeds under default `max_candidates_per_action = 256` where unscoped fails; topological dependency ordering (`item` referencing `$seller`); unadvertised experimentation preserved (out-of-scope entity executes in `step()`); scope scanning metered by `max_predicate_evals_observe`.
  6. Compile-time cycle and self-reference rejection (`DiagnosticCode::CircularScope`).
  7. Hidden-action observation bypass (`discover_when: { "op": "false" }`): 20 items × 20 characters (400 pairs, exceeding default `max_candidates_per_action = 256` when `discover_when: true`) bypasses enumeration cleanly during `observe()`, advertises none of the hidden action's bindings, and permits valid explicit attempts through `Session::step()`.
  8. Diegetic `overflow_text`/`underflow_text` confidentiality: untainted bound refusal surfaces diegetic text; post-mutation (`set_prop`) and RNG (`roll_int`) bound refusals scrub to uniform `action_refused`; compile-time rejection of bound text with `"clamp"` policy, empty strings, or `> 256` bytes.
  9. Lossless `DecimalI64` across authoring inputs, `thinkbrain-snapshot-exp-0` export/restore (rejecting raw JSON numbers & non-canonical strings), and tagged `DebugInspection` / `Value` DTOs (`Int` vs `Text` unambiguous).
- **Stage 2 negative, security & invariant tests (13 in `tests/negative_and_invariants.rs`):** All preserved green.
- **Stage 2 scenario qualification tests (4 in `tests/scenarios_qualification.rs`):** All 4 worlds preserved green.

## 5. Remaining Limitations & Deferred Scope

1. **Bounded linear relation-scan cost (`rel_has_any`):** `RelStore::has_any_from` and `RelStore::has_any_to` scan that relation's edge set linearly—bounded by `max_mutable_edges` (default `2,048`) for mutable relations and `max_source_bytes` for immutable initial relations—and each invocation is metered against the shared predicate evaluation budget. No speculative secondary relation indexing is introduced in M1a; reverse indices remain a pure internal optimization if future worlds demonstrate a measured need.
2. **Linear per-kind scope scanning:** `ParamScope` currently filters each parameter's entity-kind list linearly in `O(N)` per bound outer tuple (metered by `max_predicate_evals_observe`). This eliminates Cartesian blowup for typical multi-parameter actions, while secondary relation reverse-indices can be added later without altering the schema.
3. **JS/WASM host responsibility for out-of-range integers:** Rust authoring inputs and `DecimalI64` deserialization accept raw JSON integers for ergonomic native/Rust authoring, but accepting a raw JSON integer in Rust cannot recover precision already lost in a JavaScript `Number`. JS/WASM hosts must serialize integers outside $\pm(2^{53}-1)$ as canonical decimal strings (`DecimalI64` / `DecimalU64`).
4. **Intentionally deferred to later milestones:**
   - **M1b:** `MediaCue` / deterministic presentation cues and richer authoring probes.
   - **M1c:** CLI creator ergonomics and authoring helpers.
   - **M2a:** Thin Android/WASM qualification host (now unblocked on signed `i64` by `DecimalI64`).
   - **M3+:** Packaging, publisher identity/key rotation, full Errata conversion, and storefront work.
