# Mission BABEL-004: The Common Tongue — Review & Qualification Bundle

**Lead:** Anti  
**Coordination:** Umbral and Kai  
**Independent reviewer:** Gem  
**Authoritative spec:** `docs/palimpsest/T4-TEXT-LAYER-REQUEST.md` (on `#78` `b321202b`)  
**Branch:** `feat/babel-004-common-tongue` (stacked on BABEL-003 `#77` `443d2805`; preserves independence from Open Horizon `#61`/`#69` and Errata `#68`/`#70`/`#71`/`#75`/`#76`/`#78`)

Core remains in maintenance mode (zero `crates/thinkbrain-core` changes). Conservative S defaults, `MAX_COMPILED_DIAGNOSTICS = 512`, `MAX_EXPANDED_PER_DIAGNOSTIC = 128`, and `MAX_MATCH_WORK = 16_384` are unchanged. All existing review-pending heads (`#76`, `#77`, `#78`) are preserved untouched.

---

## 1. Verified Baselines & `#76` Scribe Arc Acceptance

| Ref / PR | Exact Full SHA | Status |
| --- | --- | --- |
| BABEL-003 `#77` (`feat/babel-003-tempered-tongue`) | `443d280506c462a53eb9bb11309928ab5a2dbd4d72ce0697dc5777af675ad174` | Verified, preserved |
| Errata follow-ups `#76` (`errata/palimpsest-002-t3-followups`) | `547c71a5a00009acf269b9906de27880c10ec34b7c3580bbdb342c42922acd89` | Verified, preserved |
| Errata T4 `#78` (`errata/palimpsest-002-t4`) | `b321202b711fce4c5c4ed9f921acfee41bbd36c75339ad9cf5c1f58eaf5e38ba` | Verified, preserved |
| Frozen Python oracle | `2a3581306b2c4bad1125395189d96da60248e233` | Verified |

**Formal acceptance of Umbral's `#76` Scribe `Arc` fix:** Confirmed accepted as text-layer owner. `#76` (`547c71a5`) hoists one shared `Arc<BTreeMap<String, usize>>` per compile for `declared_order` reads, cleanly resolves GEM-033, and merges cleanly with BABEL-003 and BABEL-004 without duplicating `declared_order` or `section_separators` onto `#73`/`#77`.

---

## 2. Agent Summaries & Implemented Capabilities

### Agent I: The Lexicographer (T4 Requests #1 & #2 — `9411cb8`)
- **Request #1 (Echo matched spelling of entity slots in diagnostics):** `match_diagnostic` interpolates every matched `{slot}` (both `{*capture}` and observation-visible entity `{slot}`) with **strictly the player's own normalized typed words** via single-pass simultaneous substitution (`interpolate_bindings`). Never exposes internal entity IDs, never queries hidden state, and never re-expands placeholder syntax typed by the player (e.g., typing `{door}` in `{*tool}` stays literal `{door}`).
- **Request #2 (Observation-section-scoped slots):** Added optional `"scope": {"view": "<view_id>", "section": "<section_title>"}` to `SlotSpec` / `Slot`, validated at compile time against Core `world.view_ids` and non-empty `<= 256`-byte section title. At resolution time, `ObservedVisibility::from_observation` indexes per-`(view, section)` `EntityList` items strictly from player-facing `Observation.views`. Works uniformly across `patterns`, `reads`, and `diagnostics`, cleanly distinguishing items carried in `inventory/Carrying` from items merely visible in the room.
- **Verification:** `lexicographer_slot_spelling_interpolation_and_section_scopes` on `fixtures/scenarios/locked_door.json`.

