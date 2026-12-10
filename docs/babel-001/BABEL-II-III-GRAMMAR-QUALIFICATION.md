# BABEL-001 (Babel II & III): Compositional Grammar & Secret #67 Qualification

**Status:** Draft design, implementation, and qualification evidence for independent review (no merge, default change, Core change, or format freeze).
**Branch:** `feat/babel-001-grammar` (stacked on Babel I `feat/babel-001-expand-n` @ `a62176767e33ae44c1ec38dbef418d3b0c6ffa2a18a2badabe0ad62657990e4c`).
**Environment:** Local Linux x86_64 desktop, pinned `rustc 1.100.1`, `[profile.release]` (`opt-level = "z"`, LTO, `codegen-units = 1`), exact counting global allocator in a scratch copy (`#![forbid(unsafe_code)]` preserved on the candidate). Desktop numbers are measured evidence, not Android/WASM device qualification.

---

## 1. Babel II: Domain-General Grammar Improvements

All changes live strictly inside the creator-side text adapter (`crates/thinkbrain-cli/src/text.rs` and `crates/thinkbrain-cli/src/text/grammar.rs`). Zero changes to `thinkbrain-core`, `ExecutionBudgets`, `PersistenceParameters`, snapshots, or shared adventure fixtures. Both `thinkbrain-text-exp-0` and existing `thinkbrain-text-exp-1` sidecars (including *Errata*) remain accepted unchanged.

### 1.1 Review of Prior `exp-1` Against Secret #67's 1,827 Routes

Inspecting PR #67's `fixtures/second_pint/aliases.json` (`adedc43`, 1,827 exact routes across 65 actions) revealed four concrete structural gaps in prior `thinkbrain-text-exp-1`:

