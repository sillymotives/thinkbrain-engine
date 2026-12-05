# The Athenaeum — Stage 1 findings (experiment; nothing here changes Core)

**Question (Kai):** does increasing the amount of available knowledge necessarily increase the cost of an individual interaction?
**Constraints kept:** bounded retrieval, deterministic behaviour, stable references. No knowledge subsystem designed in advance of evidence. No Core change, no budget raised, no merge or format freeze authorised.

## What was built (harness only)
- `gen_athenaeum.py` — deterministic world generator. N immutable `Concept` entities (title, field), a `broader` tree (fan-out 4), two symmetric `related` links each, and one `Reader` whose only mutable state is a `focus` relation. Three variants with **identical content**, differing only in how retrieval works:
  - `direct`: retrieval by stable id (`consult`, `discover_when: false`); the view reads the focus entry.
  - `scoped`: direct plus advertised `follow`/`up` actions whose candidates are relation-scoped.
  - `scan`: direct plus a view that filters every concept for those related to the focus.
- `crates/thinkbrain-core/examples/athenaeum.rs` — measurement example (not Core). "Work" is the engine's own metering: the smallest `max_predicate_evals_observe` / `max_predicate_evals_step` under which the interaction still succeeds, found by binary search, so those columns are exact. Heap is an exact counting allocator (unsafe is confined to this example). Timing is indicative only.
- `run_stage.sh` — explicit profile and entity cap on every run. The only limit this harness ever changes is the `max_entities` admission cap (Stage 2). Execution budgets and persistence parameters are untouched.

## Results (pinned toolchain; raw data in `results/`)
| N concepts | observe work: direct / scan / scoped | obs bytes (direct) | step work | step time | snapshot bytes | session heap |
|---:|---|---:|---:|---:|---:|---:|
| 255 | 1 / 255 / 518 | 264 | 1 | ~50 µs | 20,282 | 244 KiB |
| 1,000 | 1 / 1,000 / 2,008 | 265 | 1 | ~190–230 µs | 78,143 | 957 KiB |
| 4,000 | 1 / 4,000 / 8,008 | 265 | 1 | ~1.1–1.3 ms | 311,143 | 3.7 MiB |
| 4,800 | 1 / 4,800 / – | 265 | 1 | ~1.8 ms | – | – |

A rerun of the 8–256 ladder gave identical non-timing columns (observation hashes, bytes, evals, heap). The larger Stage 2 runs were not repeated.

**1. Retrieval by stable id is flat.** Observation size (264–265 B) and metered work (1) do not depend on N from 8 to 4,800 concepts. Bounded retrieval of a knowledge entry is already possible with no Core change.

**2. Discovery by enumeration is linear and then fails.** `scan` costs N evaluations and `scoped` about 2N, because the engine enumerates every entity of the parameter kind before applying a scope. Against the fixed `max_predicate_evals_observe = 4000`, `scoped` stops observing near N ≈ 2,000 and `scan` near N ≈ 4,000. The observation is the same size either way, so this is cost, not output.

**3. A step's real cost grows with N while its metered cost does not.** Step work is 1 at every size, yet step time rises roughly 0.3 µs per concept (≈50 µs at 255, ≈1.2 ms at 4,000). This is consistent with `Session::step_with_diagnostics` cloning the whole state for the transaction (`let mut provisional = self.state.clone();`, session.rs:217), which includes the properties of every entity. I read this in the code and did not instrument it. If it holds, interaction cost grows with the amount of knowledge held even when no knowledge is touched, and the execution budgets cannot see it.

**4. Persistence grows with knowledge that never changes.** Snapshots carry every entity's properties: about 78 bytes per concept, all of it immutable here.

**5. Memory is about 1 KiB per concept in the compiled world and about 1 KiB more per session** (peak during compile ≈ 5 KiB per concept), with very small payloads (a 48-byte title and an enum). Realistic entries with text bodies will be larger.

## Where the current architecture struggles, in the order it was hit
1. `max_entities = 256` (admission) — rejects N = 256 at once.
2. Observe budget — `scoped` fails near 2,000 and `scan` near 4,000 concepts (only for variants that enumerate).
3. Worst-case snapshot size — compile is rejected between 4,800 and 5,000 concepts (3,292,073 bytes needed at 8,000 against `max_snapshot_bytes` = 2 MiB). This is a persistence parameter in the execution-profile identity, so I did not raise it.

## Reading against Kai's distinction
The evidence agrees with the idea that identity and mutable state are different things, and it shows the engine does not yet separate them. Concepts have identity, typed properties and relations, but they are all stored, cloned per step and snapshotted as if they were simulated. Nothing in the format can say that an entity is read-only. This is a finding, not a proposal.

## Limits of this evidence
One synthetic graph; small payloads; no text bodies; timing from one cloud machine with 200 repetitions per measurement; the cause in finding 3 is from reading the code, not from instrumenting it. Stage 2 reached about 5,000 concepts, not the 50,000 of a real encyclopaedia.

## Not done, on purpose
No Core change, no read-only entity flag, no profile change, no raised budget. The next step is a choice for Kai and Duncan. Candidates, in no order, each of which would be a separate, measured experiment:
- instrument finding 3 (does step cost fall if the clone covers only mutated entities?);
- exclude never-mutated entities from the transaction copy and snapshot, keeping the world digest unchanged;
- bounded relation index so scoped enumeration need not visit every entity of the kind;
- a Stage 3 with realistic text bodies to find where memory per concept dominates.