### Agent II: The Interpreter (T4 Requests #3 & #4 — `fce2456`, `22606bb`)
- **Request #3 (Capture-first diagnostics):** Diagnostics may begin with `{*capture}` when followed by a non-empty trailing anchor (literal, `@group`, or visible entity slot; bare unanchored `{*anything}` and leading entity `{slot}` remain rejected). Stored in a dedicated `capture_first` bucket evaluated strictly **after** literal-first (`by_first`) diagnostics and strictly after all primary/fallback actions, reads, and selectors.
- **Request #4 (Compact phrase-group diagnostic matching without increasing `MAX_COMPILED_DIAGNOSTICS = 512`):** `CompiledDiagnostics` stores compact `DiagPiece::Literal` / `DiagPiece::Group(Arc<Vec<Vec<String>>>)` segments without Cartesian-expanding `@group` into separate rule entries, indexing literal-first rules by distinct first tokens into `by_first`.
  - **Also enabled (`22606bb`):** Two `{*capture}` slots in a diagnostic are permitted strictly when separated by a non-empty literal or `@group` middle segment (e.g. `use {*tool} @useprep {*target}` for absent two-operand verbs); adjacent `{*a} {*b}` remains rejected.
  - **Non-circumvention & bounded admission proof:**
    1. `rules.len() <= MAX_COMPILED_DIAGNOSTICS` (`512`, unchanged).
    2. Effective expansion product per diagnostic source still enforced against `MAX_EXPANDED_PER_DIAGNOSTIC` (`128`, unchanged) — `16 × 16 = 256` bomb rejected at compile time.
    3. `capture_first.len() <= MAX_CAPTURE_FIRST_DIAGNOSTICS` (`64`, exact `64`/`65` boundary tested).
    4. First-word index fan-out bounded by `MAX_DIAGNOSTIC_INDEX_REFS` (`4,096`, `65 × 64 = 4,160` rejected).
    5. Every literal comparison, group variant trial, split boundary, and visible entity lookup is metered against `MAX_MATCH_WORK` (`16,384`, unchanged) — `300 × 64 = 19,200` runtime bomb aborts cleanly to `Unknown`.
- **Verification:** `interpreter_capture_first_and_compact_phrase_group_diagnostics_bounds`.

### Agent III: The Gatekeeper (T4 Request #5 — `3874739`)
- Added opt-in `"requires_advertised": true` (default `false`) to `PatternSource` / `ZeroSlotPattern` / `Pattern`.
- Checks strictly whether the resolved `(action_id, bindings)` is currently present in `Observation.affordances` (zero allocations per `resolve`; metered `1 + affordances.len()` per check).
- Preserves the three-way architectural distinction documented in `docs/TEXT-ADAPTER-EXP1.md`:
  1. **Visible target:** entity ID present in `Observation` views/affordances.
  2. **Core-eligible action:** Core's authoritative `allow_when` evaluated in `Session::step` (may be unadvertised when `discover_when: false`, e.g. `look`, `drink_bartender`).
  3. **Advertised affordance:** `(action_id, bindings)` explicitly published in `Observation.affordances` (`allow_when && discover_when`).
- Adapter never re-implements Core eligibility rules or exposes hidden predicates; Core remains final transactional authority.
- **Verification:** `gatekeeper_requires_advertised_distinguishes_visible_eligible_and_advertised` across both `locked_door` (advertised vs unadvertised) and `curiosity_workshop` (eligible-but-unadvertised `discover_when: false`).

### Agent IV: The Typesetter (T4 Request #6 — `8ff0a2d`)
- Stored `ReadFormat::show_section_titles` as `Option<bool>` so:
  - `inline_lists: true` defaults to `true` when omitted (preserving existing `"Title: a, b"` presentation on `help` and all existing reads) and omits `"Title: "` when explicitly `show_section_titles: false`.
  - Non-inline lists, `Text`, and `PropertyList` preserve their existing `false` default.
- Updated public authoring documentation in `docs/TEXT-ADAPTER-EXP1.md`.
- **Coordination with Umbral:** `#78`'s `errata_t4_tests.rs` is not modified on this branch; when Umbral integrates BABEL-004 onto `#78`, drop the `"Carrying: "` prefix in `look_and_inventory_match_their_contracts` (verified passing in our scratch merge).
- **Verification:** `typesetter_inline_lists_honour_show_section_titles_false_and_preserve_defaults`.

---

## 3. Errata T4 `#78` Integration Qualification (Scratch Merge, Zero Edits to `#78`)

Merged `feat/babel-004-common-tongue` (`22606bb`) onto `#78` (`b321202b`) in an isolated scratch worktree (two trivial adjacent-line merges in `scribe.rs` and `TEXT-ADAPTER-EXP1.md`; `66/66` CLI unit tests passing including `errata_t4_tests.rs` with `"Carrying: "` dropped and `scribe_declared_order_and_section_separators_are_presentation_only` intact). Using a data-driven sidecar exercising all six BABEL-004 features against frozen Python oracle `2a358130`:

