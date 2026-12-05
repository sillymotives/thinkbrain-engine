# ADR-003 — Resource Policy and Execution-Profile Identity

| | |
| --- | --- |
| **Status** | **PROPOSED (revision 2.1). Not accepted.** Nothing here binds Core. The capacity values on the branch are **experimental working values**, not decisions. |
| **Drafted by** | Claude (independent architectural scrutiny), for Duncan (owner) and Kai (coordination) |
| **Revision** | r1 2026-12-05 (first draft). **r2** 2026-12-05 after Kai's review and a read of the crew log. r2 supersedes r1; where r2 corrects r1 it says so (section 2.2). **r2.1** 2026-12-05 records the owner-desktop run on the pinned toolchain (section 4.2a) and a harness header fix; it changes no proposal. |
| **Branch read** | `docs/adr-003-resource-policy` @ `f659e36df27fe83498afa59c8fbf2a53ef0bae031f5c98bcb767a213df6bd4c9`. The local ref and `origin` agree, and the 16 files used for measurement (core sources, manifests, lockfile, two fixtures) were compared byte-for-byte with that commit (16 of 16 identical). |
| **Crew log read** | `crew-log` @ `7587b7778826ae193ce9d0c18e77e385f78a98b174c69306bd053d927fe0911e` (matches the head Kai gave). Fetched through the GitHub contents API, not `git`, because the device gave me no git. |
| **Scope guard** | No merge, no production-default change, no Core extension, no release-commitment change. Every Core-touching item is marked **needs owner approval** and none is implemented. |

**Evidence tags.** **[code]** read from source at the branch commit. **[measured]** produced by the harness in `docs/adr-003-evidence/`: first on an **x86_64 cloud sandbox with rustc 1.97.0** (not pinned), then reproduced on **the owner's desktop with the pinned rustc 1.100.1** (section 4.2a). **Neither is a reference device.** **[experiment]** produced by a private, uncommitted patch. **[reported]** stated by the owner, Kai or the crew log and not re-checked here. **[estimate]** arithmetic on measured values. **[open]** unknown.