1. **No reusable verb/phrase sets or optional tokens:** Verb synonyms (`pet`/`pat`/`stroke`, `poke`/`prod`, `inspect`/`examine`/`look at`, `speak`/`talk`/`chat` ± `to`, `sit` ± `on`) and optional articles (`the`, appearing in 232 routes) forced linear or multiplicative duplication across actions.
2. **No zero-parameter patterns or match-only slots:** Actions with `params = {}` (`steal_dignity`: 69 routes, `use_boot_bartender`: 54, `speak_beasts_in_den`: 48, `use_sword_bartender`: 36, `inspect_bartender`: 18) or partially fixed targets (`give_impossible`: 150 routes where `impossible_drink` is a visibility prerequisite, not a parameter) could not use compositional patterns at all.
3. **No authored combination restrictions or explicit fallback precedence:** General 2-slot actions (`use_item_scenery`: 218 routes / 131 curated pairs, `rub_item_scenery`: 210 routes / 122 pairs) coexist with dedicated special interactions (`ignite_cask`, `use_boot_surface`, `use_key`). Without per-slot filters, pair filters, or explicit opt-in fallback precedence, combining general patterns with special routes produced `Resolution::Ambiguous`.
4. **Transient Core DOM overhead (Babel I Bottleneck #1):** `Adapter::compile_with_limits` parsed the entire emitted Core JSON into an untyped `serde_json::Value` DOM (~7 MiB peak heap and ~23 ms on Secret #67) merely to read `world_id`, entity IDs/kinds, and action parameter schemas.

### 1.2 General-Purpose Primitives Added

| Capability | Mechanism in `thinkbrain-text-exp-1` | Compile-Time & Runtime Safety |
| --- | --- | --- |
| **Reusable verb/phrase groups** | Optional top-level `"phrases": { "name": [...] }`, referenced via `@name` in templates | Max `256` groups, `64` variants/group, `2` `@` refs/template, no nested template syntax (acyclic). |
| **Multi-template & optional literals** | `"templates": [...]` (alternative to `"template"`) and explicit `[word]` optional tokens | Max `2` `[word]` per template, `128` expanded templates/pattern, `4,096` total compiled patterns; zero hardcoded language rules. |
| **Compact noun lexicons** | `{"entity": "...", "phrases": [...]}` alongside `{"phrase": "...", "entity": "..."}` | Mutually exclusive `phrase`/`phrases`; all entities validated against Core; max `8,192` lexicon bindings. |
| **Typed fixed bindings & match-only slots** | Optional `"bindings": { ... }` + non-parameter `{slot}` declared in `"slots"` with non-empty `allow` | Bound slots + fixed bindings must cover all Core params with exact kinds; match-only slots enforce observation visibility without leaking hidden entities; 0-slot templates index into `O(log N)` exact lookup. |
| **Authored combination restrictions** | Per-slot `"slots": { "<s\>": { "allow" | "exclude": [...] } }` and 2-slot `"allow_pairs"` / `"exclude_pairs"` | Mutually exclusive allow/exclude; validated against Core entity kinds; pair checks run in `O(log K)` (`BTreeMap<String, BTreeSet<String>>`) under `MAX_MATCH_WORK`; max `1,024` pair rules/pattern. |
| **Room/context-scoped resolution** | Existing `"requires_visible"` (all) + optional `"requires_any_visible"` (at least one) | Observation-only (`Observation::affordances` + `EntityList` items); total references `<= 16`; zero hidden-state inspection. |
| **Explicit precedence & ambiguity** | Optional `"fallback": true` (default `false`) | Default `fallback: false` preserves ambiguity competition between exact routes and patterns (`Resolution::Ambiguous`). `fallback: true` resolves only when no visible primary route/pattern matched; hidden primary targets never shadow a visible fallback; two visible fallbacks still return `Resolution::Ambiguous`. |
| **Streaming Core declaration read** | Typed `CoreWorldDecl` projection in `text.rs` | Skips Core rules, predicates, effects, views, triggers, and prose during adapter compilation; shared with `Grammar::compile`. |

---

## 2. Babel III: Qualification Against Secret #67 Oracle

The current Secret sidecar (`adedc43:fixtures/second_pint/{secret,aliases}.json`, read-only oracle; no shared fixtures modified) was factored into a compositional `thinkbrain-text-exp-1` sidecar using only the general primitives above, while leaving one-off and quirky commands (including movement, special verbs, and `use_key` door overrides) as exact `routes`.

### 2.1 Measured Counts & Representation Sizes

| Metric | Secret #67 Exact Oracle (`exp-0`) | Secret #67 Factored Grammar (`exp-1`) | Change |
| --- | ---: | ---: | --- |
| Exact `routes` count | 1,827 | **206** | **-88.7%** (fits conservative S `1,024`) |
| Compositional `patterns` (source / compiled) | 0 / 0 | **31 / 216** (`117` 0-slot, `68` 1-slot, `31` 2-slot) | 5.3% of `4,096` compiled-pattern cap |
| Reusable `phrases` groups / variants | 0 / 0 | **15 / 70** | 5.9% of `256` group cap |
| `lexicon` entities / `(phrase, entity)` bindings | 0 / 0 | **48 / 83** | 1.0% of `8,192` lexicon cap |
| Sidecar source size (pretty-printed) | 285,032 B | **66,262 B** | **4.30× smaller** (6.3% of 1 MiB) |
| Sidecar source size (compact JSON) | ~180 KiB | **35,710 B** | **7.98× smaller** than pretty exact |
| Strict JSON nodes | 9,880 | **2,637** | **3.75× fewer** (2.0% of 131,072) |

### 2.2 Measured Memory, Preparation Time & Resolution Performance (Release, Counting Allocator)

3 repetitions for preparation (median ms; peak/retained heap exact and identical across repetitions), 5 passes after 1 warmup pass across all 1,658 unique Secret phrases (8,290 lookups/case) and all 1,002 Errata phrases (5,010 lookups/case).

| Case | Sidecar bytes | Admission | Prep med (ms) | Adapter peak (MiB) | Adapter retained (MiB) | Resolve mean (µs) | Resolve p50 (µs) | Resolve p95 (µs) | Resolve max (µs) |
| --- | ---: | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| *Baseline (Babel I, before `CoreWorldDecl`):* `secret_67_exact_1827_N` | 285,032 | N | 31.33 | 9.14 | 1.92 | 2.16 | 2.05 | 2.66 | 41.11 |
| `secret_67_exact_1827_N` (with `CoreWorldDecl`) | 285,032 | N | **10.46** | **2.15** | 1.92 | 2.60 | 2.28 | 4.10 | 17.97 |
| `secret_67_grammar_pretty_N` | 66,262 | N | **4.11** | **0.51** | **0.45** | 3.16 | 2.80 | 6.08 | 17.07 |
| `secret_67_grammar_compact_N` | 35,710 | N | **3.92** | **0.51** | **0.45** | 4.10 | 3.89 | 6.84 | 17.58 |
| `secret_67_grammar_compact_S` | 35,710 | S (conservative) | **3.50** | **0.51** | **0.45** | 3.16 | 2.88 | 5.44 | 22.09 |
| *Baseline (Babel I):* `errata_exact_1002_S` | 95,919 | S | 15.71 | 3.27 | 1.04 | 3.06 | 2.56 | 5.25 | 43.90 |
| `errata_exact_1002_S` (with `CoreWorldDecl`) | 95,919 | S | **3.70** | **1.15** | 1.04 | 2.08 | 1.93 | 3.29 | 13.10 |
| *Baseline (Babel I):* `errata_grammar_exp1_S` | 28,885 | S | 5.32 | 2.41 | 0.24 | 3.31 | 3.15 | 4.55 | 47.39 |
| `errata_grammar_exp1_S` (with `CoreWorldDecl`) | 28,885 | S | **1.56** | **0.29** | 0.25 | 2.71 | 2.62 | 3.54 | 13.22 |

**Net effect on Secret #67 (Babel I exact -> Babel II factored grammar):**
- Preparation time: `31.33 ms -> 4.11 ms` (**7.6× faster**).
- Adapter peak heap: `9.14 MiB -> 0.51 MiB` (**17.9× lower**).
- Adapter retained heap: `1.92 MiB -> 0.45 MiB` (**4.3× lower**).
- Command resolution: **`2.80 µs` p50 / `6.08 µs` p95** (vs `2.05 / 2.66 µs` exact — still >15,000× faster than the 100 ms UX target).

### 2.3 Regression Oracle Parity, Room-Scoped Resolution & Adversarial Inputs

- **All-5-rooms Secret #67 parity run:** Exercised `tavern`, `root_cellar`, `forest_path`, `cave_entrance`, and `cave_chamber` (Beast Den, including post-`pound_chest` beasts-absent state) across **26 distinct visibility checkpoints** (`43,498` total phrase × state checks covering all `1,658` unique oracle phrases + `15` invalid/negative/reserved phrases):
  - **9,004 / 9,004** matched non-`Unknown` oracle resolutions agreed bit-for-bit (`event_mismatches = 0`).
  - **0** negative/invalid/hidden-target mismatches (`neg_mismatches = 0`).
  - **0** session state mutations across all `43,498` resolution calls (verified by `export_snapshot_json()` byte equality before and after every checkpoint).
  - **14** distinct benign synonym generalizations where the hand-written flat oracle had omitted a valid synonym (`examine/pat/prod/stroke stone` on `den_stone`, `taste darkness` on `den_darkness`, `taste/use coin/use boot/use map/use sword on door` on `cellar_door`). Every single one targeted an observation-visible entity with an eligible Core action.
  - **Room-scoped finding:** `speak_beasts_in_den` demonstrated why **both** entity-bound match slots (`slots.allow`, requiring the entity to be visible) and reusable 0-slot phrase groups (`@speak @beast_den_nouns` + `requires_visible: ["den"]`) are needed: in `cave_chamber` after `pound_chest`, `beasts` leave visibility while `den` remains visible so the player can still speak into the empty den.
- **Adversarial input resolution** (7 hostile inputs × 200 reps = 1,400 calls on factored Secret #67: 252-byte repeated `"use "`, multi-`"on"` split bomb, non-existent hidden targets, 26-token unknown phrase, mixed-case/whitespace, embedded NUL byte, 300-byte over-length input):
  - **`3.65 µs` p50 / `12.68 µs` p95 / `23.76 µs` max**, all cleanly handled or refused without state mutation.
  - Unit tests additionally verify work-budget exhaustion (`MAX_MATCH_WORK = 16,384`) refuses atomically (`Resolution::Unknown`), and malformed declarations (recursive `@` groups, expansion overflow, mixed `allow`/`exclude`, pair rules on 1-slot patterns, unused slot specs, duplicate fixed bindings) fail closed at compile time.
- **Compatibility with existing adventures:** Full workspace test suite passes unchanged — including *Errata* (124/124 walkthrough checkpoints bit-for-bit identical between exact and compositional grammar + all 4 endings), *Curiosity Workshop* (plus new end-to-end CLI `play-text` Babel II test), *Second Pint* / *Last Orders*, and all six M1/M2 micro-worlds.

---

## 3. Measured vs. Projected Capacity & Recommendations for N

- **Measured:**
  - *Secret* #67 currently uses `1,827` exact routes (`285 KiB`, `9,880` nodes) in flat `exp-0`, or `206` exact routes + `31` patterns (`66 KiB` pretty / `36 KiB` compact, `2,637` nodes, `0.51 MiB` peak, `0.45 MiB` retained) in Babel II `exp-1`.
  - Babel I's expanded N (`4,096` exact routes, `1 MiB`, `131,072` nodes) handles `4,096` Secret-shaped exact routes in `636 KiB` pretty (`413 KiB` compact) and `4.29 MiB` retained.
- **Projected (not measured; depends on remaining Secret dialogue & catalogue encoding):**
  - If *Secret* migrates the rest of its ~803-row interaction catalogue as flat exact routes, total routes could land around **2,500–3,800** (~400–600 KiB pretty) — comfortably inside Babel I's **4,096 exact routes / 1 MiB** envelope.
  - If *Secret* adopts Babel II compositional grammar, the complete game is projected to need roughly **~300–500 exact routes + ~40–60 patterns** (<120 KiB pretty, <1 MiB retained heap) — leaving massive headroom even well below 1 MiB.
- **Recommendations for provisional N:**
  1. **Keep provisional N at `4,096` exact routes / `1 MiB` text source / `131,072` text JSON nodes** (no further increase needed now).
  2. **Do not raise `MAX_ROUTES_PER_PHRASE` (`1,024`) or `MAX_MATCH_WORK` (`16,384`)** — Secret #67's max routes per phrase is `5` (`sit floor` across 5 rooms), and factored resolution uses a tiny fraction of `MAX_MATCH_WORK`.
  3. **Coordinate with Kai on PR #67** before factoring `fixtures/second_pint/aliases.json`, keeping the flat exact file as a regression oracle (just like *Errata*'s `aliases.json` vs `grammar.json`).
  4. **Device/WASM qualification remains outstanding** (Pixel arm64, constrained 3 GB Android emulator, browser WASM page retention) on the Reader gate.