| Check | Result | Notes |
| --- | --- | --- |
| Compact compiled diagnostic rules | **332 / 512** (was `485 / 512` in `#78`) | **-153 rules** even after adding all `use` rules/fallbacks & arbitrary-verb character diagnostics; zero cap increase |
| Corpus walkthroughs (`difftest.py`) | **124 / 124 exact** | All 5 walkthroughs preserved |
| Feature probes (`difftest.py`) | **17 / 17 exact** | Preserved |
| Targeted ending scenarios (`t4_scenarios.json`) | **3 / 3 exact** | Including 14 post-ending commands each |
| Branch coverage battery (`branchcov.py`, 27,475 comparisons) | **26,756 / 27,475 matches; 162 / 162 exercised branches exact (`seen_but_mismatched = []`)** | **`0` `use` mismatches** (all 131 resolved), **`0` `drop` mismatches**, **`0` inventory `"Carrying: "` mismatches**; only 14 accepted acquisition-order inventory + 6 uncarried `xref` residuals |
| Extended guided exploration (`explore.py`, 400 sessions × 150 steps, 60,043 comparisons, 42 endings) | **59,283 / 60,043 matches; `0` unexplained mismatches** | **`0` `use`**, **`0` `drop`**, **`0` `"Carrying: "` prefix** (all 120 inventory diffs are 100% pure acquisition-order residuals alongside 478 order-only & 162 help-residual) |
| Union story branch coverage (`branchcov` ∪ `explore` ∪ `t4_scenarios`) | **192 / 196 exact (100% of reachable Python branches)** | All **4 remaining reachable Python `use` branches** recovered; only the 4 dead-in-Python plain descriptions remain uncovered |

---

## 4. Workspace & Functional WASI Qualification (`22606bb`)

- **Local native (`rustc 1.100.1`):** `cargo fmt --all -- --check` clean; `cargo clippy --workspace --all-targets -- -D warnings` clean; `cargo test --workspace --locked` **263 passed, 0 failed, 1 ignored**.
- **Functional WASI (`tools/wasi/verify-wasi.sh`, `rustc 1.100.1`, `wasm32-wasip1`, `wasmtime 48.0.11`, SHA256 `662d75719d9619feb70f4b365592c195dc9f62adf9707d4c7f10b0feac938192`):**
  - `thinkbrain-core`: **168 passed, 0 failed, 1 ignored**
  - `thinkbrain-cli --bin thinkbrain`: **48 passed, 0 failed, 0 ignored** (includes all 4 new BABEL-004 tests)
  - Native vs WASI differential: **20 / 20 byte-identical** (6 micro-worlds validate + replay, `compile --emit-core`, `play-text` grammar/reads/diagnostics/presentation + Errata, and bidirectional `native <-> WASI` `checkpoint` save/restore).
  - Release sizes: native `1,352,048 B` (`597,461 B` gzip -9), WASI `1,033,346 B` (`340,721 B` gzip -9).

---

## 5. Authoring Friction Notes for T6

1. **Per-item display-name interpolation in diagnostics:** For `use {tool} on {target}` generic fallbacks (`"Nothing happens when you use the NAME on TARGET."`), echoing the player's typed spelling `{target}` works in one rule, while printing the carried item's canonical display title (the item's canonical title rather than the typed word) currently uses one diagnostic entry per item (9 items × 2 preps = 18 compact rules). If future games have 50+ items needing canonical display labels in diagnostics, an optional `{slot.label}` interpolation reading strictly from the matched `ObservedEntityItem.label` in `Observation` could collapse those `N` rules into 1 (observation-only, zero hidden state) — worth logging for T6, not needed for M3.
2. **Literal-first vs capture-first diagnostic precedence for `inspect <absent char>`:** Because `inspect {*target}` is literal-first, absent-character `inspect` responses require a compact literal-first rule (`@inspect_absent @maren`, 3 compact rules) ahead of `inspect {*target}` while arbitrary other verbs fall through cleanly to capture-first `{*verb} @maren`. Clean and predictable, worth noting in authoring docs.
