# MISSION BABEL-002: Workshop Text Layer, Scribe (G4), Interpreter (G5–G7) & Sentinel Audit

**Status:** Draft PR for independent review (no merge, Core change, default-limit change, or format freeze).
**Branch:** `feat/babel-002-workshop-text` (based directly on `main` @ `d2845bd7ad2e5cb3ccc5100bae2e55e9f934673008ab7edb45c622c4c6fa8180`, **independent of Open Horizon #61 / Babel I #69**).
**Scope:** Creator-side text adapter & CLI presentation (`crates/thinkbrain-cli`) and documentation only. Core remains in maintenance mode (zero edits to `crates/thinkbrain-core`, `ExecutionBudgets`, `PersistenceParameters`, or shared adventure fixtures).

---

## 1. Verified Operational Baselines (8 December 2026)

| PR / Ref | Branch (Base) | Exact Head SHA | Hosted CI (6 jobs) |
| --- | --- | --- | --- |
| `main` | `main` | `d2845bd7ad2e5cb3ccc5100bae2e55e9f934673008ab7edb45c622c4c6fa8180` | Baseline (PRs #62, #64, #65, #66 merged) |
| #61 | `exp/clean-slate-open-horizon` (`main`) | `648de320aff8e3b72dc5a40c808f3ee5eafe48d4a28643cacbb730c44d4faee4` | 6/6 green (`rust-check`, M2a, M2b) |
| #69 | `feat/babel-001-expand-n` (`#61`) | `a62176767e33ae44c1ec38dbef418d3b0c6ffa2a18a2badabe0ad62657990e4c` | 6/6 green |
| #72 | `feat/babel-001-grammar` (`#69`) | `a1278f92778eed8af0af58b851f5e8d149db31ed33936417d760f86e083fcd14` | 6/6 green |
| #67 | `feat/last-orders-n-green-grass` (`#60`) | `8c0882411b45dd4e8f853a7e3b1c85659f014f0f2bff5eafb83fc8072f3f9e13` | 6/6 green (advanced from `adedc43` 1,827 → 1,903 routes) |
| #68 | `errata/palimpsest-002` (`main`) | `cb273886adfa57dceba948d8163a5ef8fa006acba07f309b9b6b8b43732e1faa` | 6/6 green |
| #70 | `errata/palimpsest-002-t1` (`#68`) | `bf0cbaf1719217130a403f60cec380dde251a02df1a00abd78f3ddbe12d253e8` | 6/6 green |
| #71 | `errata/palimpsest-002-t2` (`#70`) | `7714e03bc052219656b49dc3bddd814eb350545a4f95098dbf73a2037344d842` | 6/6 green |

**Open Horizon independence:** Every capability in this PR (Babel II compositional grammar, streaming `CoreWorldDecl`, Scribe G4 read-only observation routes, Interpreter G5–G7 selectors/diagnostics/presentation, and Sentinel tests) runs under conservative S defaults (`1,024` exact routes, `512 KiB`, `65,536` nodes) and lands directly on `main` without depending on #61 or #69. Provisional N expansion (#69) and the 1,903-route *Secret* grammar candidate remain cleanly separated.

---

## 2. Agent I (Scribe) — Operation: The Living Lexicon (Gap G4)

Implemented in `crates/thinkbrain-cli/src/text/scribe.rs` and wired into `text.rs` / `text/grammar.rs` via `Resolution::Display(Vec<String>)`:

- Declarative `"reads"` routes in `thinkbrain-text-exp-1` (zero Errata-specific vocabulary or mechanics; `thinkbrain-text-exp-0` unchanged).
- Validates `"view"` against Core `world.views`, `"slots"` and visibility references against Core `world.entities`, and enforces strict compile-time bounds (`512` compiled reads, `128` expansions/read, `64` lines/block, `512` B/line, `32` section filters).
- Supports `section_titles` (filtering and explicit author ordering), `section_labels` (display renaming), `entry_prefix` (filtering `PropertyList` entries), `inline_lists` + `list_separator`, `show_view_title`, `show_section_titles`, `header`, `lines`, `empty`, `footer`, match-only `slots`, `requires_visible`, `requires_any_visible`, and explicit `fallback`.
- **Invariants proven:** reads strictly from player-facing `&Observation`; never calls `Session::step`, never advances `step` or RNG, never inspects `DebugInspection`, never prints raw entity/view IDs, neutralizes terminal escape sequences via `presentation::plain`, and competes explicitly in `primary`/`fallback` ambiguity resolution.

---

## 3. Agent II (Interpreter) — Operation: The Grammatical Clerk (Gaps G5–G7)

Implemented in `crates/thinkbrain-cli/src/text/interpreter.rs`, `presentation.rs`, `text.rs`, and `text/grammar.rs`:

- **`presentation` (G6 & G7):**
  - `opening_lines` printed once at step 0 before the first prompt.
  - `ended_lines` / `ended_by_id` (validated against Core `world.endings`) supporting `{ending_id}` and `{ending_text}`; when configured, `play-text` stays in the prompt loop after ending and renders the post-ending reminder without calling `Session::step` (still exiting cleanly on `q`/`quit`/EOF); when omitted, `play-text` preserves its existing immediate-exit behavior.
  - `refusal_prefix` (default `"Not completed: "`; setting `""` renders authored Core refusals bare), `unknown_message`, and `ambiguous_message`.
- **`selectors` (G5 context-sensitive bare commands):**
  - Inspects observed `PropertyList` entries in a validated `view` (`active_values` or `inactive_values`): `0` active cases → `none_lines` (read-only); `1` active case → dispatches that single validated `Event::PlayerAction`; `2+` active cases → `many_lines` with `{matches}` interpolated from observed display names (read-only clarification).
- **`diagnostics` (G5 invalid values, unknown targets, incomplete commands):**
  - Evaluated **strictly after** all exact routes, action patterns, read routes, and selectors yielded `Unknown`.
  - Supports 0–2 slots including at most one free-text capture `{*name}` echoing only the player's own normalized input tokens (never probing hidden world entities) and optional visible entity slots (`slots.<name>.allow`).

### Live Errata Differential Proof (vs. Frozen Python Oracle `2a358130` & PR #71 `7714e03b`)

Tested read-only with Umbral's `tools/errata/difftest.py` using PR #71's unmodified `world.json` and a declarative `thinkbrain-text-exp-1` sidecar (no edits to `fixtures/errata/*`):

- **124-step differential corpus: `123 / 124` exact** (up from `115 / 124` baseline):
  - `ending_1_open_ledger`: **39 / 39** exact (G6 post-ending reminder resolved)
  - `ending_2_ink_sovereign`: **22 / 22** exact (G6 resolved)
  - `ending_3_palimpsest_town`: **21 / 21** exact (G6 resolved)
  - `ending_4_quiet_rescue`: **12 / 12** exact (G6 resolved)
  - `ripples_flood_darkness_recovery`: **29 / 30** exact (all 4 G7 refusal-prefix mismatches resolved; only residual `[9] diff` is missing the section title `"Active Civic Ripples"` because #71's `diff` view section 0 currently has `title: null` — **Umbral T3 view authoring**, supported out-of-the-box by Scribe `show_section_titles: true` once titled).
- **17 feature probes (`tools/errata/probes/feature_probe.txt`): `13 / 17` exact** (up from `6 / 17`), with all 4 remaining diffs explicitly classified by ownership:
  1. `ledger` — **Umbral T3 view authoring:** #71's `ledger` view still emits raw `PropertyList` (`condemned`) rather than Python-formatted status text; Scribe renders T3's updated view verbatim.
  2. `inspect bridge` — **Umbral T3 view authoring:** same raw `PropertyList` status line on #71's `ledger` view; Scribe `entry_prefix` + `lines`/`footer` already handles the structure.
  3. `discard all` — **Umbral T3 Workshop/Errata transactional Core action:** real multi-draft state mutation, must not be simulated as a host-side loop; once authored as a Core action in the record group, binds trivially via an exact route or pattern.
  4. `help` — **Core view ordering / T3 authoring choice:** Core `EntityList` sorts deterministically by entity ID (`east, north, south, west`) whereas Python preserved authored exit order (`north; west; east; south`) with per-section punctuation/separators. If exact Python `help` formatting is required in T3, Umbral can expose a formatted `help` `ObservedSection::Text` view in `author.json` and bind Scribe `reads` to it without touching Core or the adapter.

---

## 4. Agent IV (Sentinel) — Operation: The Tower Watch

Integration test suite added in `crates/thinkbrain-cli/tests/babel_sentinel.rs` plus unit tests across `grammar.rs`, `scribe.rs`, and `interpreter.rs`.

### Controlled Mutation Testing (Scratch Copy, Zero Mutations Committed)

Six controlled security and correctness mutants were injected one-by-one into a scratch copy of `feat/babel-002-workshop-text`:

| Mutant | Injected Defect | Initial Result | Final Result (`babel_sentinel`) |
| --- | --- | --- | --- |
| `M1_hidden_entity_leak_in_grammar_candidates` | Bypass `visible` filter in `Grammar::candidates` | KILLED | **KILLED** |
| `M2_hidden_entity_leak_in_scribe_slotted_read` | Bypass `visible` filter in `scribe::has_visible_candidate` | KILLED | **KILLED** |
| `M3_silent_ambiguity_shadowing` | Drop `Ambiguous` transition in `MatchState::record` | KILLED | **KILLED** |
| `M4_hidden_primary_shadows_visible_fallback` | Bypass `visibility_ok` on `exact_patterns` | **SURVIVED** *(weak assertion only checked commit count)* | **KILLED** *(strengthened to assert `greet_moon` narrative and forbid `count_stones`)* |
| `M5_diagnostic_shadows_valid_action` | Evaluate `diagnostics` before `primary` resolution | KILLED | **KILLED** |
| `M6_allow_recursive_phrase_group_at_compile` | Remove `has_template_syntax` guard in `compile_phrase_groups` | KILLED | **KILLED** |

**Final mutation score: `6 / 6` killed.** Mutation testing actively caught a genuine test weakness (`M4`) and drove a concrete assertion hardening.

### Local Verification & Remaining Gates

- Local Linux x86_64 (`rustc 1.100.1`): `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings`, and full `cargo test --workspace --locked` observed green.
- **WASI / platform note:** `wasm32-wasip1` target and `node`/`wasmtime` are not installed on this local desktop; cross-target browser WASM (`browser-wasm`, `browser-persistent`) and Android (`android-native`, `android-apk`, `android-emulator`) verification run on hosted PR CI (observed before any GO claim).
