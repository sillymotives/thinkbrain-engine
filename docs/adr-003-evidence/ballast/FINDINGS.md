# Mission ADR-003 "The Ballast": findings

Status: **experimental implementation, draft PR, not merged.** This file records what was found, what was measured and what did not work. It does not edit `ADR-003-RESOURCE-POLICY.md` or the earlier evidence. Tags as in the ADR: **[measured]**, **[code]**, **[test]**, **[open]**.

## 1. What changed (scope guard)

* `Limits::default()` is the original conservative value again: 256 KiB, 20,000 JSON nodes. **[code]** No execution budget was raised. Every class-2 value is the pre-ADR-003 value; `defaults_are_the_original_conservative_values` pins them. **[test]**
* `profile.rs` names the roles of the existing flat `Limits`: `ExecutionBudgets` (11 fields), `PersistenceParameters` (3), `AdmissionLimits` (10). `Limits` is unchanged for callers; `from_parts`, `execution_profile()`, `admission()` convert. **[code]**
* `workshop_experimental()` (10 MiB / 700,000 nodes) is selectable only by name (`Limits::workshop_experimental()`, `--admission workshop-experimental`). It is documented as not a qualified Reader profile. **[code]**
* Execution-profile identity: `SHA-256("thinkbrain/execution-profile/exp-0\n" || canonical)`, where `canonical` is one JSON object, 14 keys sorted, values bare unsigned decimals (widened to `u64`), no whitespace. The conservative id `43a380b8…e273` was computed independently in Python and is pinned in a test. **[test]**
* Snapshot contract `thinkbrain-snapshot-exp-1`: required `execution_profile_id`; missing, malformed, mismatched ids and `exp-0` snapshots are refused with the session left bit-for-bit unchanged. Closure accounting adds the 94-byte header line and one node. No migration, no compatibility claim. **[test]**
* D10 candidate 1: predicate bodies are borrowed, not cloned (`compiler.rs`, `parse_pred_signatures`/`parse_pred_bodies`). **[code]**
* `has_cycle` is iterative. **[code]**
* CLI: one admission profile is applied to reading, authoring expansion and final compilation. **[code]**
* World digests: unchanged for all six shipped fixtures, under both admission profiles, versus the pre-change build, and pinned in a test. **[test]**

## 2. Measurements **[measured]** (cloud sandbox, rustc 1.100.1, not a device)

Before = `4faeec3`, after = this branch, same 62 fixtures (hashes match the recorded set), same release profile, workshop admission, 3 reps. See `COMPARISON.md` and `README.md` here.

| | before | after |
| --- | ---: | ---: |
| 698k flat predicate list (A), additional peak heap | 495.1 MiB | 272.3 MiB (-45%) |
| 698k many small predicates (B) | 477.9 MiB | 309.4 MiB (-35%) |
| 698k tiny text variants (D) | 318.9 MiB | 318.9 MiB (no change) |

All 372 runs: result, world digest and retained heap identical; 321 peaks identical, 51 lower, **0 higher**. This reproduces the private experiment (495->272, 478->309) as an implemented change.

**Targets are still missed.** Against Kai's experimental targets: every family at 698k nodes exceeds the 128 MiB loading target, and all three still exceed the 256 MiB review threshold (272, 309, 319 MiB). The change lowers the cost of a node; it does not qualify 700,000 nodes. The workshop profile stays experimental.

Control (1 rep, `after_conservative.tsv`): with the **conservative** profile 53 of 62 parse runs and 58 of 62 compile runs are refused. Parse refusals name the size or node limit (`exceeds limit 262144` / `node count exceeds limit 20000`); 53 compile refusals are the same parse refusals, and 5 are the schema-invalid fixtures that are rejected under every profile. Only four worlds compile: the three 10k-node stress worlds and the locked door.

## 3. Unsuccessful and negative results

1. **Borrowing does not help family D.** Tiny text variants peak at 318.9 MiB before and after: that family is dominated by the parse tree and the compiled representation, not by the cloned bodies. The next candidates (D10 items 2-4: parse-tree cost, hashing without a second buffer, representation volume) are untouched and **[open]**.
2. **First iterative `has_cycle` did not compile**: a shared empty `BTreeSet` fallback needed to outlive `'a`. Fixed by storing `Option<Iter>` per path entry.
3. **A test control was wrong.** I first asserted that a preset-free copy of the spatial fixture compiles under the "generated-node overflow" limit; it does not (the world needs the preset's entities), so the control proved nothing. Replaced by relaxing the node limit to the generated size, which isolates the node count.
4. **The 7,000-exit test did not test what it claimed.** The old scaled test rejected for the entity cap before expansion; it is replaced by tests that each assert their own reason (`author::tests`).

## 4. Findings about existing behaviour **[code]/[test]**

* **Stack exhaustion is real in the recursive version.** The same chain tests (20,000-predicate acyclic chain, and a cycle closing it, on a 256 KiB thread) **abort the old build with a stack overflow** and pass the new one. Scope of the claim: a debug build on a deliberately small test-thread stack; the threshold on a production stack or on Android/WASM was not characterised. **[open]**
* **A diagnostics quirk is preserved on purpose.** After a cycle is found the traversal returns early and leaves the nodes on the path coloured "visiting". A later root that depends on those nodes can therefore also be reported "circular", although it is not itself on the cycle. The mission said to preserve diagnostics, and an oracle test (3,000 random graphs, comparing the reported roots and the final colour map with the former recursive code) pins identical behaviour. Whether to report only true cycle members is a separate, behaviour-changing decision for the owner. **[open]**
* **The CLI validated authored output under default limits regardless of what limits expansion used**, and read files under the default byte cap. Reading, expansion and compilation now share one profile.
* **`max_json_depth` is dual-use** (world admission and snapshot parsing). Because it changes which snapshots restore, it is in the profile identity, not in admission. A review point: it is the one field named like an admission limit that changes identity.
* **The raw-core bypass returns input bytes unchanged**, so a document admitted only under `workshop-experimental` must also be loaded under it. Tested.
* **Structural caps are unchanged** (256 entities, 64 actions, ...) and are the larger barrier to non-game worlds such as a 50,000-concept encyclopaedia, far more than the byte and node caps. Not addressed here. **[open]**

## 5. Not done, by instruction

Narrative-resource separation, package negotiation, media loading, multi-unit worlds, new gameplay primitives; any raise of an execution budget; any merge, release or production-default change. Android and WASM gates were not run here (see the PR).
