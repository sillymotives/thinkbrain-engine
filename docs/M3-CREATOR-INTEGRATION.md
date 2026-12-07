# The Clerk's Workshop: creator integration candidate

Owner-authorized continuation of M3, based on merged main `0cb4ad73f68ec48f772fdef6b2f460b922e601599eeace8bb02278660723a8ac`. Keep all input PRs intact. No Core, execution/persistence budget, schema freeze, release, deployment or next milestone change. Clean Slate/Deep Horizon remain independent; this branch is not based on #52.

## Inputs and evidence

- #40 Living Ledger `8f54f1e7354d772974d317442c4ebdc4cfdd2a4236220176903d1f72b151615b`: Rust and M2a passed, Landfall failed emulator. Original source-derived world, alias table and 124-checkpoint oracle retained.
- #44 compositional text `17b633af49b3af678b2cd80b04f8df39fff360aad875cf3c2f6b7dce67f98ec0`: Rust/M2a passed, Landfall failed emulator.
- #45 creator checkpoints `d8ce1a0e9b77b7d15332044385298d3f5f1e2520aaafaf3a0ff1b475512cac23`: corrected Rust/M2a passed, Landfall failed emulator.
- #43 radio settle `fef4de7e89f3140cd0ca0c28f97c6d4b5683e84451845b650bf58ddd2d7d01f7`: all three workflows passed. Retain unchanged harness and offline requirements.
- #37 owner-directed capacity roadmap `3264d7acb6d8d4beab9195807110d68f0373cf8a05f516f311e85bc425448753`: incorporate its launch/capacity gates and reconcile status with actual main, #52 and current independent work.

Inputs share the Grand Consolidation base. Transfer disjoint paths by exact Git blob/mode after checking current main against that base; additional edits are restricted to tests, Errata fixture generator/sidecar, documentation and status reconciliation. Source branches and historical record retained. Exact input results are not qualification of the combination.

## Grammar-backed Errata

The original generator emits its original three files plus the factored sidecar. No new runtime primitive or heuristic command guesser. Nine patterns reuse 218 kind-checked noun bindings for take/drop/inspect, scenery, speech and both orders of cross-reference. 779 flat routes removed from the new sidecar; 223 exact routes retained (including repeated direction words scoped by visible bindings). 95,919 to 28,885 UTF-8 bytes, 69.9% smaller. The offline factoring function expands its deliberately bounded fixture and checks identical complete phrase/event/visibility candidate sets; no replacement of the typed conformance oracle. Runtime adapter remains observation-only.

Three new qualification tests: actual resolver equivalence for all 960 distinct phrases at all 124 pre-command observations (119,040 comparisons, no mutation); exact vs grammar CLI transcripts reaching all four endings; byte-identical uninterrupted vs split/resumed checkpoint on the source walkthrough. Existing typed projections/narrative, hidden/refused actions, restore, grammar ambiguity and checkpoint no-clobber/RNG tests retained. Run Rust formatting/lints/workspace suite and the three platform workflows; no local Rust execution at authoring time. A green platform probe is not a Reader claim.

## M3 remaining work

1. M3a.2: extract reusable record/deduction lowering (author-chosen IDs, typed value domains, draft/commit/discard/restore, atomic guard/ripple, bounded history and both pair orders). Test on an independent non-Errata fixture and verify emitted Core and replay. Do not silently reuse the source-specific generator as a generic preset. Investigate source history retention before selecting representation.
2. M3a.3: reusable first/repeat dialogue and once-only gift lowering, with independent composition/visibility/rollback fixtures. Keep domain conveniences above Core.
3. M3b/c: qualify grammar usability, supplemental Errata paths and complete reference parity gaps documented in M3-ERRATA-CONVERSION.md. Re-author through generic presets, measure friction and preserve intent; don't enlarge Core or perpetuate legacy syntax merely for compatibility.
4. M3d: prepare a frozen-at-exact-build creator-only packet (docs, CLI, examples, constraints, offline tools), then conduct Stranger's Quill II after explicit launch approval. Review fixes before M3 exit; M4 remains gated.

Continue Secret as a separate authored-world lane, not a dependency on completing Errata. Review #51's formatting failure separately. The M3 creator baseline does not decide future sparse-only persistence, default limits or public format contracts. No merge or branch closure requested.
