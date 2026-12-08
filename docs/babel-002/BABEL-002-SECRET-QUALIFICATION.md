# MISSION BABEL-002 (Agent III: Linguist) — Secret LO-005k (1,903-Route) Compositional Grammar Candidate

**Status:** Separately reviewable grammar candidate & qualification evidence for Kai's integration (no edits to Secret's authoritative source `fixtures/second_pint/{secret,aliases}.json`; no merge, Core change, or format freeze).
**Branch:** `feat/babel-002-secret-grammar` (based on `feat/babel-001-grammar` #72 @ `a1278f92778eed8af0af58b851f5e8d149db31ed33936417d760f86e083fcd14`).
**Oracle Verified Against:** PR #67 `feat/last-orders-n-green-grass` (`LO-005k`) @ `8c0882411b45dd4e8f853a7e3b1c85659f014f0f2bff5eafb83fc8072f3f9e13` (`1,903` exact routes, `83` actions, `1,734` unique normalized phrases, `298,843` bytes, `10,320` JSON nodes).
**Candidate Artifact:** [`docs/babel-002/secret_lo005k_grammar.json`](secret_lo005k_grammar.json).

---

## 1. Delta from Previous 1,827-Route Oracle (`adedc43` → `8c088241`)

- `+76` new routes (`1,827 → 1,903`), `0` removed, `0` modified, `0` phrase collisions (`1,658 → 1,734` unique normalized phrases).
- `+18` new actions (`65 → 83`), `0` new entities/rooms/views/endings (`119` entities, `5` rooms).
- Five new command families added in `LO-005k`:
  1. `use_portable_character` (25 routes, 15 of 21 portable-item × character pairs; 6 owned by existing special handlers `use_on`, `use_sword_bartender`, `use_boot_bartender`, `use_boot_beasts`).
  2. `rub_portable_character` (21 routes, 13 of 21 pairs; 4 owned by special handlers and 4 unauthored/Core-rejected — note the asymmetry where `(torch, beasts)` and `(beast_drink, beasts)` use `use_on` for `use` but `rub_portable_character` for `rub`).
  3. Portable item × bartender face (`use_portable_bartender_face`: 4 routes; `rub_portable_bartender_face`: 3 routes; `requires_visible: ["bartender"]`).
  4. Abstract coin / drink / mug × character & bartender face (15 routes across 9 actions).
  5. Standalone bartender face actions (`sit_bartender_face`, `inspect/poke/kick/pet_bartender_face`, and extending `lick_bartender` with `lick/taste bartender face`; 8 routes).

All 76 new routes factored cleanly using existing lexicon entries (0 new lexicon phrases needed) and explicit `exclude_pairs` on `use_portable_character` (6 excluded pairs) and `rub_portable_character` (8 excluded pairs), keeping them strictly disjoint from both special handlers and Core `reject` branches without relying on `fallback` hacks.

---

## 2. Measured Sizes, Memory & Resolution Performance

Release build (`[profile.release]`, pinned `rustc 1.100.1`, local Linux x86_64 desktop, exact counting global allocator in a detached scratch copy; 3 prep reps median, 5 resolution passes × all 1,734 unique normalized phrases = 8,670 lookups/case). Desktop measurements are evidence, not Android/WASM device qualification.

| Metric | Exact Oracle (`8c088241`, `exp-0`) | Factored Grammar (`secret_lo005k_grammar.json`, `exp-1`) | Change |
| --- | ---: | ---: | --- |
| Exact `routes` count | 1,903 | **199** | **-89.5%** (fits conservative S `1,024`) |
| Compositional `patterns` (source / compiled) | 0 / 0 | **44 / 238** (`129` 0-slot, `76` 1-slot, `33` 2-slot) | 5.8% of `4,096` cap |
| Reusable `phrases` groups / variants | 0 / 0 | **15 / 70** | 5.9% of `256` cap |
| `lexicon` entities / `(phrase, entity)` bindings | 0 / 0 | **48 / 83** | 1.0% of `8,192` cap |
| Sidecar source bytes (pretty / compact) | 298,843 B | **69,664 B** / **37,429 B** | **4.29×** / **7.98× smaller** |
| Strict JSON nodes | 10,320 | **2,759** | **3.74× fewer** (2.1% of 131,072) |
| Adapter prep time (med, ms) | 8.40 ms | **3.69 ms** (pretty) / **3.65 ms** (compact S) | **2.28× faster** |
| Adapter peak heap (MiB) | 2.23 MiB | **0.54 MiB** | **4.13× lower** |
| Adapter retained heap (MiB) | 2.01 MiB | **0.47 MiB** | **4.28× lower** |
| Resolve latency (mean / p50 / p95 / max µs) | 1.58 / 1.51 / 1.95 / 11.26 µs | **2.87 / 2.67 / 4.02 / 13.91 µs** | <0.005 ms p95 |

---

## 3. All-5-Rooms Regression Oracle Parity & Locality Proof

Exercised all 5 rooms (`tavern`, `root_cellar`, `forest_path`, `cave_entrance`, `cave_chamber`) across **26 distinct visibility checkpoints** (including absent bartender in cellar, unseen raiders in forest, uncarried items in room, and post-`pound_chest` beasts-absent den):

- **Total phrase × state checks:** `45,422` (`1,734` unique oracle phrases + `13` negative/absent-character/Core-rejected/reserved probes × `26` checkpoints).
- **Matched non-`Unknown` oracle resolutions:** **9,279 / 9,279** (`event_mismatches = 0`).
- **Negative & absent-character checks:** **`neg_mismatches = 0`** (including `use map on bartender` in `root_cellar` → `Unknown`, `use mug on bartender face` → `Unknown`, and all 4 unauthored `rub_portable_character` pairs → `Unknown`).
- **State integrity:** `0` state mutations across all `45,422` resolution calls (verified via `export_snapshot_json()` byte equality before and after every checkpoint).
- **Benign generalizations:** `14` distinct visible scenery synonyms (unchanged from Babel-001; **0 new generalizations** from `LO-005k`'s 76 added routes).

---

## 4. Authoring Simplification Observations (for Kai)

1. **Disjoint `exclude_pairs` vs. `fallback: true`:** For dense partial matrices with Core `reject` catch-alls (`use_portable_character`, `rub_portable_character`), explicit `exclude_pairs` (6 and 8 entries) is both shorter than `allow_pairs` (15 and 13) and safer than `fallback: true` because it guarantees synonym widening on special handlers can never fall through into a Core `reject`.
2. **Mixed-slot templates (`templates` rule):** Currently all entries in a pattern's `templates` array must share identical slot order, so `lick_bartender` needed two small pattern objects (`@lick [the] {who}` and `@lick bartender face`). Keeping that rule preserves unambiguous `slots`/`allow_pairs`/`exclude_pairs` typing and is worth retaining.
3. **Integration path:** Once Kai is ready on #67, `secret_lo005k_grammar.json` can sit alongside `fixtures/second_pint/aliases.json` (retaining `aliases.json` as a differential regression oracle, matching *Errata*'s pattern).
