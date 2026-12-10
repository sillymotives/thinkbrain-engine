//! ADR-003 D1-D3: conservative defaults, execution-profile identity, snapshot contract exp-2 (sparse, the only format).

use serde_json::{Value as J, json};
use std::collections::BTreeMap;
use std::path::PathBuf;
use thinkbrain_core::{
    AdmissionLimits, EXECUTION_PROFILE_ID_PREFIX, EXPERIMENTAL_SNAPSHOT_VERSION, Event,
    ExecutionProfile, Limits, RestoreError, Session, compile_world_bytes,
    compile_world_bytes_with_limits,
};

/// Golden values were computed independently (Python `hashlib`) from the documented canonical form.
const CONSERVATIVE_CANONICAL: &str = r#"{"max_affordances_total":64,"max_candidates_per_action":256,"max_effect_depth":8,"max_effect_steps":256,"max_media_cues_step":16,"max_mutable_edges":2048,"max_narrative_bytes":16384,"max_observe_bytes":32768,"max_predicate_depth":32,"max_predicate_evals_observe":4000,"max_predicate_evals_step":2000,"max_rng_samples_step":64,"max_snapshot_bytes":2097152,"max_snapshot_nodes":131072,"snapshot_format":2}"#;
const CONSERVATIVE_PROFILE_ID: &str =
    "4d27100c197340319b58fbd86600d409aa2f6315c497ef54272c4106e7d1997c";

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
fn explicit_expanded_admission_preserves_conservative_defaults_and_execution_profile() {
    let old = Limits::conservative();
    assert_eq!(old.max_source_bytes, 256 * 1024);
    assert_eq!(old.max_json_nodes, 20_000);
    assert_eq!(old.admission(), AdmissionLimits::conservative());
    assert_eq!(Limits::default(), old);
    let d = Limits::expanded();
    assert_eq!(
        d.admission(),
        AdmissionLimits {
            max_json_depth: 32,
            max_source_bytes: 1024 * 1024,
            max_json_nodes: 100_000,
            max_kinds: 64,
            max_props_per_kind: 128,
            max_entities: 2_048,
            max_relations: 128,
            max_actions: 256,
            max_triggers: 256,
            max_views: 64,
            max_endings: 64,
            max_blocks: 512,
        }
    );
    assert_eq!(d.execution_profile(), old.execution_profile());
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
    back.max_source_bytes = Limits::conservative().max_source_bytes;
    back.max_json_nodes = Limits::conservative().max_json_nodes;
    assert_eq!(back, Limits::conservative());
}

#[test]
fn ordinary_callers_get_conservative_admission_and_expanded_is_explicit() {
    let mut big = scenario("locked_door.json");
    big.resize(Limits::conservative().max_source_bytes + 1, b' ');
    assert!(compile_world_bytes_with_limits(&big, Limits::conservative()).is_err());
    assert!(compile_world_bytes(&big).is_err());
    assert!(compile_world_bytes_with_limits(&big, Limits::expanded()).is_ok());
    big.resize(Limits::expanded().max_source_bytes, b' ');
    assert!(compile_world_bytes_with_limits(&big, Limits::expanded()).is_ok());
    big.push(b' ');
    assert!(compile_world_bytes_with_limits(&big, Limits::expanded()).is_err());
    assert!(compile_world_bytes_with_limits(&big, Limits::workshop_experimental()).is_ok());
}

#[test]
fn limits_round_trip_through_parts() {
    for l in [
        Limits::conservative(),
        Limits::expanded(),
        Limits::workshop_experimental(),
        Limits::workshop_open_horizon(),
    ] {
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
        "thinkbrain/execution-profile/exp-2-sparse-persistence\n"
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
    assert_eq!(keys.len(), 15);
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
            "max_effect_depth",
            Limits {
                max_effect_depth: 7,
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
            "df56bc532603d9337cfc713cdd6d90ef3b849a1c52569acc2899d05b6798b9da",
        ),
        (
            "errant_record.json",
            "4667b3a625f5ca68f3dd5aa6ea10fa53372e2334ab562cc74e99c6733a0fc4de",
        ),
        (
            "the_witness.json",
            "af1704494121ae9e2e7d7506d13c84d50ecea3ef44b2b99894d861bc128b1412",
        ),
        (
            "merchants_stall.json",
            "c98a43e9746c9141ab607fa7c9c94bdd3eb8cd5942fe19c1893a98791e2e0fe8",
        ),
        (
            "the_relay_tape.json",
            "ffcb175475713d4e82ad52a72e42eeb1b46d327afe2bbed18611b670ad6fa223",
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

// ---- snapshot contract exp-2 (sparse, the only format) ----------------------------------------------------------------

fn snapshot_of(s: &Session) -> J {
    serde_json::from_str(&s.export_snapshot_json().unwrap()).unwrap()
}

#[test]
fn snapshot_carries_version_exp_2_and_profile_id_and_round_trips() {
    assert_eq!(EXPERIMENTAL_SNAPSHOT_VERSION, "thinkbrain-snapshot-exp-2");
    let mut a = door(Limits::default());
    take_key(&mut a);
    let snap = snapshot_of(&a);
    assert_eq!(snap["snapshot_schema_version"], "thinkbrain-snapshot-exp-2");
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
    let mut conservative = door(Limits::conservative());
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
