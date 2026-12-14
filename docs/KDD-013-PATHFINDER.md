# KDD-13: The Pathfinder

**Date:** 14 December 2026  
**Status:** Owner-endorsed direction; technical acceptance contract proposed for independent review.  
**Depends on:** KDD-08 through KDD-12 (drafts #94–#98).  
**Scope:** ThinkBrain Studio's integrated playtesting, author diagnostics, deterministic replay, automated world exploration, regression testing and resource reporting.  
**Delivery phase:** Play, regression and bounded seeded exploration are Studio V1 and not deferrable. Formal proof and parallel workers are deferred; see [KDD-08 delivery phasing](KDD-008-SOVEREIGN-CREATOR.md#delivery-phasing-and-v1-cutline).  
**Decision owner:** Duncan.

## Context

Independent human playtesters are difficult to recruit, particularly for small creators. Even willing testers cannot practically enumerate obscure interactions, alternative routes, refusals, combinations and state histories. Automated testing must therefore be a foundational Creator Workshop capability, not a later premium add-on. It complements, rather than replaces, human judgement about prose, enjoyment, accessibility and player comprehension.

ThinkBrain already supplies deterministic typed-event execution, pure observation, transactional refusal/rollback, seeded RNG, sparse snapshots, exact identity checks, creator checkpoint commands, CLI replay and an author diagnostic channel. These are the starting primitives, not evidence that a complete automated explorer or Studio debugger already exists. Text interpretation remains outside Core. Reader #93's shared interpreter extraction is a separate review lane.

References: [Core architecture](ADR-002-WORLD-CORE-ARCHITECTURE.md), [Resource policy](ADR-003-RESOURCE-POLICY.md), [Core authoring guide](WORLD-CORE-AUTHORING-GUIDE.md), [Workshop guide](WORKSHOP-AUTHORING-GUIDE.md), [Creator checkpoints](CREATOR-CHECKPOINTS.md), [Text adapter](TEXT-ADAPTER-EXP1.md), [Roadmap](ROADMAP.md).

## Decision

**A creator should never have to guess why their world behaves the way it does.**

Make integrated manual playtesting, repeatable regression tests and bounded automated exploration first-class design requirements of Studio's initial usable creation workflow. Basic testing must be free, offline and model-independent, through the shared Workshop. The creator need not write conventional test code. A separate CLI/headless route must allow the same test suite to run without the GUI. No mandatory hosted CI or external AI.

### 1. Three complementary testing activities

- **Play:** experience the world through the actual player interface, record the attempted inputs and outcomes, and inspect the corresponding committed state in a separately labelled author/debug surface.
- **Prove:** build repeatable scenario and invariant tests, with explicit expected outcomes, for known behaviour.
- **Explore:** use bounded deterministic or seeded search to discover routes, exercise behaviours, challenge invariants and produce reproducible counterexamples.

All three use the actual shared compiler, interpreter where applicable, and Core. Do not introduce a second rules engine, approximate simulator or probabilistic runtime. Exploration strategy and optional assistant suggestions are host-side tooling, not new gameplay mechanisms.

### 2. Tests as an ordinary creator language

Let creators define tests in the same understandable, typed vocabulary as their world. An illustrative test is:

- Given a fresh seeded session, or a specified compatible valid checkpoint;
- When the visitor takes the seal and attempts to open the archive;
- Expect the specified committed/refused outcome, custody and lock state, and optionally player text, observations or cues;
- Expect that the visitor can subsequently reach the intended ending.

Support recording a manual playthrough and converting selected steps into an explicitly reviewed regression test. Recording a result does not mean it is correct: expected values must be confirmed, rather than silently blessing actual output. A user should be able to author a test before implementing a mechanic.

Support targeted scenario goals, such as reaching a named ending, obtaining an object, observing a particular response, or keeping an authored invariant true throughout a trace. Allow positive and negative assertions, repeat and refusal checks, and exact or explicitly selected semantic/text assertions. Distinguish initial state, intermediate state and terminal outcome. Use supported typed predicates or a bounded, reviewed test assertion layer outside Core; no arbitrary test scripting requirement. Do not silently interpret a test's natural-language title as an executable assertion.

A test may intentionally check a refusal, dead end, unusual sequence or irreversible consequence. Author-labelled intent determines whether the observed behaviour is a problem. A refused command alone is not a failed test.

### 3. An automated testing workbench

Offer a simple "Run tests" action and an "Explore world" action with clearly described finite scope. Provide progressively advanced controls to select goals, seeds, depth, work/time/memory budgets and exploration strategy. The defaults must be practical and bounded; specific numeric values depend on actual host measurements.

Proposed exploration lanes:

- **Walkthrough/regression:** replay authored positive and negative scenarios and previously captured failures.
- **Player-realistic:** choose actual advertised affordances, or text commands through the shared visibility-safe interpreter. Use authored vocabulary and bounded candidate generation, observation-based decisions and seeded or deterministic strategies. Explicitly distinguish typed-affordance exploration from typed-text exploration; success in one is not evidence of the other.
- **Author/adversarial:** explicitly try unadvertised but supported typed actions, unusual bindings, repeated commands, alternate orderings, invalid input, state boundaries and intentional negative cases. Privileged author knowledge is permitted for this lane only. Never label a route requiring hidden author knowledge as a player-discovered solution.
- **Invariant and goal exploration:** search for a witness reaching a specified goal or violating a creator-declared invariant; investigate possible dead ends and non-progress. Respect legitimate terminal states, deliberate failure endings and intended irreversible choices.
- **Grammar and robustness:** exercise representative aliases, ambiguity, visible scope, exact/factored route equivalence, malformed inputs, refusals and input/work limits. Keep this separate from exploration of world mechanics.

A player-like exploration lane should not simply click every possible hidden action ID or enumerate the full author lexicon to reveal hidden nouns. Any candidate input sourced from privileged author data must be labelled as an author-directed test, not evidence of unaided discovery. Testers may explicitly supply known hidden phrases as regression inputs; the actual resolver still respects player observation.

Make reproducible failures actionable: show the input sequence, seed and starting state, expected versus actual outcome, relevant diagnostics and source location where reliably available. Offer a bounded attempt to minimise a failing trace while preserving the failure predicate and a valid starting point. Retain the original trace, and report when a shorter witness cannot be established.

### 4. Search must be bounded and evidence honest

The state space can grow combinatorially. An exhaustive traversal of every possible world is not promised. Search runs outside Core using bounded host resources and the existing per-world execution, observation, admission and snapshot limits. Do not raise them or bypass validation to reach a goal.

Define the exploration model explicitly: candidate actions/inputs, seed set, starting revision, state comparison, depth, branch limits, permitted information, strategy and stopping criteria. Track frontier exhaustion separately from budget exhaustion, cancellation and unsupported operations. A worker's failure or incomplete run must not appear as success.

State deduplication is valid only where future behaviour and tested observations are equivalent under the selected model. By default, identify a state by the complete committed state reported by the shared engine, the execution identity, any supported host/profile context and the remaining search budget. Alternatively, explore bounded paths without merging. That state includes properties, relations, terminal state, step, RNG state and any authored bounded history, which lowers to ordinary state. Do not discard different histories or RNG paths on the assumption that they cannot matter. A shared visible room, inventory or selected properties alone are not sufficient state identity.

Raw `step` is a deduplication trap. It differs for every path of a different length, so it prevents merging otherwise identical states. Core predicates cannot read it today, but it remains in the Observation and can affect host presentation (for example, opening lines at step 0). A model may omit `step` only if it declares that its assertions, observations and presentation under test do not depend on it. It must then keep the copy with the most remaining depth or step budget, or re-expand when a shorter path reaches the same projection.

A model may omit RNG state only where no transition reachable in the declared search can draw from it. That is sound, for example, when the compiled world contains no random effects (`roll_int`, `choose_weighted`). A prefix with no draws is not evidence that later steps will not draw.

Any other projection is a heuristic. Label its results incomplete; they never prove that content is unreachable. Refused or read-only attempts may be separately significant for input and transcript coverage even without gameplay state change.

A wall-clock cutoff is a resource guard, not a source of deterministic world behaviour. Record actual work and completed traces, the independent explorer seed and stable candidate ordering where applicable. Parallel workers must use isolated sessions and bounded aggregate resources; scheduling-dependent exploration coverage must be identified. Each reported witness must be independently replayable. Cancellation and resource failures preserve the source and existing regression evidence.

Report results in precise categories:

| Result | Meaning |
| --- | --- |
| Witness found | A replayable sequence demonstrates a goal or invariant violation. |
| Regression passed/failed | Actual observed results match/do not match the explicit assertion. |
| Proven under declared model | A sound finite analysis/search exhausted its declared space with all relevant assumptions documented. |
| Not reached within budget | No witness found in the explored subset; not a proof of impossibility. |
| Suspected issue | Static lint, heuristic or unexplored branch that deserves investigation. |
| Unverified/unsupported | Needed capability, test or evidence is absent. |

"No ending found" is not "ending unreachable". An empty advertised affordance list is not automatically a softlock; the world may have deliberately unadvertised or text-only commands. Never label lack of progress in a bounded sample as a proven dead end. A creator can specify acceptable terminal outcomes and expected recoverability; a proof of impossibility requires a sound model of relevant inputs, state and goals. Non-spatial and non-game worlds need not have rooms, victory or endings at all.

### 5. Diagnostics, coverage and navigation

Provide an author-facing inspector for supported committed state, property and relation deltas, action outcome, rule/guard evaluation and resource costs. Navigate to the authoritative source declaration or visual block when reliable provenance is available. Distinguish currently available diagnostic information from proposed extensions; never pretend existing diagnostics provide a complete trace of every predicate.

Offer a direct "Why didn't this happen?" path from a refusal or non-response in player preview to the separate author view. That view shows the refusal code and author diagnostic, whether the target was visible, whether the action was advertised, the resolve-only result, the relevant state and the governing source declaration where mapped. The player-facing scrubbed message is unchanged. A per-guard or per-rule explanation depends on the owner's diagnostic-interface decision in [KDD-08 delivery phasing](KDD-008-SOVEREIGN-CREATOR.md#delivery-phasing-and-v1-cutline). Until a demonstrated need justifies that interface, Studio states what is known and does not reconstruct predicate evaluation outside Core.

Show actual exercised actions, rules, outcomes, variants, triggers, endings, grammar routes or other relevant authored behaviour, where reliably instrumented or evidenced. Distinguish declarations counted statically, rules attempted, rules selected and effects committed. Separate refusal, ambiguity, read-only and successful coverage. Report denominator and measurement scope. Do not claim a percentage of total gameplay completeness from action count, text presence, line coverage or sampled routes. Unknown coverage must be labelled unknown.

A generic static linter may find structural issues, impossible typed references, shadowed cases or suspicious rule conditions where the evidence supports it. Do not silently repair, reorder, delete or simplify source. Make suggested fixes reviewable and convert demonstrated defects into regression tests.

Resource reports should distinguish source/compiled/grammar admission, per-step and observation costs, snapshot storage, interpreter work and explorer overhead; measure rather than infer release-tier compatibility. Author diagnostics remain privileged, not player output or automatically exported world content.

### 6. Replay, checkpoints and branching

Pin each playtest and recorded test result to its exact source/world identity, grammar identity, compiler/interpreter build, execution/admission profile and starting seed or validated checkpoint. Record supported additional context needed for reproduction, including ordered original inputs and resolved typed events when applicable. Do not confuse host input count with committed Core steps.

Allow an author to revisit recorded history by restoring compatible checkpoints and replaying the remaining inputs in an isolated session. Branching an earlier playthrough creates a distinct labelled test branch; retain the original. "Time travel" means replay/restore, not reversing arbitrary effects or directly changing a live Session. An old checkpoint must never be silently applied to an incompatible edited world. After a source change, use a new session/replay and identify stale tests or expected intentional changes. Preserve existing refusal, rollback, identity and snapshot invariants.

Do not assume a Core snapshot contains all host/interpreter transcript state or future profile context. A replay that relies on additional supported host state must pin it explicitly. Test-only setup fixtures are labelled and validated; a hypothetical fixture does not prove the state can be reached by ordinary play. Keep creator checkpoints and debug traces separate from player saves and from distributable packages.

### 7. Product independence and human playtesting

Basic tests, regression suites, reports and reproducible traces are creator-owned project material. They can be run locally and through shared headless tooling without Studio, paid Reader, store account, network access or AI. Export of a test bundle or report must be explicit and avoid incidental inclusion of unpublished material or real player data. Support safe bounded ingestion of test corpora; the existing experimental CLI event-file runner is not automatically a hardened untrusted-input boundary.

Optional external assistants may propose tests, search strategies or fixes with explicit creator review (KDD-17). Any reported gameplay witness still requires deterministic real-engine replay. The autonomous tester must not depend on an inference service or modify the world to make itself pass.

Automated correctness testing does not replace people. Human tests remain useful for fun, comprehensibility, difficulty, pacing, aesthetic quality and accessibility. Preserve an easy way to import a deliberately shared, appropriately minimized human playtest trace as a regression after review. No mandatory telemetry or automatic upload.

## Illustrative novice workflow

A creator authors a puzzle and declares that at least one ordinary player route should reach the archive ending, that the same seal cannot be obtained twice, and that refused purchases must not change balances. They run the regression suite and select bounded exploration.

The explorer finds a replayable duplicate-reward sequence and presents the failing assertion, exact input list and relevant committed changes. The creator opens the corresponding block, fixes the authored rule, reruns the failing test and then the rest of the suite. A second report says a different ending was not reached within the configured exploration budget; it does not label that ending impossible. The creator may supply a walkthrough as a new test or increase the host-side search allowance within supported resource limits.

The resulting test suite travels with the editable project and can be used by CLI or future optional collaborators. No Rust or Python test code is required.

## Proposed acceptance contract

Use original, licence-compatible synthetic worlds. Commercial content and raw player data remain private.

1. **Independent novice:** author a small original world, record a playthrough, confirm expected outcomes, add a negative scenario and a simple invariant, and run the tests locally without writing code or using AI. Record actual friction and recovery.
2. **Automated discovery:** an original fixture contains a deliberately introduced duplicate reward or inconsistent authored relation. Bounded exploration discovers and reproduces a counterexample; a corrected variant passes the regression. A known goal has a reachable witness. Do not rely on static fixture answers or a fake simulator.
3. **Incomplete versus proven:** test a finite fully enumerable micro-world, a goal outside the chosen depth, an unadvertised text action, a legitimate terminal failure and a non-spatial world. Distinguish proof within a sound declared model, observed reachability, potential softlock and budget-limited search. Never claim impossible merely from missing evidence.
4. **Realistic versus adversarial:** verify that player-like candidates respect observation, and explicitly privileged probes remain labelled. Test unadvertised-but-eligible actions, hidden entities, ambiguity and text vs affordance discovery without exposing hidden information to player preview.
5. **Determinism and deduplication:** replay exact witnesses under pinned identities, include worlds with same observation but different RNG/hidden state/history, and verify search does not incorrectly merge them. Add three cases. First, an identical state reached at different depths: it merges under a declared step-free model with correct remaining budget, and not under raw identity. Second, a world that draws from the RNG only after a draw-free prefix: it must not merge on an RNG-free projection. Third, a world with no random effects: RNG state may soundly be omitted. Check worker isolation, stable trace reproduction, cancellation and independent explorer randomness.
6. **Transactional integrity:** assert positive and negative outcomes, state and relation changes, full rollback including step/RNG/output, read-only non-mutation, terminal guards and repeated award/transfer handling. Compare exact shared-engine results and avoid false claims that a refusal is a defect.
7. **History and replay:** revisit a recorded playthrough through valid checkpoints and replay; branch at an earlier position without changing original history. Reject stale/incompatible checkpoints and distinguish author fixture setup from ordinary reachable state.
8. **Coverage and diagnostics:** use known exercised and unexercised branches, refusals, variants and grammar routes. Compare actual measured coverage to its declared scope, inspect a reliably mapped source location, and label missing instrumentation and uncertain findings. Never infer full game coverage from static declarations.
9. **Bounds and scaling:** run representative original dense narrative and knowledge fixtures under declared host search limits. Record explored states/traces, depth, actual time, work, peak/retained memory, cancellation and budget exhaustion; respect all existing Core and parser constraints. Verify repeated runs do not leak unbounded resources. No new engine limits or arbitrary runtime promises.
10. **Shared tools and accessibility:** run the same portable test definitions through Studio and a supported headless/CLI route, with exact revisions and profiles. Complete essential operations without dragging or relying on colour or a graphical timeline. Demonstrate offline execution without AI or paid dependencies, and safe handling of external test inputs.
11. **Human feedback:** review a synthetic or intentionally shared minimized human trace and convert it into a regression without incorporating unrelated personal data. Clearly distinguish automated coverage from qualitative playtest evidence.

## Rejected alternatives

- Making automated testing a later premium or cloud-only feature: defeats the needs of independent creators.
- Using an LLM as the authoritative tester or runtime: not required for reproducibility; optional suggestions remain outside execution.
- Claiming every world can be exhaustively solved or every softlock proved with a fixed exploration budget: unsound.
- Using privileged full-state inputs as proof of ordinary player discoverability: misleading and incompatible with observation safety.
- Approving whatever the test recorder sees or silently editing worlds to make tests pass: corrupts evidence and creator intent.
- A separate simulation engine or live mutable debugger: creates semantic drift and bypasses the shared transaction boundary.

## Open decisions

- Exact test source format, shared assertion and bounded search interfaces, diagnostic/coverage instrumentation, witness minimisation and headless integration. Prototype and review real requirements; do not claim these APIs already exist.
- Which initial exploration strategies and host-side budgets offer the best novice value; choose after measured original workloads.
- UI presentation, project test/revision persistence (KDD-15), accessible workflows (KDD-16), optional collaboration (KDD-17) and framework/platform (KDD-18).
- Advanced formal analysis, profile continuity, host media qualification and external test distribution remain separately gated.

**Non-authorisation:** KDD-13 records the agreed design direction and proposed acceptance contract. It does not authorize Studio implementation, a new Core subsystem, a proof of full reachability, an engine budget increase, a test or package format freeze, a framework selection, new hosted infrastructure or a change to Reader/launch milestones.
