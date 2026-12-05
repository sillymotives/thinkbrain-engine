//! ADR-003 D1-D3: conservative defaults, execution-profile identity, snapshot contract exp-1.

use serde_json::{Value as J, json};
use std::collections::BTreeMap;
use std::path::PathBuf;
use thinkbrain_core::{
    AdmissionLimits, EXECUTION_PROFILE_ID_PREFIX, EXPERIMENTAL_SNAPSHOT_VERSION, Event,
    ExecutionProfile, Limits, RestoreError, Session, compile_world_bytes,
    compile_world_bytes_with_limits,
};

/// Golden values were computed independently (Python `hashlib`) from the documented canonical form.
const CONSERVATIVE_CANONICAL: &str = r#"{"max_affordances_total":64,"max_candidates_per_action":256,"max_effect_steps":256,"max_json_depth":32,"max_media_cues_step":16,"max_mutable_edges":2048,"max_narrative_bytes":16384,"max_observe_bytes":32768,"max_predicate_depth":32,"max_predicate_evals_observe":4000,"max_predicate_evals_step":2000,"max_rng_samples_step":64,"max_snapshot_bytes":2097152,"max_snapshot_nodes":131072}"#;
const CONSERVATIVE_PROFILE_ID: &str =
    "43a380b8df062bf1d0c0e5b64279e64dcc2734bd70f35e785aa346583744e273";

fn scenario(name: &str) -> Vec<u8> {
    let mut p = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    p.push("../../fixtures/scenarios");
    p.push(name);
    std::fs::read(p).unwrap()
}

fn door(limits: Limits) -> Session {
    Session::new(
        compile_world_bytes_with_limits(&scenario("locked_door.json"), limits).unwrap(),
        7,
    )
}

fn take_key(s: &mut Session) {
    let mut b = BTreeMap::new();
    b.insert("item".to_owned(), "brass_key".to_owned());
    s.step(Event::PlayerAction {
        action_id: "take_item".to_owned(),
        bindings: b,
    });
}

// ---- conservative defaults and explicit workshop admission ---------------------------------

#[test]
fn defaults_are_the_original_conservative_values() {
    let d = Limits::default();
    assert_eq!(d.max_source_bytes, 256 * 1024);
    assert_eq!(d.max_json_nodes, 20_000);
    assert_eq!(d, Limits::conservative());
    assert_eq!(d.admission(), AdmissionLimits::conservative());
    // Execution budgets are exactly the pre-ADR-003 values (nothing was raised).
    assert_eq!(d.max_predicate_evals_step, 2_000);
    assert_eq!(d.max_effect_steps, 256);
    assert_eq!(d.max_predicate_evals_observe, 4_000);
    assert_eq!(d.max_observe_bytes, 32 * 1024);
    assert_eq!(d.max_narrative_bytes, 16 * 1024);
    assert_eq!(d.max_snapshot_bytes, 2 * 1024 * 1024);
    assert_eq!(d.max_snapshot_nodes, 131_072);
}

#[test]
fn workshop_admission_is_explicit_and_changes_only_admission() {
    let w = Limits::workshop_experimental();
    assert_eq!(w.max_source_bytes, 10 * 1024 * 1024);
    assert_eq!(w.max_json_nodes, 700_000);
    assert_ne!(w, Limits::default());
    // Same execution profile, and no other field moved.
    assert_eq!(w.execution_profile(), Limits::default().execution_profile());
    let mut back = w.clone();
    back.max_source_bytes = Limits::default().max_source_bytes;
    back.max_json_nodes = Limits::default().max_json_nodes;
    assert_eq!(back, Limits::default());
}

#[test]
fn ordinary_callers_still_get_conservative_admission() {
    let mut big = scenario("locked_door.json");
    big.resize(Limits::default().max_source_bytes + 1, b' ');
    assert!(compile_world_bytes(&big).is_err());
    assert!(compile_world_bytes_with_limits(&big, Limits::workshop_experimental()).is_ok());
}

#[test]
fn limits_round_trip_through_parts() {
    for l in [Limits::default(), Limits::workshop_experimental()] {
        assert_eq!(Limits::from_parts(l.execution_profile(), l.admission()), l);
    }
}

