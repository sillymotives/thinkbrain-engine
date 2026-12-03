# Stage 2 Independent Authoring Trial — Mini Stranger's Quill

> **Rule observed:** Per *Mission: The First World*, all friction below is recorded honestly **without immediately expanding the core**. These findings inform post-Stage-2 review and R2 authoring-layer design.

## 1. Trial Protocol & Isolation
- **Author:** Isolated subagent given **only** `docs/WORLD-CORE-AUTHORING-GUIDE.md` and the compiled release binary `target/release/thinkbrain`.
- **Forbidden access:** No access to `crates/`, `fixtures/scenarios/`, `docs/ADR-002-WORLD-CORE-ARCHITECTURE.md`, or `git log`.
- **Artifacts produced:**
  - `fixtures/authoring_trial/trial_world.json` (`world_id = "old_mill_lock"`, digest `4d5ae8ede38da157a9f97933a05e1ee408f250467b12b7e0dc44c98aac8991e7`)
  - `fixtures/authoring_trial/trial_events.json` (10 events -> 7 committed steps + 3 intentional refusals -> ending `kestrel_cleared`)

## 2. Result Summary
- **Scenario invented:** *Old Mill Lock* — a canal lock keeper simulation with 3 entity kinds (`LockChamber`, `Reach`, `Vessel`, 6 entities total), 2 relations (`moored_at` `many_to_one` mutable, `next_reach` `one_to_one` immutable), bounded `water_level` (`0..=3`, `reject` overflow & underflow), 2 named predicates, 6 actions, 1 `becomes_true` trigger (`chamber_equalized`), 1 View (`lockhouse_board` exercising `text` variants, `property_list` with `visible_when`, and `entity_list` with 1-hop `rel_target`), and 1 ending.
- **Validation attempts:** **1** (`valid: true`, 0 compile diagnostics on the very first try).
- **Playtest attempts:** **1** (`observe` and `run` both succeeded cleanly on the first run; exercised `lower_gate_open`, `int_underflow`, and `int_overflow` refusals, `becomes_true` trigger firing at water mark 3, View state transitions, and ending `kestrel_cleared`).

## 3. Unfiltered Friction Findings (Recorded for Review)

### A. Documentation & Contract Ambiguities
1. **`action.category` unspecified:** Guide didn't state whether `category` is an arbitrary string, identifier, or closed enum.
2. **Optional vs. required keys unclear:** Unclear whether `params: {}`, `bindings: {}`, `allow_when`, `discover_when`, `symmetric`, `mutable`, or defaulted entity `props` may be omitted.
3. **Ending priority wording:** Guide said "evaluated in priority order" without stating explicitly that priority equals array declaration order.
4. **Asymmetric `params` syntax:** `predicates.<name>.params` maps param -> `"Kind"` string, whereas `actions[].params` maps param -> `{ "kind": "Kind" }` object (easy to confuse).
5. **Template scope & timing:** Unclear which string fields accept template slots or `variants`+`fallback`, that `emit` renders against provisional in-transaction state, and how absent 1-hop `rel_target` behaves at runtime.
6. **No tiny complete runnable example in the guide:** A 30–40 line minimal example + 2-event trace would answer most structural questions immediately.

### B. Schema & Core Expressiveness Friction (Do Not Expand Yet — Review First)
1. **Generic engine messages on `int` bound `reject`:** `overflow_policy: "reject"` / `underflow_policy: "reject"` emits hardcoded engine text (`"Action refused: integer upper bound exceeded."`). For player-facing prose, authors either leak engine jargon or duplicate the bound check manually in a `when -> reject` rule.
2. **`allow_when` / `discover_when` duplication:** In 5 of 6 actions, `allow_when` and `discover_when` were identical. Defaulting omitted `discover_when` to `true` (meaning "advertise whenever `allow_when` holds") would remove repetitive boilerplate.
3. **Missing `prop_neq` and `prop_cmp_prop`:** The author added `Reach.target_level` intending to compare `mill_lock.water_level < upper_basin.target_level`, discovered `prop_cmp` only accepts a literal integer, and had to hardcode `3`.
4. **No relation occupancy / existential check:** Without a bounded `rel_has_any` / `rel_empty` check (e.g., "no `Vessel` is currently `moored_at` `lock_basin`"), enforcing single-vessel chamber occupancy requires redundant mirror flags or an extra `one_to_one` relation.

### C. CLI Playtesting UX Friction
1. **Human-readable `thinkbrain observe` omits View sections:** Without `--json`, `observe` printed the View title and affordances, omitting rendered `text`, `property_list`, and `entity_list` sections.
2. **Human-readable `thinkbrain run` omits transcript:** Without `--json`, `run` printed only a one-line summary (`ended=Some("kestrel_cleared")`, leaking Rust `Debug` syntax), while `--json` dumps full repeated observations on every step (~1,096 lines for 10 events).
3. **Undocumented `DecimalU64` JSON strings:** `"step": "0"` and `"seed": "42"` are sensible for JS/WASM safety, but should be explicitly documented in the CLI section of the guide.
4. **No interactive `thinkbrain play` loop yet:** Iterative playtesting required editing `events.json` and re-running `thinkbrain run`.

## 4. Takeaway for Post-Stage-2 Decision
- **Core validation:** A brand-new non-spatial/mechanical domain (*Old Mill Lock*) mapped naturally onto the ADR-002 primitives (`Kinds`, `Properties`, `Relations`, `Predicates`, `Actions`, `becomes_true` `Triggers`, `Views`, `Endings`) with **zero engine changes** and **first-try validation**.
- **Clear signal on where improvements belong:** Almost all friction falls cleanly into three small buckets for review—(1) CLI readability (`observe`/`run` text output + `play`), (2) guide clarity + small minimal example, and (3) a tiny handful of candidate core/compiler ergonomics (`prop_cmp_prop`, optional `rel_has_any`, default `discover_when`, diegetic bound-refusal messages) to evaluate deliberately before R2.
