# Slice 1 cutover: classification of every affected test (GEM-021 M-10)

Branch `cutover/slice1-sparse-sole`. Parent of the first cutover commit: `fc2e7ab`
(`exp/palimpsest-sole`). Nothing here is merged, deployed or format-frozen.

The cutover makes the compact sparse snapshot (`thinkbrain-snapshot-exp-2`) the **only** snapshot
format, adopts one execution-profile identity, stores entities as overrides over kind defaults, and
retires the dense `exp-1` snapshot, the `exp-0` world schema in Core, and the profile forks.

Every test that failed or stopped compiling is classified below **before** any golden was re-pinned.
No golden was regenerated in bulk: each re-pin is paired with an independent derivation or a
behavioural parity run (section 3), and each is a one-line change in a named test.

Buckets:

* **(a)** retired `exp-0` fixture or author-layer migration (not Core's to fix here)
* **(b)** expected re-pin of a digest, profile id or snapshot bytes, paired with semantic parity
* **(c)** dense-format test converted or retired, with rationale
* **(d)** genuine defect, fixed

## 1. Totals

At the cutover head, `cargo test --workspace --locked --no-fail-fast`:
**189 passed, 14 failed, 1 ignored.** `thinkbrain-core` alone: **163 passed, 0 failed, 1 ignored**
(the `athenaeum-instrument` feature build is also green; a targeted `--release` run of the lib,
`palimpsest` and `closure_saturation` is green). `thinkbrain-platform-probe` passes. The 14 failures are all bucket (a) and all in `thinkbrain-cli` (author layer, Kai's lane).

Before conversion there were **36 runtime failures** (18 in core, 18 in the CLI) plus compile errors
in three core test files. Their classification:

| Bucket | Count | Where |
|---|---|---|
| (a) author layer still lowers to retired Core `exp-0` | 14 | CLI (still failing; see 2.1) |
| (b) expected re-pin | 10 | `baseline_equivalence` 1, `execution_profile` 8, `shared_rules` 1 |
| (c) converted or retired | 12 | `m1a_workshop` 1, `negative_and_invariants` 3, `oracle_fixtures` 1, `shared_rules` 3, CLI `second_pint` 4 |
| (d) genuine defect | 0 | none surfaced by these failures (see 4) |

## 2. Per-test classification

### 2.1 (a) Author layer emits retired Core `exp-0`: 14, **open, Kai's lane**

`crates/thinkbrain-cli/src/author.rs` lowers `thinkbrain-author-exp-0` to Core `exp-0`
(`AUTHOR_VERSION => EXPERIMENTAL_SCHEMA_VERSION`, line 519). Core no longer compiles `exp-0`.

| Test | Failure |
|---|---|
| `author::tests::entity_overflow_is_reported_by_the_spatial_preflight` | unsupported schema |
| `author::tests::generated_byte_overflow_is_distinct_from_the_input_byte_limit` | unsupported schema |
| `author::tests::generated_node_overflow_happens_after_a_small_input_parses` | unsupported schema |
| `author::tests::input_node_overflow_is_rejected_by_the_parser_not_by_expansion` | unsupported schema |
| `text::capacity_tests::dense_same_phrase_deduplicates_and_never_reveals_hidden_targets` | unsupported schema |
| `text::capacity_tests::expanded_admission_still_fails_closed_on_bytes_and_nodes` | unsupported schema |
| `text::capacity_tests::expanded_route_boundary_and_last_phrase_resolution` | unsupported schema |
| `curiosity_text::every_subset_derives_exact_counts_and_threshold_without_duplicate_state` | unsupported schema |
| `curiosity_text::oversized_text_input_never_executes_its_suffix` | unsupported schema |
| `curiosity_text::repeats_and_refusals_preserve_counts_and_restore_replay` | unsupported schema |
| `curiosity_text::text_aliases_are_explicit_visible_and_do_not_advertise_hidden_actions` | unsupported schema |
| `spatial_authoring::composed_instances_and_raw_fragments_remain_independent` | unsupported schema |
| `spatial_authoring::handwritten_core_and_lowering_have_identical_replay_and_snapshots` | unsupported schema |
| `spatial_authoring::raw_bypass_and_whole_declaration_override_are_explicit` | unsupported schema |

**Evidence that Core is not the cause.** With a *local, uncommitted, since-reverted* one-line patch
(`author.rs:519` lowering `exp-0` to Core `exp-1`), all 14 pass, including
`handwritten_core_and_lowering_have_identical_replay_and_snapshots`, which compares authored and
hand-written snapshots. The patch also broke one unrelated author test that asserts
author-`exp-0` *refuses* `blocks` (author-layer gating), which confirms the patch is a measurement
tool and not a fix. `author.rs` is **unchanged on this branch**. The real fix is Kai's: emit
`thinkbrain-author-exp-1` directly (see section 6).

### 2.2 (b) Expected re-pin: 10

| Test | What moved | Evidence |
|---|---|---|
| `baseline_equivalence::traces_match_the_pre_overlay_build_byte_for_byte` (28 hashes) | world digest and snapshot bytes are part of each trace | parity run, section 3.2 |
| `execution_profile::canonical_form_and_id_match_independently_computed_golden_values` | canonical text and id | `tools/palimpsest/golden_identity.py` (no Rust) |
| `execution_profile::a_world_can_be_required_to_run_under_a_specific_profile` | profile id constant | same |
| `execution_profile::restore_rejects_well_formed_but_mismatched_profile_ids` | profile id constant | same |
| `execution_profile::snapshots_move_between_admission_profiles_but_not_execution_profiles` | profile id constant | same |
| `execution_profile::canonical_bytes_are_platform_independent_text` | field count 14 to 15 | the script's canonical form has 15 keys |
| `execution_profile::snapshot_carries_version_exp_1_and_profile_id_and_round_trips` | renamed `..._exp_2_...`; version string | M-07 single format |
| `execution_profile::world_digests_are_unchanged_by_profile_and_admission` | five scenario digests | derivation, section 3.1 |
| `execution_profile::every_execution_budget_and_persistence_parameter_changes_identity` | `max_json_depth` variant replaced by `max_effect_depth` | M-07: depth is admission, not identity (new tests in 2.3) |
| `shared_rules::exp1_conservative_profile_identity_is_pinned` | profile id constant | `golden_identity.py` |

The new single identity (prefix `thinkbrain/execution-profile/exp-2-sparse-persistence\n`):

```
4d27100c197340319b58fbd86600d409aa2f6315c497ef54272c4106e7d1997c
{"max_affordances_total":64,"max_candidates_per_action":256,"max_effect_depth":8,"max_effect_steps":256,"max_media_cues_step":16,"max_mutable_edges":2048,"max_narrative_bytes":16384,"max_observe_bytes":32768,"max_predicate_depth":32,"max_predicate_evals_observe":4000,"max_predicate_evals_step":2000,"max_rng_samples_step":64,"max_snapshot_bytes":2097152,"max_snapshot_nodes":131072,"snapshot_format":2}
```

`golden_identity.py` was written and run **before** the Rust constants were changed, and the script
also asserts that changing any one covered field changes the id.

### 2.3 (c) Converted or retired, with rationale: 12 failures, plus compile-time conversions

Runtime failures:

| Test | Why it failed | Disposition |
|---|---|---|
| `m1a_workshop::decimal_i64_lossless_across_authoring_snapshots_and_dtos` | asserted immutable `min_edge` / `max_edge` appear in the snapshot | converted: they are immutable world data and must be **absent**; the lossless i64 extremes remain asserted via `DebugInspection` and survive restore (`s2.inspect_debug() == dbg`); the writable `beyond_f64` DecimalI64 checks are kept |
| `oracle_fixtures::milestones_50_and_100_vary_with_possession` | the test's stale-state edit wrote `has_drink=false` (the initial value); the canonical form omits it | converted: edit now removes the key |
| `negative_and_invariants::complete_snapshot_validation_negative_matrix_preserves_active_session` | over-long `player.name` is now refused earlier, as an immutable slot | converted: asserts `ImmutablePropertyModified` for an immutable slot even with an unchanged value; the over-`max_bytes` case moved to the writable-text world below. Dense-only "missing entity" / "missing property" cases removed (an entity with no deviations is *canonically absent*; the error variants were removed) |
| `negative_and_invariants::snapshot_closure_large_defaults_and_growing_mutable_relations` | premise ("untouched immutable defaults expand the snapshot") is dense | converted: `body` is made writable by an action; a full-size value per entity restores and exports; one byte over `max_bytes` is refused with the session unchanged; the expansion-bomb rejection and the mutable-edge-cap section are unchanged |
| `negative_and_invariants::snapshot_closure_escaped_text_6x_bound_relation_metadata_and_depth_coherence` | same dense premise; relation-metadata caps were calibrated to the old envelope | converted: writable slot plus a different, equally hostile value per entity; relation-metadata caps recalibrated from the compact arithmetic (reject at 1,500, admit at 2,048); depth section unchanged |
| `shared_rules::exp0_worlds_reject_exp1_constructs` | tests exp-0/exp-1 gating inside Core | **retired**: no `exp-0` exists in Core; refusal is covered by `palimpsest::the_retired_exp_0_world_schema_is_refused` |
| `shared_rules::exp1_identity_differs_from_exp0` | distinguishes two identities | **retired**: there is one identity (`palimpsest::the_single_profile_identity_matches_the_independent_golden`) |
| `shared_rules::exp0_world_cannot_acquire_exp1_profile_identity` | same | **retired**, same coverage |
| CLI `second_pint::last_orders_dance_aliases_and_context` | read `snapshot["props"][..]` as a full-state oracle | converted: the shared `saved_state` helper returns `props` expanded to every effective value via `inspect_debug()`; **no expected value changed** |
| CLI `second_pint::last_orders_dance_all_six_orders_and_restore` | same | converted, same helper |
| CLI `second_pint::last_orders_production_metadata_and_topology` | same (also read the snapshot directly) | converted, same helper |
| CLI `second_pint::last_orders_sword_victory_cancels_pending_dance_duel` | same; plus it restored the *expanded* view | converted: the stale-flag edit now edits the real sparse snapshot (`duel_open=true` differs from the default, so it is canonical) |

Compile-time conversions (the API they used no longer exists), all in
`tests/palimpsest.rs`, `negative_and_invariants.rs`, `shared_rules.rs`:

| Item | Disposition |
|---|---|
| `dense_default_is_untouched` | retired (dense is gone). It also contained a self-comparison tautology (`id == id`; Gem reported one near `palimpsest.rs:147`); it is gone with the test |
| `dense_and_sparse_sessions_agree_on_every_effective_value` | retired; replaced by `restore_preserves_every_effective_value` (effective values equal across export/restore) and, for behaviour parity against the old build, by section 3.2 |
| `dense_and_sparse_snapshots_never_cross` | retired; replaced by `a_retired_or_unknown_snapshot_version_is_refused` (exp-0, dense exp-1, exp-3 all refused) |
| `sparse_closure_admits_worlds_the_dense_closure_refuses` | retired; replaced by `immutable_slots_do_not_count_against_the_snapshot_cap` (1,500 entities x 8 immutable slots admitted, only the writable slot charged) |
| `sparse_charges_equal_nodes_and_fewer_bytes_than_dense_when_every_slot_is_writable` | retired (compares against dense); the closure is now covered by the pure `sparse_bound_tests` and `closure_saturation.rs` |
| `sparse_profile_identity_is_domain_separated` | replaced by `the_single_profile_identity_matches_the_independent_golden`, `the_json_depth_limit_is_not_part_of_the_save_identity`, `snapshot_nesting_is_bounded_by_a_constant`, `the_retired_exp_0_world_schema_is_refused` |
| `is_writable_slot` / `writable_slot_count` (`Option<..>` comparisons) | mechanical: they return plain values now that the write set is non-optional |
| `.digest()` | mechanical: `.world_digest()` |
| `RestoreError::MissingEntity` / `MissingProperty` | removed (see above) |

Fixtures and generators migrated mechanically (bucket **a**, Core side): 13 JSON fixtures and
`docs/athenaeum/gen_athenaeum.py` now declare `thinkbrain-core-exp-1`; the schema-string change
is accounted for in the digest derivation (3.1). The retired `retire_probe` example and its
`.tsv` were deleted (it exercised removed APIs; its unused `Instant` that Gem flagged goes with
it). `examples/palimpsest_measure.rs` is now sparse-only. Historical measurement documents
(`docs/M1A-MEASUREMENTS.md`, `docs/M1B-MEASUREMENTS.md`) are deliberately **not** edited: they record
what was measured at the time.

## 3. Evidence for the re-pins

### 3.1 World digests: derived, not regenerated

`tools/palimpsest/derive_digests.py` takes the canonical document the *old* build hashes
(`serde_json::to_vec` of the compiled world) for each of the five scenarios, first checks that it
hashes to the **old pinned digest**, then rebuilds the new document using exactly three rules and
checks the SHA-256 equals the new digest:

1. `schema_version` is `thinkbrain-core-exp-1`;
2. an empty `blocks` map is now always serialized;
3. each entity stores `prop_overrides` (values that differ from the kind default) instead of the
   full `initial_props`.

Result (all five): derived-from-old equals the new digest.

| Scenario | Old (pinned) | New |
|---|---|---|
| `locked_door` | `e4171188dbd1b61b...` | `df56bc532603d933...` |
| `the_witness` | `4b3d8e368db8299d...` | `af1704494121ae9e...` |
| `merchants_stall` | `7c0c9e53971bcf39...` | `c98a43e9746c9141...` |
| `the_relay_tape` | `dcd97c12d7a3d1d1...` | `ffcb175475713d4e...` |
| `errant_record` | `431a3f66e8fe276f...` | `4667b3a625f5ca68...` |

A structural diff of the old and new documents shows no other change (no kind, relation, action,
trigger, view or ending moved). While building the script I found and fixed three mistakes **in the
script** (enum values travel as `text`, entity ints are decimal strings, key order); none was a
Core discrepancy.

Side effect worth stating plainly: an explicit default and an omitted property are now **one world**
(same digest). That is intentional (M-06) and is covered by
`an_explicit_default_and_an_omitted_property_are_the_same_world`.

### 3.2 Behavioural parity against the pre-cutover build

`tools/palimpsest/parity_traces.py` runs the 28 pinned Athenaeum trace cases on the pre-cutover
build (`fc2e7ab`) and on this branch, using the **same** driver. It first asserts the old build
reproduces every old pinned hash (so the baseline is the real reference), then compares every line
except the two things that legitimately change with the persistence format: the world digest and the
snapshot bytes.

Result: **28/28 cases behaviourally identical** over **7,372 lines** (observations, events, step
outcomes, restore results, restored-observation equality, and the final debug inspection, which
holds every effective property value, RNG state, step and ending), **2,160 steps**, and **432
periodic snapshot/restore round trips** on the new build (every one `ok=true roundtrip_equal=true`).
Only after that were the 28 trace hashes in `baseline_equivalence.rs` re-pinned (once, in order).

The old build's own snapshots are not compared to the new ones: that is the format change.

## 4. Genuine defects (d)

None of the 36 failures was a defect in Core. One defect was found earlier in the slice by the new
canonical-restore test and fixed before it was committed: the canonical re-render read `self.state`
instead of the candidate state. No other defect is claimed.

## 5. Gates run at the head of this classification

All run locally on the cutover branch. **Hosted CI has not been run on this branch.**

* `cargo fmt --all --check`: clean
* `cargo clippy --workspace --all-targets --locked -- -D warnings`: clean
* `cargo clippy -p thinkbrain-core --all-targets --features athenaeum-instrument --locked -- -D warnings`: clean
* `cargo test -p thinkbrain-core --locked`: 163 passed, 0 failed, 1 ignored
* `cargo test -p thinkbrain-core --features athenaeum-instrument --locked`: no failures
* `cargo test --release -p thinkbrain-core --lib --test palimpsest --test closure_saturation`: green (the write guard holds without `debug_assertions`)
* `cargo test -p thinkbrain-platform-probe --locked`: green
* `cargo test --workspace --locked --no-fail-fast`: 189 passed, **14 failed (bucket a)**, 1 ignored

## 6. Not done here, and why

* **Author layer (Kai).** Emit `thinkbrain-author-exp-1`; the 14 tests above then pass. Not touched
  on this branch.
* **Checkpoint adaptation (#45, Kai)** and the **#43 emulator harness (Kai)**. Untouched.
* **Platform-probe fixtures / M2a-M2b report hashes.** The probe's unit test passes; the pinned
  hashes in the hosted M2a/M2b reports have not been re-derived and are not claimed.
* **Heap peak (M-11)** and **wasm32-wasip1** measurement, **device numbers** (Pixel, browser WASM,
  3 GB Android): unmeasured. The only desktop measurements are those already in the crew log.
* **Hosted CI on the exact head.**
* **Rebase onto current `main`.** Likely conflict with #49's `first_repeated_key` change.
