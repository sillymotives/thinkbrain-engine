# BABEL-001 (Babel I): Provisional N Exact-Route Expansion (2,048 -> 4,096)

**Status:** Draft evidence and implementation for independent review (no merge, default change, Core change, or format freeze).
**Branch:** `feat/babel-001-expand-n` (based on PR #61 `exp/clean-slate-open-horizon` @ `648de320aff8e3b72dc5a40c808f3ee5eafe48d4a28643cacbb730c44d4faee4`).
**Environment:** Local Linux x86_64 desktop, pinned `rustc 1.100.1`, `[profile.release]` (`opt-level = "z"`, LTO, `codegen-units = 1`), exact counting global allocator in a scratch copy (candidate `#![forbid(unsafe_code)]` untouched). Desktop measurements are evidence, not device/WASM qualification.

## 1. Change Summary

- Raised `AliasLimits::for_admission(AdmissionLimits::expanded()).max_routes` from `2_048` to `4_096` in `crates/thinkbrain-cli/src/text.rs`.
- Retained `max_bytes: 1 MiB` (`1_048_576` B), `max_nodes: 131_072`, `MAX_ROUTES_PER_PHRASE: 1_024`, `MAX_INPUT_BYTES: 256`, `MAX_REFERENCES: 16`, strict JSON depth `12`, and `MAX_MATCH_WORK: 16_384`.
- Preserved conservative S defaults (`1_024` routes, `512 KiB`, `65_536` nodes) and `workshop_open_horizon` (`8_192` routes, `4 MiB`, `524_288` nodes).
- Zero changes to `thinkbrain-core`, `ExecutionBudgets`, `PersistenceParameters`, snapshot format, or `execution_profile_id`.
- Extended `text::capacity_tests::selected_expanded_and_horizon_route_limits_are_bounded` to assert:
  - exact conservative default values and refusal of expanded inputs,
  - identical `world_digest` and `execution_profile_id` across conservative and expanded admission,
  - admission and deterministic resolution at `4,096` exact routes (first, middle, last indices) and refusal at `4,097`,
  - `MAX_ROUTES_PER_PHRASE` (`1,024`) refusal at `1,025`,
  - exact `1 MiB` byte boundary and `131,072` node boundary refusal,
  - identical `4,096` / `4,097` exact-route boundary enforcement on `thinkbrain-text-exp-1` sidecars.

## 2. Measured Performance & Memory (Release, Counting Allocator)

Each preparation case ran 3 repetitions (median wall time reported; peak/retained heap exact and deterministic across repetitions). Resolution timings ran 5 passes over representative query sets after 1 warmup pass (1,000+ lookups per case). Real *Secret* #67 (`adedc43:fixtures/second_pint/{secret,aliases}.json`) was measured read-only without modifying shared fixtures.

| Case | Alias bytes | Status | Prep med (ms) | Adapter peak (MiB) | Adapter retained (MiB) | Resolve mean (µs) | Resolve p50 (µs) | Resolve p95 (µs) | Resolve max (µs) |
| --- | ---: | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `synth_1024_S` (conservative) | 100,351 | ok | 7.73 | 1.82 | 1.23 | 1.18 | 1.18 | 1.27 | 1.48 |
| `synth_2048_N` (prior N) | 201,727 | ok | 8.74 | 3.14 | 2.46 | 1.17 | 1.15 | 1.25 | 16.24 |
| `synth_4096_N_compact` | 404,479 | ok | 15.25 | 5.78 | 4.91 | 1.33 | 1.10 | 2.07 | 14.20 |
| `synth_4096_N_pretty` | 613,391 | ok | 21.41 | 5.78 | 4.91 | 1.37 | 1.34 | 1.53 | 2.75 |
| `synth_4096_N_heavy_compact` | 658,431 | ok | 26.57 | 5.89 | 5.02 | 0.87 | 0.85 | 0.89 | 19.32 |
| `synth_4096_N_heavy_pretty` | 1,002,511 | ok | 27.47 | 5.89 | 5.02 | 1.32 | 1.41 | 1.56 | 3.62 |
| `synth_4097_N_over_routes` | 404,578 | refused (`route count`) | 11.51 | 3.57 | 0.00 | — | — | — | — |
| `synth_1MiB+1_N_over_bytes` | 1,048,577 | refused (`payload size`) | 0.001 | 0.00 | 0.00 | — | — | — | — |
| `synth_dense_1024_same_phrase` | 85,077 | ok | 3.94 | 1.50 | 0.91 | 65.14 | 64.09 | 72.73 | 129.44 |
| `secret_67_real_1827_N` (#67 oracle) | 285,032 | ok | 31.33 | 9.14 | 1.92 | 2.16 | 2.05 | 2.66 | 41.11 |
| `secret_67_scaled_4096_pretty_N` | 636,459 | ok | 39.55 | 11.70 | 4.29 | 2.42 | 2.24 | 3.38 | 66.64 |
| `secret_67_scaled_4096_compact_N` | 412,937 | ok | 36.98 | 11.70 | 4.29 | 2.27 | 2.08 | 3.03 | 99.56 |
| `errata_exact_1002_S` | 95,919 | ok | 15.71 | 3.27 | 1.04 | 3.06 | 2.56 | 5.25 | 43.90 |
| `errata_grammar_exp1_S` | 28,885 | ok | 5.32 | 2.41 | 0.24 | 3.31 | 3.15 | 4.55 | 47.39 |

**Combined `play-text` preparation on *Secret* #67** (`author=545,380 B`, lowered `core=557,975 B`, `aliases=285,032 B`, 1,827 routes, `emit_core` + `compile_world_bytes_with_limits` + `Adapter::compile_with_limits` + `Session::new`): **156.38 ms**, **14.37 MiB peak heap**, **6.54 MiB retained heap**.

## 3. Bottlenecks Observed & Proposed Remedies

1. **Full `serde_json::Value` DOM re-parse of the emitted Core world during `Adapter::compile_with_limits`:**
   - **Evidence:** Against tiny `curiosity_workshop`, 2,048 routes peak at `3.14 MiB` (`8.74 ms`). Against *Secret* #67's `557,975 B` lowered Core, 1,827 routes peak at `9.14 MiB` (`31.33 ms`) — roughly **~7 MiB of transient peak heap and ~23 ms** come purely from `let world: Value = serde_json::from_slice(core)` building a full untyped DOM of every rule, predicate, and prose string just to inspect `world_id`, `entities[i].{id, kind}`, and `actions[i].{id, params}`.
   - **Proposed remedy (Babel II / follow-up):** Deserialize a narrow typed declaration projection struct (`CoreDecl { world_id, entities, actions }`) instead of `serde_json::Value`, skipping rule bodies and prose completely. Zero Core changes required.
2. **Double parsing of the alias sidecar:**
   - **Evidence:** `Adapter::compile_with_limits` runs `parse_strict_json` (validating bytes, depth, nodes, duplicate keys), drops the tree, and then parses `aliases` a second time with `serde_json::from_slice`. For 4,096 pretty-printed heavy routes (`1,002,511 B`), this adds ~10–15 ms of avoidable parse work and ~3.57 MiB rejection peak on `4,097` routes.
   - **Proposed remedy:** Deserialize directly from the validated `JsonVal` (or check route counts before typed deserialization) so strict JSON is walked once.
3. **1 MiB byte ceiling vs. heavy pretty-printed exact routes (not currently blocking):**
   - **Evidence:** *Secret* #67 averages `156.0 B/route` pretty-printed (`5.41` JSON nodes/route). Scaling that shape to `4,096` routes uses `636,459 B` (`60.7%` of 1 MiB) and ~22,160 nodes (`16.9%` of 131,072). However, pretty-printed heavy routes with explicit `requires_visible` reach `1,002,511 B` (`95.6%` of 1 MiB) at `4,096` routes (`658,431 B` compact).
   - **Recommendation:** Retain `1 MiB` for now; address route bloat via Babel II compositional grammar (which already cut Errata's retained adapter memory 4.3× from `1.04 MiB` to `0.24 MiB` and source size 3.3× from `95.9 KiB` to `28.9 KiB`).
4. **Resolution latency is not a bottleneck:**
   - Ordinary exact-route lookup at `4,096` routes runs in **1.1–2.2 µs p50** (`< 3.5 µs` p95). Even the adversarial `1,024`-route single-phrase fanout cap (`MAX_ROUTES_PER_PHRASE`) resolves in **64 µs p50** (`72.7 µs` p95).

## 4. Not Measured / Not Claimed

- Android arm64 (Pixel or constrained 3 GB emulator) and browser WASM memory/page retention are not measured here; this remains a provisional development envelope, not a qualified Reader tier.