// ---- profile identity -----------------------------------------------------------------------

#[test]
fn canonical_form_and_id_match_independently_computed_golden_values() {
    let p = Limits::default().execution_profile();
    assert_eq!(
        std::str::from_utf8(&p.canonical_bytes()).unwrap(),
        CONSERVATIVE_CANONICAL
    );
    assert_eq!(p.id(), CONSERVATIVE_PROFILE_ID);
    assert_eq!(
        Limits::default().execution_profile_id(),
        CONSERVATIVE_PROFILE_ID
    );
    assert_eq!(
        EXECUTION_PROFILE_ID_PREFIX,
        "thinkbrain/execution-profile/exp-0\n"
    );
}

#[test]
fn canonical_bytes_are_platform_independent_text() {
    // Sorted keys, bare unsigned decimal integers, no whitespace, nothing but ASCII.
    let s = String::from_utf8(ExecutionProfile::conservative().canonical_bytes()).unwrap();
    assert!(s.is_ascii() && !s.contains(' ') && !s.contains('\n'));
    let v: J = serde_json::from_str(&s).unwrap();
    let keys: Vec<&String> = v.as_object().unwrap().keys().collect();
    let mut sorted = keys.clone();
    sorted.sort();
    assert_eq!(keys, sorted);
    assert_eq!(keys.len(), 14);
    // The largest representable value is written in full (widened to u64, never truncated). On
    // 64-bit targets that exceeds 32 bits, which a 32-bit target cannot even express.
    let big = Limits {
        max_snapshot_bytes: usize::MAX,
        ..Limits::default()
    };
    let text = String::from_utf8(big.execution_profile().canonical_bytes()).unwrap();
    assert!(
        text.contains(&format!(r#""max_snapshot_bytes":{}"#, usize::MAX)),
        "{text}"
    );
}

#[test]
fn admission_only_differences_never_change_identity() {
    let base = Limits::default();
    let id = base.execution_profile_id();
    let tweaks: Vec<(&str, Limits)> = vec![
        (
            "max_source_bytes",
            Limits {
                max_source_bytes: 1,
                ..base.clone()
            },
        ),
        (
            "max_json_nodes",
            Limits {
                max_json_nodes: 1,
                ..base.clone()
            },
        ),
        (
            "max_kinds",
            Limits {
                max_kinds: 1,
                ..base.clone()
            },
        ),
        (
            "max_props_per_kind",
            Limits {
                max_props_per_kind: 1,
                ..base.clone()
            },
        ),
        (
            "max_entities",
            Limits {
                max_entities: 1,
                ..base.clone()
            },
        ),
        (
            "max_relations",
            Limits {
                max_relations: 1,
                ..base.clone()
            },
        ),
        (
            "max_actions",
            Limits {
                max_actions: 1,
                ..base.clone()
            },
        ),
        (
            "max_triggers",
            Limits {
                max_triggers: 1,
                ..base.clone()
            },
        ),
        (
            "max_views",
            Limits {
                max_views: 1,
                ..base.clone()
            },
        ),
        (
            "max_endings",
            Limits {
                max_endings: 1,
                ..base.clone()
            },
        ),
        ("workshop", Limits::workshop_experimental()),
    ];
    for (name, l) in tweaks {
        assert_ne!(l, base, "{name} should differ as limits");
        assert_eq!(
            l.execution_profile_id(),
            id,
            "{name} must not change identity"
        );
    }
}

#[test]
fn every_execution_budget_and_persistence_parameter_changes_identity() {
    let base = Limits::default();
    let id = base.execution_profile_id();
    let mut seen = vec![id.clone()];
    let variants: Vec<(&str, Limits)> = vec![
        (
            "max_mutable_edges",
            Limits {
                max_mutable_edges: 2_047,
                ..base.clone()
            },
        ),
        (
            "max_predicate_depth",
            Limits {
                max_predicate_depth: 31,
                ..base.clone()
            },
        ),
        (
            "max_predicate_evals_step",
            Limits {
                max_predicate_evals_step: 1_999,
                ..base.clone()
            },
        ),
        (
            "max_effect_steps",
            Limits {
                max_effect_steps: 255,
                ..base.clone()
            },
        ),
        (
            "max_rng_samples_step",
            Limits {
                max_rng_samples_step: 63,
                ..base.clone()
            },
        ),
        (
            "max_media_cues_step",
            Limits {
                max_media_cues_step: 15,
                ..base.clone()
            },
        ),
        (
            "max_narrative_bytes",
            Limits {
                max_narrative_bytes: 16 * 1024 - 1,
                ..base.clone()
            },
        ),
        (
            "max_predicate_evals_observe",
            Limits {
                max_predicate_evals_observe: 3_999,
                ..base.clone()
            },
        ),
        (
            "max_candidates_per_action",
            Limits {
                max_candidates_per_action: 255,
                ..base.clone()
            },
        ),
        (
            "max_affordances_total",
            Limits {
                max_affordances_total: 63,
                ..base.clone()
            },
        ),
        (
            "max_observe_bytes",
            Limits {
                max_observe_bytes: 32 * 1024 - 1,
                ..base.clone()
            },
        ),
        (
            "max_snapshot_bytes",
            Limits {
                max_snapshot_bytes: 2 * 1024 * 1024 - 1,
                ..base.clone()
            },
        ),
        (
            "max_snapshot_nodes",
            Limits {
                max_snapshot_nodes: 131_071,
                ..base.clone()
            },
        ),
        (
            "max_json_depth",
            Limits {
                max_json_depth: 31,
                ..base.clone()
            },
        ),
    ];
    assert_eq!(variants.len(), 14);
    for (name, l) in variants {
        let v = l.execution_profile_id();
        assert!(
            !seen.contains(&v),
            "{name} must give a new, distinct identity"
        );
        seen.push(v);
    }
}

#[test]
fn world_digests_are_unchanged_by_profile_and_admission() {
    // Recorded from the pre-ADR-003 compiler (ADR branch f659e36 + evidence, rustc 1.100.1).
    let golden = [
        (
            "locked_door.json",
            "e4171188dbd1b61b45b00a45134fb05af2f1b9bc7b351d9eab742a0d2bc2011a",
        ),
        (
            "errant_record.json",
            "431a3f66e8fe276fed265bac053b22cf73fcc77921b2339663c73de1537b84ba",
        ),
        (
            "the_witness.json",
            "4b3d8e368db8299db56e13af5e9f97ab84169dc71608ad158d11827ac29ddd00",
        ),
        (
            "merchants_stall.json",
            "7c0c9e53971bcf3967e7c5183459f084485b917647bca6d9e01301501cfe220e",
        ),
        (
            "the_relay_tape.json",
            "dcd97c12d7a3d1d13a168be350a7ae1498a0a81ef49666e301a74a20307b66ad",
        ),
    ];
    for (name, digest) in golden {
        let raw = scenario(name);
        for limits in [Limits::default(), Limits::workshop_experimental()] {
            let w = compile_world_bytes_with_limits(&raw, limits).unwrap();
            assert_eq!(w.world_digest(), digest, "{name}");
            assert_eq!(w.execution_profile_id(), CONSERVATIVE_PROFILE_ID);
        }
    }
}

#[test]
fn a_world_can_be_required_to_run_under_a_specific_profile() {
    let w = compile_world_bytes(&scenario("locked_door.json")).unwrap();
    assert!(w.require_execution_profile(CONSERVATIVE_PROFILE_ID).is_ok());
    let tighter = Limits {
        max_effect_steps: 255,
        ..Limits::default()
    };
    let other = tighter.execution_profile_id();
    let w2 = compile_world_bytes_with_limits(&scenario("locked_door.json"), tighter).unwrap();
    // The same bytes under another profile are the same world but not the same execution identity.
    assert_eq!(w.world_digest(), w2.world_digest());
    let err = w2
        .require_execution_profile(CONSERVATIVE_PROFILE_ID)
        .unwrap_err();
    assert_eq!(err.expected, CONSERVATIVE_PROFILE_ID);
    assert_eq!(err.found, other);
}

// ---- snapshot contract exp-1 ----------------------------------------------------------------

fn snapshot_of(s: &Session) -> J {
    serde_json::from_str(&s.export_snapshot_json().unwrap()).unwrap()
}

#[test]
fn snapshot_carries_version_exp_1_and_profile_id_and_round_trips() {
    assert_eq!(EXPERIMENTAL_SNAPSHOT_VERSION, "thinkbrain-snapshot-exp-1");
    let mut a = door(Limits::default());
    take_key(&mut a);
    let snap = snapshot_of(&a);
    assert_eq!(snap["snapshot_schema_version"], "thinkbrain-snapshot-exp-1");
    assert_eq!(snap["execution_profile_id"], CONSERVATIVE_PROFILE_ID);

    let mut b = door(Limits::default());
    b.restore_snapshot_bytes(a.export_snapshot_json().unwrap().as_bytes())
        .unwrap();
    assert_eq!(
        b.export_snapshot_json().unwrap(),
        a.export_snapshot_json().unwrap()
    );
}

#[test]
fn snapshots_move_between_admission_profiles_but_not_execution_profiles() {
    let mut conservative = door(Limits::default());
    take_key(&mut conservative);
    let bytes = conservative.export_snapshot_json().unwrap();
    // Admission-only difference: the identity is the same, restore is accepted.
    let mut workshop = door(Limits::workshop_experimental());
    workshop.restore_snapshot_bytes(bytes.as_bytes()).unwrap();
    // Execution-budget difference: refused with the profile-specific error.
    let mut tighter = door(Limits {
        max_effect_steps: 255,
        ..Limits::default()
    });
    let err = tighter
        .restore_snapshot_bytes(bytes.as_bytes())
        .unwrap_err();
    assert!(matches!(
        err,
        RestoreError::ExecutionProfileMismatch { ref expected, ref found }
            if found == CONSERVATIVE_PROFILE_ID && expected == &tighter.world().execution_profile_id()
    ));
}

/// Restore `mutate(snapshot)` into a session that has already advanced; the session must be
/// bit-for-bit unchanged afterwards, and the error is returned for inspection.
fn restore_expecting_failure(mutate: impl FnOnce(&mut J)) -> RestoreError {
    let mut donor = door(Limits::default());
    take_key(&mut donor);
    let mut snap = snapshot_of(&donor);
    mutate(&mut snap);

    let mut live = door(Limits::default()); // still at step 0
    let before = live.export_snapshot_json().unwrap();
    let step_before = live.step_count();
    let err = live
        .restore_snapshot_bytes(&serde_json::to_vec(&snap).unwrap())
        .unwrap_err();
    assert_eq!(
        live.export_snapshot_json().unwrap(),
        before,
        "state must not change"
    );
    assert_eq!(live.step_count(), step_before);
    err
}

#[test]
fn restore_rejects_missing_profile_id_without_touching_the_session() {
    let err = restore_expecting_failure(|s| {
        s.as_object_mut().unwrap().remove("execution_profile_id");
    });
    assert!(
        matches!(&err, RestoreError::InvalidSchema(m) if m.contains("execution_profile_id")),
        "{err:?}"
    );
}

#[test]
fn restore_rejects_malformed_profile_ids_without_touching_the_session() {
    let bad: Vec<J> = vec![
        json!(7),
        json!(null),
        json!(""),
        json!("abc"),
        json!(CONSERVATIVE_PROFILE_ID.to_uppercase()),
        json!(format!("{}0", CONSERVATIVE_PROFILE_ID)),
        json!(CONSERVATIVE_PROFILE_ID.replace('4', "g")),
    ];
    for v in bad {
        let shown = v.to_string();
        let err = restore_expecting_failure(|s| s["execution_profile_id"] = v);
        assert!(
            matches!(&err, RestoreError::InvalidSchema(m) if m.contains("execution_profile_id")),
            "{shown} -> {err:?}"
        );
    }
}

#[test]
fn restore_rejects_well_formed_but_mismatched_profile_ids() {
    let other = Limits {
        max_effect_steps: 255,
        ..Limits::default()
    }
    .execution_profile_id();
    let err = restore_expecting_failure(|s| s["execution_profile_id"] = json!(other));
    assert_eq!(
        err,
        RestoreError::ExecutionProfileMismatch {
            expected: CONSERVATIVE_PROFILE_ID.to_owned(),
            found: other,
        }
    );
}

#[test]
fn old_experimental_snapshots_are_refused_without_migration() {
    // An exp-0 snapshot has the old version string and no profile id.
    let err = restore_expecting_failure(|s| {
        s["snapshot_schema_version"] = json!("thinkbrain-snapshot-exp-0");
        s.as_object_mut().unwrap().remove("execution_profile_id");
    });
    assert_eq!(
        err,
        RestoreError::UnsupportedSnapshotVersion("thinkbrain-snapshot-exp-0".to_owned())
    );
}

#[test]
fn profile_check_runs_before_any_state_is_replaced_even_with_other_valid_fields() {
    // Every other field is valid and different from the live state; only the profile is wrong.
    let other = Limits {
        max_rng_samples_step: 63,
        ..Limits::default()
    }
    .execution_profile_id();
    let err = restore_expecting_failure(|s| s["execution_profile_id"] = json!(other));
    assert!(matches!(err, RestoreError::ExecutionProfileMismatch { .. }));
}

#[test]
fn snapshot_closure_accounts_for_the_profile_header() {
    let mut s = door(Limits::default());
    take_key(&mut s);
    let exported_len = s.export_snapshot_json().unwrap().len();

    // Force the closure diagnostics so the reported worst-case numbers can be read back.
    let starved = Limits {
        max_snapshot_bytes: 1,
        max_snapshot_nodes: 1,
        ..Limits::default()
    };
    let err = compile_world_bytes_with_limits(&scenario("locked_door.json"), starved).unwrap_err();
    let number_after = |needle: &str| -> usize {
        let m = err
            .diagnostics
            .iter()
            .map(|d| d.message.as_str())
            .find(|m| m.contains(needle))
            .unwrap();
        let tail = &m[m.find(needle).unwrap() + needle.len()..];
        tail.split(|c: char| !c.is_ascii_digit())
            .next()
            .unwrap()
            .parse()
            .unwrap()
    };
    let worst_bytes = number_after("worst-case expanded snapshot size (");
    let worst_nodes = number_after("worst-case expanded snapshot node count (");
    // 1024-byte envelope + the 94-byte `execution_profile_id` header line; 16 nodes + 1 string node.
    assert!(worst_bytes >= 1024 + 94, "{worst_bytes}");
    assert!(worst_nodes >= 17, "{worst_nodes}");
    // And the bound is conservative: it covers a real export (which contains that header line).
    assert!(
        worst_bytes >= exported_len,
        "{worst_bytes} < {exported_len}"
    );
}

// ---- experimental capacity profile (exp/capacity) --------------------------------------------

#[test]
fn capacity_profile_is_a_distinct_identity_and_raises_every_ceiling() {
    let c = Limits::capacity_experimental();
    let d = Limits::default();
    // The conservative identity is untouched; the capacity profile is a different identity.
    assert_ne!(c.execution_profile_id(), d.execution_profile_id());
    assert_eq!(Limits::from_parts(c.execution_profile(), c.admission()), c);
    // Nothing is lowered, and each structural and counted ceiling is at least the conservative one.
    assert!(c.max_entities >= d.max_entities && c.max_props_per_kind >= d.max_props_per_kind);
    assert!(c.max_actions >= d.max_actions && c.max_triggers >= d.max_triggers);
    assert!(c.max_predicate_evals_step >= d.max_predicate_evals_step);
    assert!(c.max_predicate_evals_observe >= d.max_predicate_evals_observe);
    assert!(c.max_affordances_total >= d.max_affordances_total);
    assert!(c.max_snapshot_bytes >= d.max_snapshot_bytes);
    // Depth limits are deliberately unchanged.
    assert_eq!(c.max_predicate_depth, d.max_predicate_depth);
    assert_eq!(c.max_json_depth, d.max_json_depth);
}