> **Everything marked [measured] is preliminary evidence. The memory figures now reproduce exactly on the pinned toolchain (owner's desktop), but none of it is qualification against the target hardware (3 GB Android 8+ device, browser WASM).**

---

## 1. Summary

1. The branch changes exactly two constants: `max_source_bytes` 256 KiB → 10 MiB (×40) and `max_json_nodes` 20,000 → 700,000 (×35). **[code]**
2. **Memory follows structure, not file size, and not a single density.** Across seven structure families and node counts from 10k to 698k, additional peak heap ranged from **~42 to ~740 bytes per node**. Each family was linear in node count, so a ceiling can be derived per structure, but the worst valid family (a flat predicate list) needs **495 MiB at the node cap** and a hostile document costs **~227 MiB just to reject**. **[measured]**
3. Against Kai's proposed qualification targets (128 MiB additional peak; 256 MiB triggers review), **at the 700,000-node default every valid family measured exceeds 256 MiB** (495, 478 and 319 MiB). **[measured]** On this evidence 700,000 is not a qualified value for the reference device.
4. **Representation and allocation matter more than the limit.** For predicate-heavy documents 35–45% of the peak is a deep copy of each predicate body made during compile (`compiler.rs:1345`). A private patch that borrows instead removed it with identical compiled digests (495 → 272 MiB for the flat list, 478 → 309 for many small predicates). **[experiment]** This is the clearest reason not to simply raise limits.
5. **Compiler validity is not runtime qualification.** Compile admits unlimited text variants, but the observation predicate budget is shared across **all** views, so a world with ~4,000 variants in total can compile and still never produce an observation. **[measured]** The ADR separates the two concepts without claiming exhaustive proof (D8).
6. `world_digest` excludes `Limits`, and several limits change transactional outcomes. A host may reject an unsupported execution profile; it must never substitute a smaller one. **[code]** (D1, P2)

---

## 2. Reconciliation with the crew log

Read in full: CLAUDE-003 to CLAUDE-009, KAI-004, KAI-006, KAI-007 (with addendum) and the log's conventions. Headers only: the remaining entries.

### 2.1 How each relevant entry is reflected

| Entry | Position | Where in this ADR |
| --- | --- | --- |
| CLAUDE-003 §1 | Three concepts: exact content identity, structural snapshot compatibility, declared continuation compatibility between editions. | D1 (four notions; continuation compatibility left out of scope) |
| CLAUDE-003 §2, CLAUDE-005 §5 | Narrative resources by stable id; presentation data, not behaviour; individual **and aggregate** limits; separation must not become a route to evade accounting or to smuggle control flow. | D6 |
| CLAUDE-004 (relayed Kai) | Solutions in order: **A** representation efficiency, **B** separate presentation resources, **C** multiple compiled units. Do not freeze a format that cannot contain the flagship. | D6, D10 |
| CLAUDE-005 §3 | Specificity-ranked selection, variable prose assembly and modulo rotation are computation disguised as text selection. | D6 (boundary rule) |
| CLAUDE-006 | Owner inputs: 3 GB, Android 8+, 10 MB IR, 40 MB package. **Trial targets, not ratified.** | Section 5, D7 |
| **CLAUDE-007** | **Media is inert to Core, not to the host.** Decompression bombs, decoder vulnerabilities and extraction exhaustion require genuine host security bounds. 40 MB is a standard profile, not a format ceiling: format permits, profile recommends, host decides. | D6, D7. **Supersedes r1's treatment of media.** |
| CLAUDE-008 | Kai's model matched measurement exactly. Expansion factor is not a constant (1.25× to 3.9×). Second Pint: authored 100,450 B / 6,113 nodes; **compiled** 125,896 B / 8,044 nodes. | 2.2(b), D4 |
| CLAUDE-009 | The branch change. Its "Not claimed" list is the checklist this ADR works through. | 2.3 |
| KAI-007 | Second Pint is experimental; do not represent unrun tests as passed. | Section 9 |

### 2.2 Corrections to my own r1 and to earlier statements

* **(a) r1 F9 was wrong.** r1 said no test exercises the new caps. `thinkbrain-cli/tests/spatial_authoring.rs:205` (`strict_input_collisions_unknown_fields_and_limits_fail_closed`) builds an over-cap authored document and checks lowering rejects it, and the owner scaled it (`200 * max_json_nodes / 20_000` exits, now 7,000) after it failed on the new default (commit `f659e36d`). **[code, reported]** Two consequences: it scales with the default, so it passes at any value and says nothing about whether 700,000 is a good one; and each run now builds a document 35× larger (cost **[open]**).
* **(b) Second Pint figures.** The branch comment in `model.rs` says "Measured Second Pint = 100,450 B / 6,113 nodes". Per CLAUDE-008 those are the **authored** figures; the **compiled** document Core receives is 125,896 B / 8,044 nodes. **[reported]** Both are ≈16 B/node (16.4 and 15.7), so the density claim survives, but the comment names the wrong artefact. The caps bind the compiled document (CLAUDE-008 §4: 48% and 40% of the old caps).
* **(c) CLAUDE-006's cost estimate.** It estimated "~50–100 MB value tree" for 10 MB of IR. For prose held in long strings that is about right (10 MiB of long prose strings: 43 MiB additional heap, 51 MiB process RSS). For node-dense IR it is low by roughly 3–5× (319–495 MiB additional heap at the node cap, depending on shape). **[measured]**
* **(d) Media.** r1 listed media under "host/package policy; content-hashed". CLAUDE-007 shows that is too weak; replaced in D6.
* **(e) `max_mutable_edges`.** r1 first filed it as structural; it is enforced at runtime on `set_rel` and on restore (`session.rs:686-692`, `snapshot.rs:410`). Kai concurs. It is an outcome-affecting, pinned budget.
* **(f) r1's "illustrative arithmetic".** r1 divided a memory budget by one density (~800 B/node, from one family). Kai's objection is right; D4 replaces it with a per-family sweep.

### 2.3 CLAUDE-009 "Not claimed": status after this work

| Item | Status |
| --- | --- |
| Memory cost of a 10 MiB / 700k-node document unmeasured | **Measured** on a cloud sandbox and reproduced on the owner's desktop with the pinned toolchain (sections 4, 4.2a). **Still unmeasured** on any reference device and in browser WASM. |
| Per-step budgets unchanged and untested at larger sizes | Partly addressed: the observation boundary is measured (M5). Step cost at size is **[open]**. |
| Whether a full Secret fits | **[open]**; nothing here measures it. |
| Other caps not shown sufficient | Unchanged. The structural caps (256 entities, 64 actions, 32 views…) were not raised, so a 10 MiB document is mostly narrative or variants. |
| Host-level resource policy not implemented | Still true. D1–D9 are proposals. |

---

## 3. What the code does today (verified at the branch commit)

| # | Finding | Evidence |
| --- | --- | --- |
| F1 | `world_digest` = SHA-256 of `serde_json::to_vec(&WorldData)`. `WorldData` has no `limits`; `Limits` sits beside it on `CompiledWorld`. | `compiler.rs` (canonical serialisation → `Sha256::digest`), `model.rs` |
| F2 | `compile_world_bytes_with_limits` accepts any caller-supplied `Limits`; `Limits::default()` is a convenience. | `compiler.rs:29-41` |
| F3 | Limits fall into different classes (3.1). | `state.rs` `StepBudget::from_world`; `session.rs:686-692, 1053-1067`; `compiler.rs:315-331`; `snapshot.rs:189-194, 410` |
| F4 | `max_narrative_bytes` is a **per-step output budget**, not a cap on world text. Text capacity is bounded only by `max_source_bytes`. | `state.rs` `charge_bytes` |
| F5 | `parse_strict_json` builds the entire `JsonVal` tree before any structural check. A `JsonVal` is 32 bytes. | `json_strict.rs`; `size_of` **[measured]** |
| F6 | Structural caps were not raised: 256 entities, 64 actions, 64 triggers, 32 kinds, 32 views, 32 endings. | `model.rs` |
| F7 | `thinkbrain-cli` lowering uses `max_source_bytes`/`max_json_nodes` as **output** caps, so a larger Core cap lets presets emit worlds that compile only under the larger cap. | `author.rs` `Usage::grow`, `measure` |
| F8 | Snapshot closure counts mutable state only and is proven at compile time. Restore re-parses with the world's own snapshot caps and `max_json_depth`. | `compiler.rs:226-331`, `snapshot.rs:189-194` |
| F9 | Core unit tests use explicit tight `Limits`; one CLI test scales with the default (2.2a). No test compiles a document near the caps. | `negative_and_invariants.rs`; `spatial_authoring.rs:205` |
| F10 | The number of named predicates, and of text variants, is not capped by `Limits`. | `model.rs` |
| F11 | `parse_pred_signatures` deep-clones each predicate body out of the parse tree: `bodies.insert(name.clone(), expr.clone())`. | `compiler.rs:1345` |
| F12 | `PredExpr` is 120 bytes and `Effect` 120 bytes in memory; `ActionDef` 408. | `size_of` **[measured]** |

### 3.1 Classes of limit, as the code has them

| Class | Limits | Changes what a *compiled* world does? |
| --- | --- | --- |
| **1. Invariants** | finite depth, every loop metered, no `unsafe`, snapshot closure, atomic rollback | No. Not parameters. |
| **2. Execution budgets** | `max_predicate_evals_step`, `max_predicate_depth`, `max_effect_steps`, `max_rng_samples_step`, `max_media_cues_step`, `max_narrative_bytes`, `max_predicate_evals_observe`, `max_candidates_per_action`, `max_affordances_total`, `max_observe_bytes`, **`max_mutable_edges`** | **Yes.** Exceeding one yields `BudgetExceeded` (or `mutable_edge_limit`) and a full rollback, where a larger value would have committed. Part of observable semantics. |
| **3. Admission (structural) capacity** | `max_source_bytes`, `max_json_nodes`, `max_json_depth`, `max_kinds`, `max_props_per_kind`, `max_entities`, `max_relations`, `max_actions`, `max_triggers`, `max_views`, `max_endings` | **Admission only.** Decides whether compile succeeds. (`max_json_depth` also gates snapshot restore.) |
| **3b. Persistence** | `max_snapshot_bytes`, `max_snapshot_nodes` | Decides whether a snapshot is exported or restored. |
| **4. Host and distribution policy** | RAM, storage, download and package size | Not in Core. Must stay out. |

**Class 2 is pinned to the world. Classes 3 and 4 are negotiated with the host.**

---

## 4. Measurements

### 4.1 Three contexts, kept distinct

| Context | What it is | Measured here? |
| --- | --- | --- |
| **Desktop authoring** | creator toolchain (CLI lowering, presets, validation); generous resources | **No.** Only the cap coupling is known (F7). Lowering expansion is 1.25×–3.9× **[reported, CLAUDE-008]**. |
| **On-device package validation** | the Reader re-parsing and compiling an untrusted package on a phone or in WASM | **Proxy only:** compile of one document on an x86 sandbox. No device, no WASM. |
| **Ordinary gameplay** | `Session::step` / `observe` on a loaded world | **Pass/fail boundary only** (M5). No timing, no device. |

**Precompilation is not trust.** Precompiled or desktop-validated output shipped in a package is **untrusted input** to the Reader and is re-validated against the Reader's own limits (P7).

### 4.2 Method (details in `docs/adr-003-evidence/ENVIRONMENT.md`)

**Cloud run:** x86_64 Linux sandbox, 2 vCPU Intel Xeon, ~8 GiB; rustc 1.97.0 (`2d8144b78`, 2026-07-07), LLVM 22.1.6; the workspace `[profile.release]` copied verbatim (`opt-level = "z"`, LTO, `codegen-units = 1`, `panic = "abort"`); `Limits::default()` as on the branch. **Metric: additional live heap above the post-read baseline**, from an exact counting allocator, so the raw input bytes and process baseline are excluded. This is the "additional peak memory during world loading and validation" Kai asked for. It was **identical across 3 repetitions of every case** (372 runs: 62 worlds × {parse, compile} × 3). OS RSS high-water marks are recorded separately and run ~9–17% higher (allocator slack, binary, raw input). Worlds are `locked_door.json` plus synthetic bulk; **stress cases, not authored worlds**. Fixture hashes are in `worlds.sha256`; compiled world digests are in `results.tsv`.

### 4.2a Reproduction on the pinned toolchain (owner's desktop) **[measured]**

Run by Duncan on 2026-12-05 from this branch at `3b096f0`: Intel Core i7-3630QM (8 threads), ~16 GB RAM, Linux 6.12, **rustc 1.100.1 (`20ddd0171`, 2026-11-25), LLVM 23.1.5**, built with `--locked` in the real workspace. Core sources and `Cargo.lock` hash are identical to the cloud run. Full record: `docs/adr-003-evidence/local-run/`.

* **All 372 runs agree with the cloud run** on result, world digest, peak additional heap and retained heap (0 differences). Largest compile peak 495.4 MiB. The 62 generated fixtures are byte-identical. The heap figures are therefore **not an artefact of the rustc 1.97 build**; the tables in 4.3 stand as written.
* **Time and RSS differ, as expected.** Compile was about 1.2-1.6x the cloud run on the largest worlds; worst case 1.03 s (many-small-predicates, 698k nodes). Largest RSS high-water 552 MiB for that case.
* **Still not qualification.** It is a desktop, not the reference device; it covers parse and compile of one document, not the whole Reader process, step cost, snapshots or WASM (section 9).
* **Harness defect found while checking.** `run_all.sh` wrote a header with one column fewer than the data, so labels from `bytes_in` onward were one column left of their data in `results.tsv`. Data and `summarize.py` (positional) were unaffected; the header is fixed in both result files and in the script.

### 4.3 Valid structures: additional peak heap (MiB) by node count

| Nodes | A: flat predicate list | B: many small predicates | D: many tiny text variants (≈14 B/node) |
| ---: | ---: | ---: | ---: |
| ~10k | 7.0 | 6.7 | 4.6 |
| ~100k | 70.5 | 68.3 | 44.6 |
| ~200k | 141.0 | 136.8 | 89.2 |
| ~400k | 282.2 | 273.8 | 178.4 |
| **~698k (cap)** | **495.1** | **477.9** | **318.9** |
| per-node peak | 733–744 B | 701–718 B | 466–484 B |
| **retained after compile (698k)** | 39.9 | 50.6 | 78.6 |
| compile time (698k) | 372 ms | 723 ms | 394 ms |

Linear in node count for every family (no super-linear growth observed). Retained is ~8–25% of peak: the world is small once the parse tree and clone are freed.

### 4.4 Hostile and rejected documents: additional peak heap (MiB)

| Case | Peak | Notes |
| --- | ---: | --- |
| Parse tree alone, 698k nodes, three shapes (A, D, F) | 224–228 | ~330–345 B/node (parse peak = retained tree) |
| F: array of 1-key objects (worst tree shape) | 226.7 | 337–341 B/node, rejected by schema after full parse |
| G: one object with many keys | 71.0 | ~107 B/node |
| E / H: integers or empty objects, 698k nodes in 1.4–2.1 MB | 32.1 | ~42–60 B/node |
| Over the node cap by 4,000 (`w2d`) | 228.9 | rejected only *after* the tree was built |
| Duplicate key at the very end (4.76 MB) | 222.9 | rejected late |
| Truncated JSON (syntax error at the end) | 222.9 | rejected late |
| One byte over `max_source_bytes` | 0.0 | rejected before parsing |
| Invalid UTF-8 at the end | 0.0 | rejected before parsing |
| Depth 33 | 0.0 | rejected immediately |

**Rejection cost equals parse cost.** The cheap checks (bytes, UTF-8) are cheap; anything that fails after parsing costs the full tree. At the node cap, a hostile ~5 MB file costs **~227 MiB** before it is refused.

### 4.5 Findings

* **M1. No single density.** Tree cost spans ~42–340 B/node by shape (8×); valid compile peak spans ~470–740 B/node (1.6×). A ceiling derived from one family is wrong for another.
* **M2. Against Kai's targets at the 700k default:** valid families need **495 / 478 / 319 MiB**, all above the 256 MiB review line; the hostile-rejection case needs **~227 MiB**, inside the review band. **[measured]**
* **M3. Crossing points** (node counts at which each family reaches the target; linear, current code) **[estimate]**:

| Target | A | B | D | F (rejection) |
| --- | ---: | ---: | ---: | ---: |
| 128 MiB | ~181k | ~187k | ~280k | ~398k |
| 256 MiB | ~363k | ~374k | ~560k | ~797k (above cap) |

These describe the seven measured families only. They are **not a ceiling** and do not prove a safe value for structures I did not generate.
* **M4. The clone.** For A and B, peak ≈ parse tree + retained world + one more copy of the predicate subtree. Removing the clone **[experiment]** gave: A 495.1 → **272.3** MiB, B 477.9 → **309.4** MiB, compiled digests identical, 23–42% faster; D (no predicates) unchanged at 318.9. With the clone gone the worst valid family is D at ~480 B/node, which would put the 128 MiB crossing near ~280k nodes **[estimate]**.
* **M5. Admission does not imply playability.** The observation predicate budget is shared across **all** views. Measured boundary with never-matching variants: 3,900 variants → observation OK; 4,000 or more → `BudgetExceeded("observation predicate budget (4000)")`, whether packed in 1, 2, 4 or 10 views. Separately, a world whose variants do match can exceed `max_observe_bytes` (32 KiB) in a 10 MiB document. Compile accepted every one of these. **[measured]**
* **M6. Retained memory.** After compile the live heap is 40–79 MiB at 698k nodes, vs 319–495 MiB at peak. OS RSS did not fall after compile in the probe (allocator behaviour); whole-process retained memory on a device is **[open]**.
* **M7. Time is not the bottleneck here.** Worst compile 0.72 s on a shared 2-vCPU sandbox and 1.03 s on the owner's i7-3630QM desktop (4.2a). A phone will be slower; **[open]**.
* **M8. Cost is nodes, and prose in long strings has few.** 10 MiB of long prose strings (35k nodes) peaked at **43 MiB** additional heap; 9.6 MB of tiny text variants (698k nodes) peaked at **319 MiB**; 4.9 MB of predicates (698k nodes) at **495 MiB**. Bytes alone predict none of this. A single byte cap and a single node cap cannot price prose and mechanics correctly.

---

## 5. Targets (owner/Kai proposals; not decisions)

Proposed qualification targets for the 3 GB Android reference device **[reported, Kai]**:

* **Additional peak memory during world loading and validation: 128 MiB.**
* **Peaks approaching 256 MiB: explicit investigation and review.**
* **Measure separately:** the whole Reader process, its idle baseline, retained memory after loading, transient allocation peaks.

These are qualification targets, not device allowances or format limits. Other proposals carried from the log and the briefing **[reported]**: Android 8+; ≤10 MiB compiled world; ~40 MB standard package; Reader download <50 MB with a <100 MB ceiling.

This ADR measures only a proxy for the first bullet (heap above baseline, x86). The other three need the device.

---

## 6. Principles

* **P1. Bounded is sacred; numbers are not.** Class-1 invariants are never parameters. Budgets change only by named, versioned profile.
* **P2. Execution budgets are pinned, never negotiated.** A host **may reject** an unsupported execution profile. It **must not** substitute a smaller one and claim deterministic replay is equivalent. Hosts may refuse; they may not shrink.
* **P3. Resources are negotiated, never assumed.** Class-3/4 needs are claims a package makes and a host evaluates against a *qualified* profile. Refusal is explicit and names the resource.
* **P4. Authenticity is not exemption.** A signature establishes who published a package. It never skips validation. First-party packages take the same path.
* **P5. Separate ledgers.** Mechanics, narrative text, media, saves and distribution size are accounted independently; none can be spent to bypass another.
* **P6. Evidence classes are mandatory.** Every number in a policy table carries a tag and a source. Preliminary evidence is never promoted to qualification by repetition.
* **P7. Precompiled is untrusted.** Desktop authoring and desktop pre-validation can be as generous as the creator's machine, but the Reader re-validates everything it loads against its own limits. No "already validated" flag from a package is honoured, and any local validation cache is keyed by `(package_digest, host_profile_id)` that the Reader itself computed.
* **P8. Playable is a qualification, not a compile result.** (D8)

---

## 7. Proposals

Each is **Proposed**. **Core?** marks items that touch `thinkbrain-core` and **need owner approval before any implementation**.

### D1. Four distinct notions — Core? yes (for the profile field)

| Notion | Question it answers | Mechanism | Status |
| --- | --- | --- | --- |
| **Exact content identity** | Is this byte-for-byte the same world? | `world_digest` (unchanged); `package_digest` for packages | exists |
| **State and save compatibility** | Can this saved state be restored into that world? | today: `world_digest` equality + schema version (strictest). Structural and declared continuation compatibility between editions are CLAUDE-003 §1 subjects | **out of scope here** |
| **Execution-profile identity** | Would the same event sequence produce the same outcomes? | `profile_id` below | proposed |
| **Host admission policy** | Will this device load this world at all? | the host's qualified profile and ceilings (D5, D9) | proposed |

* `profile_id = SHA-256("thinkbrain/execution-profile/exp-0\n" ‖ canonical_json(class-2 budgets + snapshot-parse parameters, sorted keys))`.
* **Do not fold it into `world_digest`**: that invalidates every recorded digest and conflates what a world is with how it was qualified.
* Carry `profile_id` beside the digest in `Session`, the snapshot header and the package manifest. Restore requires `profile_id` equality in v0 (a **necessary** condition, not a sufficient one). No compatibility matrix before freeze.
* Class-3 admission limits are excluded from `profile_id`.
* **Admission policy never alters identity.** A host's refusal is a host decision (D5); it does not change `world_digest` or `profile_id`, and a host may not run a world under any profile other than the one it declares.

### D2. Split the limit set — Core? yes
Separate **ExecutionBudgets** (pinned, hashed into `profile_id`) from **AdmissionLimits** (host-chosen). Smaller alternative: one struct plus `fn profile_id(&self)` over the class-2 subset; cheaper, less structurally safe.

### D3. Defaults stay conservative — Core? yes
Do not merge 10 MiB / 700,000 as `Limits::default()`. `Limits::default()` is the trust boundary for hostile input. Expose larger values as **named profiles** a Reader selects deliberately. Evidence: M2, M4.

### D4. Derive node ceilings from a measured worst case across structures — documentation and measurement
Ceilings come from a **memory budget divided by the worst measured per-node coefficient across a family set that includes adversarial and rejected documents**, never from one density. The sweep in this ADR (7 families × 7 node counts, plus rejected cases) is a **starting set**, to be extended with realistic authored worlds (Second Pint compiled, and a preset-heavy one such as `spatial_workshop` scaled) and re-run on the pinned toolchain, the owner's desktop and the reference device. Report minimum, median and maximum; promote nothing from "experimental" on a single run or machine.

### D5. Package declarations and host evaluation — Core? no
A package declares accepted `profile_id`(s) and carries the creator toolchain's resource report. The host (1) recomputes everything cheaply checkable (bytes, nodes, closure) and **rejects a package that understates reality**; (2) treats declared memory/time as hints; (3) admits only if it has **qualified** that `profile_id` and every measured quantity fits its qualified ceilings; (4) otherwise refuses with a diagnostic naming the resource and host profile; (5) caches validation as in P7. Because rejection costs a full parse (4.4), hosts apply the cheap size checks first and **budget for the cost of refusing a hostile document**, not only of loading a good one. A valid signature changes none of these steps (P4).

### D6. Ledgers: narrative, media, distribution — Core? yes for the narrative option; no for media and distribution

| Ledger | Bounded by | Lives in |
| --- | --- | --- |
| L1 Mechanics (IR) | nodes, structural caps, depth | Core admission |
| L2 Narrative text | individual **and** aggregate limits | Core, if split out |
| L3 Media | **host security bounds** (below) | Reader/package layer only |
| L4 Saves | `max_snapshot_*`; mutable state only | Core |
| L5 Distribution | standard profile; host decides | Bookshop/Reader only |

**Narrative.** Follow Kai's order: **A** improve representation efficiency; **B** separate presentation resources; **C** multiple compiled units only if needed. M8 and M5 argue for A and B before any limit increase. Under B, resources are inert presentation data referenced by stable id; **conditions, selection and consequences stay in the validated world**; resources carry typed substitutions only; they have individual and aggregate limits. This clause stops "text variants" becoming a metered-nowhere control-flow layer (CLAUDE-005 §3 items 1–3). Option B is a format change and is **not** proposed for implementation here.

**Media (supersedes r1; per CLAUDE-007).** Core never sees media bytes and gains no media budget; a `MediaCue` carries only `asset_id`, channel and bounded `alt_text` (≤512 B). The **host** owes real security bounds: declared decoded dimensions checked before allocation; a decoded-size cap distinct from the compressed-size cap; a narrow format allowlist; extraction bounds (total uncompressed bytes, per-file size, file count, path-traversal rejection); streaming rather than whole-file decode; platform decoder isolation where offered; declared type and size matching actual content; an asset-count bound; mandatory `alt_text`.

**Distribution.** Three levels: the **format permits**, a **distribution profile recommends** (40 MB standard), the **host decides**. An independent archive may exceed the Bookshop's preferred size and is still subject to D5 and the media bounds on each host.

### D7. Distribution targets are policy, not constants — Core? no
Owner targets live in the Reader/Bookshop qualification record and bind the official store only (D6).

### D8. Compiler validity versus runtime qualification — Core? investigate only
* **Compiler-valid:** the document parsed and compiled within the admission limits. Says nothing about playability.
* **Runtime-qualified** (per world × execution profile × host profile): a *defined, finite* qualification suite passed. Proposed minimum: (1) a session starts and **`observe()` succeeds at the initial state**; (2) every advertised action's affordance enumeration completes within budgets at the initial state; (3) the world's recorded golden traces replay to identical outcomes; (4) a static **bounds report** from the creator toolchain (variant counts, per-view and total predicate-evaluation upper bounds where computable, candidate-product bounds, snapshot closure) is attached; (5) fuzz/property sampling over event sequences where tooling exists.
* **What this does *not* claim:** that every reachable state is safe. Reachable-state spaces are not exhaustively provable here, and budgets can still be exceeded in states the suite did not visit. `BudgetExceeded` remains a distinguishable, fail-closed outcome. A suite failure marks a world **not qualified**; a Reader should refuse to start a session on a world that cannot produce an initial observation, with a diagnostic.
* M5 is the motivating case. Whether Core should gain a compile-time observation bound analogous to snapshot closure is a design question for the Atlas Trial, not a decision here.

### D9. Qualification record per host profile — documentation
A host profile is "qualified" when a dated record exists with: device class and OS; pinned toolchain; `profile_id`; the three contexts of 4.1 recorded separately; **whole Reader process**: idle baseline, retained memory after loading, transient allocation peaks; peak compile memory/time for the largest admitted world **and for the worst rejected hostile document**; worst-case step and observe time; snapshot export/restore time and size; narrative validation cost; the ceilings the host will enforce. Template: M2a/M2b.

### D10. Representation and allocation investigation — Core? yes, **investigate only, no implementation**
Before any limit is raised, investigate representation and allocation (CLAUDE-004 direction A). Evidence-ranked candidates:
1. Stop deep-cloning predicate bodies (F11): 35–45% of peak for A/B in the private experiment, identical digests.
2. Reduce parse-tree cost (~340 B/node for object-heavy shapes): `JsonVal` is 32 B but each object is a `BTreeMap` leaf allocation; alternatives include a flat ordered vector with duplicate-key detection, or typed streaming deserialisation that never materialises a generic tree.
3. Avoid holding the tree and the compiled AST together longer than needed; stream the canonical bytes into the hasher instead of building one `Vec` first (not measured; **[open]**).
4. Representation volume (`PredExpr` is 120 B even for `true`; lowering expansion up to 3.9×): factor repeated patterns (CLAUDE-004 A).
Each candidate must be reproduced on the pinned toolchain and keep world digests unchanged unless an owner-approved format change says otherwise.

---

## 8. What changes for the branch

| Item on branch | Status |
| --- | --- |
| `max_source_bytes` 10 MiB, `max_json_nodes` 700,000 as `Default` | **Experimental working values. Not accepted.** Recommend not merging as defaults (D3). Evidence M2–M4. |
| `model.rs` comment "Measured Second Pint = 100,450 B / 6,113 nodes" | Should say *authored*; compiled is 125,896 B / 8,044 nodes (2.2b). |
| "Adjusted test suite passes" | Records no capacity evidence (2.2a, F9). |
| Everything in this ADR | Proposal. I have modified no Core file. |

---

## 9. Not measured: required before any value leaves "experimental"

Parse and compile memory is now reproduced on the **pinned toolchain (1.100.1)** on the owner's desktop (4.2a); everything else in this list is not. Not yet done: the **3 GB Android 8+ reference device** and in **browser WASM** (32-bit pointers will change the figures, direction unknown): whole-Reader-process baseline, retained and transient memory; compile and observe time; step cost at size; snapshot export/restore; cold start; low-memory-killer behaviour during compile and during rejection of a hostile document; authoring/lowering (CLI) memory and time; realistic authored worlds including Second Pint compiled and a preset-heavy world; the extra families listed in D4. Second Pint tests remain the owner's to run and report; I have not claimed any as passing.

## 10. Open questions for owner and Kai

1. Approve or decline D1–D3 (the Core-touching proposals).
2. Confirm Kai's targets (128 / 256 MiB) as the working qualification targets, and who owns the reference device.
3. Narrative route: complete D10 (A) first and re-measure before deciding on B?
4. Should the observation predicate budget remain a shared global, or should authoring guidance cap variants per world (M5)?
5. May the evidence harness and this ADR go to the review branch? (Needs Duncan's approval; **nothing has been committed or pushed**.)

## 11. Reproduction

`docs/adr-003-evidence/`: `README.md`, `ENVIRONMENT.md` (generated), `gen_worlds.py`, `probe.rs`, `run_all.sh`, `summarize.py`, `capture_env.sh`, `results.tsv`, `RESULTS.md`, `worlds.manifest.tsv`, `worlds.sha256`, and `local-run/` (the owner-desktop run on rustc 1.100.1), and `PRIVATE-EXPERIMENT-borrow-predicate-bodies.diff` (an experiment, **not** a proposed patch and not applied).
