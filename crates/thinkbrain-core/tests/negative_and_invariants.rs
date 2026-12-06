use std::collections::BTreeMap;
use std::path::PathBuf;
use thinkbrain_core::{
    DecimalU64, DiagnosticCode, Event, Limits, ObserveError, RestoreError, Session, StepOutcome,
    Value, compile_world_bytes, compile_world_bytes_with_limits,
};

fn scenario_bytes(name: &str) -> Vec<u8> {
    let mut p = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    p.push("../../fixtures/scenarios");
    p.push(name);
    std::fs::read(&p).unwrap()
}

fn act(action_id: &str, pairs: &[(&str, &str)]) -> Event {
    let mut bindings = BTreeMap::new();
    for (k, v) in pairs {
        bindings.insert((*k).to_owned(), (*v).to_owned());
    }
    Event::PlayerAction {
        action_id: action_id.to_owned(),
        bindings,
    }
}

#[test]
fn absent_relation_target_semantics_in_predicates_effects_and_views() {
    let world_json = r#"{
      "schema_version": "thinkbrain-core-exp-1",
      "world_id": "absent_rel_test",
      "kinds": {
        "Actor": { "properties": { "flag": { "type": "bool", "default": false } } },
        "Room": { "properties": { "name": { "type": "text", "max_bytes": 32, "default": "Nowhere" } } }
      },
      "relations": {
        "in_room": { "from_kinds": ["Actor"], "to_kinds": ["Room"], "cardinality": "many_to_one", "mutable": true }
      },
      "entities": [
        { "id": "hero", "kind": "Actor", "props": { "flag": false } },
        { "id": "hall", "kind": "Room", "props": { "name": "Hall" } }
      ],
      "initial_relations": [],
      "actions": [
        {
          "id": "check_absent_pred",
          "label": "Check pred",
          "params": {},
          "allow_when": { "op": "prop_eq", "entity": { "rel_target": "in_room", "of": "hero" }, "prop": "name", "value": "Hall" },
          "discover_when": { "op": "true" },
          "rules": [{ "effects": [{ "op": "set_prop", "entity": "hero", "prop": "flag", "value": true }] }]
        },
        {
          "id": "touch_absent_effect",
          "label": "Touch absent target",
          "params": {},
          "allow_when": { "op": "true" },
          "discover_when": { "op": "true" },
          "rules": [
            {
              "effects": [
                { "op": "set_prop", "entity": "hero", "prop": "flag", "value": true },
                { "op": "set_prop", "entity": { "rel_target": "in_room", "of": "hero" }, "prop": "name", "value": "Changed" }
              ]
            }
          ]
        }
      ],
      "views": [
        {
          "id": "where",
          "title": "Where",
          "sections": [
            { "kind": "text", "fallback": "At: {rel_target(in_room, hero).name}" }
          ]
        }
      ]
    }"#;

    let world = compile_world_bytes(world_json.as_bytes()).expect("compile");
    let mut session = Session::new(world, 1);

    // Predicate over absent relation target evaluates deterministically to false (not_eligible).
    let r_pred = session.step_with_diagnostics(act("check_absent_pred", &[]));
    assert!(
        matches!(r_pred.outcome, StepOutcome::Refused(ref r) if r.code == "action_unavailable")
    );
    assert_eq!(
        r_pred.diagnostic.as_ref().map(|d| d.code.as_str()),
        Some("not_eligible")
    );

    // Effect over absent relation target fails closed and rolls back earlier provisional mutation!
    let r_eff = session.step_with_diagnostics(act("touch_absent_effect", &[]));
    assert!(matches!(r_eff.outcome, StepOutcome::Refused(ref r) if r.code == "action_refused"));
    assert_eq!(
        r_eff.diagnostic.as_ref().map(|d| d.code.as_str()),
        Some("absent_relation_target")
    );
    assert_eq!(session.step_count(), 0);
    assert_eq!(
        session.inspect_debug().props["hero"]["flag"],
        Value::Bool(false)
    );

    // View slot over absent relation target fails closed cleanly with AbsentRelationTarget.
    let obs_err = session
        .observe()
        .expect_err("expected AbsentRelationTarget");
    assert_eq!(
        obs_err,
        ObserveError::AbsentRelationTarget {
            rel: "in_room".to_owned(),
            entity: "hero".to_owned(),
        }
    );
}

#[test]
fn incompatible_property_references_compile_time_and_runtime() {
    // 1. Compile-time: unknown property on exact kind, type mismatch, entity_ref rejected, chained 2-hop rejected.
    let bad_prop = r#"{
      "schema_version": "thinkbrain-core-exp-1",
      "world_id": "bad_prop",
      "kinds": { "A": { "properties": { "x": { "type": "int", "default": 0 } } } },
      "entities": [{ "id": "a1", "kind": "A" }],
      "actions": [{
        "id": "go", "label": "Go", "params": {},
        "allow_when": { "op": "prop_eq", "entity": "a1", "prop": "nonexistent", "value": 1 },
        "discover_when": { "op": "true" },
        "rules": [{ "effects": [] }]
      }]
    }"#;
    let err = compile_world_bytes(bad_prop.as_bytes()).expect_err("must fail");
    assert!(
        err.diagnostics
            .iter()
            .any(|d| d.code == DiagnosticCode::UnknownReference)
    );

    let bad_type_copy = r#"{
      "schema_version": "thinkbrain-core-exp-1",
      "world_id": "bad_copy",
      "kinds": { "A": { "properties": { "x": { "type": "int", "default": 0 }, "s": { "type": "text", "max_bytes": 16, "default": "" } } } },
      "entities": [{ "id": "a1", "kind": "A" }],
      "actions": [{
        "id": "go", "label": "Go", "params": {},
        "allow_when": { "op": "true" }, "discover_when": { "op": "true" },
        "rules": [{ "effects": [{ "op": "copy_prop", "from_entity": "a1", "from_prop": "x", "to_entity": "a1", "to_prop": "s" }] }]
      }]
    }"#;
    let err = compile_world_bytes(bad_type_copy.as_bytes()).expect_err("must fail");
    assert!(
        err.diagnostics
            .iter()
            .any(|d| d.code == DiagnosticCode::TypeMismatch)
    );

    let bad_entity_ref_type = r#"{
      "schema_version": "thinkbrain-core-exp-1",
      "world_id": "bad_ref_prop",
      "kinds": { "A": { "properties": { "target": { "type": "entity_ref", "default": "a1" } } } },
      "entities": [{ "id": "a1", "kind": "A" }],
      "actions": []
    }"#;
    let err =
        compile_world_bytes(bad_entity_ref_type.as_bytes()).expect_err("must reject entity_ref");
    assert!(
        err.diagnostics
            .iter()
            .any(|d| d.code == DiagnosticCode::InvalidSchema)
    );

    // 2. Runtime: multi-kind 1-hop rel_target resolves to a kind lacking `summary`.
    let runtime_incompat = r#"{
      "schema_version": "thinkbrain-core-exp-1",
      "world_id": "multi_kind_prop",
      "kinds": {
        "Actor": { "properties": { "name": { "type": "text", "max_bytes": 32, "default": "A" }, "touched": { "type": "bool", "default": false } } },
        "Room": { "properties": { "name": { "type": "text", "max_bytes": 32, "default": "R" }, "summary": { "type": "text", "max_bytes": 32, "default": "S" } } }
      },
      "relations": {
        "contained_in": { "from_kinds": ["Actor"], "to_kinds": ["Room", "Actor"], "cardinality": "many_to_one", "mutable": true }
      },
      "entities": [
        { "id": "p1", "kind": "Actor", "props": { "name": "One" } },
        { "id": "p2", "kind": "Actor", "props": { "name": "Two" } },
        { "id": "r1", "kind": "Room", "props": { "name": "Hall", "summary": "Stone" } }
      ],
      "initial_relations": [{ "rel": "contained_in", "from": "p1", "to": "p2" }],
      "actions": [{
        "id": "read_container_summary",
        "label": "Read summary",
        "params": {},
        "allow_when": { "op": "true" },
        "discover_when": { "op": "true" },
        "rules": [{
          "effects": [
            { "op": "set_prop", "entity": "p1", "prop": "touched", "value": true },
            { "op": "emit", "text": "{rel_target(contained_in, p1).summary}" }
          ]
        }]
      }],
      "views": [{
        "id": "v",
        "title": "V",
        "sections": [{ "kind": "text", "fallback": "{rel_target(contained_in, p1).summary}" }]
      }]
    }"#;
    let world = compile_world_bytes(runtime_incompat.as_bytes())
        .expect("compiles because Room has summary");
    let mut session = Session::new(world, 0);

    // Step fails closed with incompatible_property_reference and rolls back `touched`.
    let r = session.step_with_diagnostics(act("read_container_summary", &[]));
    assert!(matches!(r.outcome, StepOutcome::Refused(ref rf) if rf.code == "action_refused"));
    assert_eq!(
        r.diagnostic.as_ref().map(|d| d.code.as_str()),
        Some("incompatible_property_reference")
    );
    assert_eq!(
        session.inspect_debug().props["p1"]["touched"],
        Value::Bool(false)
    );

    // Observe also fails closed cleanly.
    let oe = session
        .observe()
        .expect_err("expected IncompatiblePropertyReference");
    assert_eq!(
        oe,
        ObserveError::IncompatiblePropertyReference {
            entity: "p2".to_owned(),
            kind: "Actor".to_owned(),
            prop: "summary".to_owned(),
        }
    );
}

#[test]
fn arithmetic_overflow_underflow_and_unknown_bound_policy() {
    // Unknown bound policy must fail compilation (never silently default to clamp!).
    let bad_policy = r#"{
      "schema_version": "thinkbrain-core-exp-1",
      "world_id": "bad_policy",
      "kinds": { "C": { "properties": { "n": { "type": "int", "default": 0, "overflow_policy": "rejetc" } } } },
      "entities": [{ "id": "c", "kind": "C" }],
      "actions": []
    }"#;
    let err = compile_world_bytes(bad_policy.as_bytes()).expect_err("must reject typo policy");
    assert!(
        err.diagnostics
            .iter()
            .any(|d| d.code == DiagnosticCode::InvalidBoundPolicy)
    );

    // Extreme i64::MAX + 1 and i64::MIN - 1 under both clamp and reject policies.
    let overflow_world = format!(
        r#"{{
          "schema_version": "thinkbrain-core-exp-1",
          "world_id": "arith_bounds",
          "kinds": {{
            "Counter": {{
              "properties": {{
                "clamped_hi": {{ "type": "int", "default": {}, "overflow_policy": "clamp", "underflow_policy": "clamp" }},
                "reject_hi":  {{ "type": "int", "default": {}, "overflow_policy": "reject", "underflow_policy": "reject" }},
                "clamped_lo": {{ "type": "int", "default": {}, "overflow_policy": "clamp", "underflow_policy": "clamp" }},
                "reject_lo":  {{ "type": "int", "default": {}, "overflow_policy": "reject", "underflow_policy": "reject" }}
              }}
            }}
          }},
          "entities": [{{ "id": "c", "kind": "Counter" }}],
          "actions": [
            {{ "id": "inc_clamp",  "label": "a", "params": {{}}, "allow_when": {{"op":"true"}}, "discover_when": {{"op":"true"}}, "rules": [{{"effects": [{{"op":"adjust_int","entity":"c","prop":"clamped_hi","delta":10}}]}}] }},
            {{ "id": "inc_reject", "label": "b", "params": {{}}, "allow_when": {{"op":"true"}}, "discover_when": {{"op":"true"}}, "rules": [{{"effects": [{{"op":"adjust_int","entity":"c","prop":"reject_hi","delta":1}}]}}] }},
            {{ "id": "dec_clamp",  "label": "c", "params": {{}}, "allow_when": {{"op":"true"}}, "discover_when": {{"op":"true"}}, "rules": [{{"effects": [{{"op":"adjust_int","entity":"c","prop":"clamped_lo","delta":-10}}]}}] }},
            {{ "id": "dec_reject", "label": "d", "params": {{}}, "allow_when": {{"op":"true"}}, "discover_when": {{"op":"true"}}, "rules": [{{"effects": [{{"op":"adjust_int","entity":"c","prop":"reject_lo","delta":-1}}]}}] }}
          ]
        }}"#,
        i64::MAX,
        i64::MAX,
        i64::MIN,
        i64::MIN
    );
    let world = compile_world_bytes(overflow_world.as_bytes()).expect("compile");
    let mut session = Session::new(world, 0);

    assert!(matches!(
        session.step(act("inc_clamp", &[])),
        StepOutcome::Committed { .. }
    ));
    assert_eq!(
        session.inspect_debug().props["c"]["clamped_hi"],
        Value::Int(i64::MAX)
    );

    let r_ov = session.step_with_diagnostics(act("inc_reject", &[]));
    assert!(matches!(r_ov.outcome, StepOutcome::Refused(ref r) if r.code == "action_refused"));
    assert_eq!(
        r_ov.diagnostic.as_ref().map(|d| d.code.as_str()),
        Some("int_overflow")
    );
    assert_eq!(
        session.inspect_debug().props["c"]["reject_hi"],
        Value::Int(i64::MAX)
    );

    assert!(matches!(
        session.step(act("dec_clamp", &[])),
        StepOutcome::Committed { .. }
    ));
    assert_eq!(
        session.inspect_debug().props["c"]["clamped_lo"],
        Value::Int(i64::MIN)
    );

    let r_un = session.step_with_diagnostics(act("dec_reject", &[]));
    assert!(matches!(r_un.outcome, StepOutcome::Refused(ref r) if r.code == "action_refused"));
    assert_eq!(
        r_un.diagnostic.as_ref().map(|d| d.code.as_str()),
        Some("int_underflow")
    );
    assert_eq!(
        session.inspect_debug().props["c"]["reject_lo"],
        Value::Int(i64::MIN)
    );
}

#[test]
fn execution_budgets_enforced_across_eligibility_execution_observation_and_enumeration() {
    let raw = scenario_bytes("the_witness.json");

    // 1. Eligibility budget exhaustion (max_predicate_evals_step = 1 fails on multi-clause allow_when).
    let lim_elig = Limits {
        max_predicate_evals_step: 1,
        ..Default::default()
    };
    let w_elig = compile_world_bytes_with_limits(&raw, lim_elig).expect("compile");
    let mut s_elig = Session::new(w_elig, 0);
    let r = s_elig.step(act(
        "confront",
        &[
            ("witness", "elena"),
            ("a", "claim_coat"),
            ("b", "claim_curfew"),
        ],
    ));
    assert!(matches!(r, StepOutcome::BudgetExceeded { .. }));
    assert_eq!(s_elig.step_count(), 0);

    // 2. Effect execution budget exhaustion rolls back provisional mutations + RNG completely!
    let raw_errant = scenario_bytes("errant_record.json");
    let lim_eff = Limits {
        max_effect_steps: 1,
        ..Default::default()
    };
    let w_eff = compile_world_bytes_with_limits(&raw_errant, lim_eff).expect("compile");
    let mut s_eff = Session::new(w_eff, 999);
    let before = s_eff.inspect_debug();
    // quiet_audit_check has 2 effects (roll_int + emit); hitting limit=1 must roll back roll_int & RNG!
    let r_eff = s_eff.step(act("quiet_audit_check", &[]));
    assert!(matches!(r_eff, StepOutcome::BudgetExceeded { .. }));
    assert_eq!(s_eff.inspect_debug(), before);

    // 3. Observation View budget exhaustion.
    let lim_obs = Limits {
        max_predicate_evals_observe: 1,
        ..Default::default()
    };
    let w_obs = compile_world_bytes_with_limits(&raw, lim_obs).expect("compile");
    let s_obs = Session::new(w_obs, 0);
    assert!(matches!(
        s_obs.observe(),
        Err(ObserveError::BudgetExceeded(_))
    ));

    // 4. Candidate enumeration budget exhaustion (confront has 1 * 3 * 3 = 9 candidates; cap at 4).
    let lim_enum = Limits {
        max_candidates_per_action: 4,
        ..Default::default()
    };
    let w_enum = compile_world_bytes_with_limits(&raw, lim_enum).expect("compile");
    let s_enum = Session::new(w_enum, 0);
    assert!(matches!(
        s_enum.observe(),
        Err(ObserveError::BudgetExceeded(ref m)) if m.contains("candidate enumeration budget")
    ));
}

#[test]
fn refusal_outputs_never_disclose_rolled_back_or_provisional_state() {
    let world_json = r#"{
      "schema_version": "thinkbrain-core-exp-1",
      "world_id": "refusal_disclosure_check",
      "kinds": {
        "Vault": {
          "properties": {
            "label": { "type": "text", "max_bytes": 64, "default": "PUBLIC_SAFE_LABEL" },
            "secret_roll": { "type": "int", "default": 0, "min": 0, "max": 999, "overflow_policy": "clamp", "underflow_policy": "clamp" }
          }
        }
      },
      "entities": [{ "id": "v", "kind": "Vault" }],
      "actions": [{
        "id": "mutate_then_reject",
        "label": "Try secret",
        "params": {},
        "allow_when": { "op": "true" },
        "discover_when": { "op": "true" },
        "rules": [{
          "effects": [
            { "op": "roll_int", "entity": "v", "prop": "secret_roll", "min": 100, "max": 999 },
            { "op": "set_prop", "entity": "v", "prop": "label", "value": "PROVISIONAL_LEAK_TOKEN" },
            { "op": "emit", "text": "PROVISIONAL_EMIT {v.label} {v.secret_roll}" },
            { "op": "reject", "code": "denied", "text": "Refused at {v.label} ({v.secret_roll})." }
          ]
        }]
      }]
    }"#;
    let world = compile_world_bytes(world_json.as_bytes()).expect("compile");
    let mut session = Session::new(world, 12345);
    let before = session.inspect_debug();

    let rep = session.step_with_diagnostics(act("mutate_then_reject", &[]));
    match &rep.outcome {
        StepOutcome::Refused(r) => {
            // Player-facing refusal is scrubbed after provisional/RNG mutation (zero disclosure!).
            assert_eq!(r.code, "action_refused");
            assert_eq!(r.message, "That action could not be completed.");
            assert!(!r.message.contains("PROVISIONAL_LEAK_TOKEN"));
            assert!(!r.message.contains("PROVISIONAL_EMIT"));
        }
        other => panic!("expected Refused, got {other:?}"),
    }
    let diag = rep.diagnostic.expect("debug diagnostic");
    assert_eq!(diag.code, "denied");
    // Even the debug detail renders against COMMITTED state only (never provisional/rolled values!).
    assert!(diag.detail.contains("Refused at PUBLIC_SAFE_LABEL (0)."));
    assert!(!diag.detail.contains("PROVISIONAL_LEAK_TOKEN"));
    assert!(!diag.detail.contains("PROVISIONAL_EMIT"));
    // State, step, and RNG rolled back bit-for-bit.
    assert_eq!(session.inspect_debug(), before);
}

#[test]
fn complete_snapshot_validation_negative_matrix_preserves_active_session() {
    let world = compile_world_bytes(&scenario_bytes("locked_door.json")).expect("compile");
    let mut session = Session::new(world, 777);
    // Advance once so session has non-initial state we can verify stays untouched.
    assert!(matches!(
        session.step(act("take_item", &[("item", "brass_key")])),
        StepOutcome::Committed {
            step: DecimalU64(1),
            ..
        }
    ));
    let baseline_dbg = session.inspect_debug();
    let valid_snap_str = session.export_snapshot_json().expect("export");
    let base_val: serde_json::Value = serde_json::from_str(&valid_snap_str).unwrap();

    // Helper: mutate snapshot JSON, attempt restore, verify expected error AND untouched session.
    let assert_reject = |sess: &mut Session, bytes: &[u8], check: fn(&RestoreError) -> bool| {
        let err = sess
            .restore_snapshot_bytes(bytes)
            .expect_err("snapshot must be rejected");
        assert!(check(&err), "unexpected RestoreError: {err:?}");
        assert_eq!(sess.inspect_debug(), baseline_dbg);
    };

    // 1. Malformed JSON & duplicate keys
    assert_reject(&mut session, b"{not json", |e| {
        matches!(e, RestoreError::InvalidJson(_))
    });
    assert_reject(&mut session, br#"{"a":1,"a":2}"#, |e| {
        matches!(e, RestoreError::InvalidJson(_))
    });

    // 2. Wrong snapshot schema version
    let mut v = base_val.clone();
    v["snapshot_schema_version"] = serde_json::json!("bad-v9");
    assert_reject(
        &mut session,
        serde_json::to_string(&v).unwrap().as_bytes(),
        |e| matches!(e, RestoreError::UnsupportedSnapshotVersion(_)),
    );

    // 3. Mismatched world_id & world_digest
    let mut v = base_val.clone();
    v["world_id"] = serde_json::json!("other_world");
    assert_reject(
        &mut session,
        serde_json::to_string(&v).unwrap().as_bytes(),
        |e| matches!(e, RestoreError::WorldIdMismatch { .. }),
    );

    let mut v = base_val.clone();
    v["world_digest"] =
        serde_json::json!("0000000000000000000000000000000000000000000000000000000000000000");
    assert_reject(
        &mut session,
        serde_json::to_string(&v).unwrap().as_bytes(),
        |e| matches!(e, RestoreError::WorldDigestMismatch { .. }),
    );

    // 4. Immutable relation tampering (Kai's Correction #1!)
    let mut v = base_val.clone();
    v["rels"]["door_to"] = serde_json::json!([["iron_door", "anteroom"]]);
    assert_reject(
        &mut session,
        serde_json::to_string(&v).unwrap().as_bytes(),
        |e| matches!(e, RestoreError::ImmutableRelationModified(r) if r == "door_to"),
    );

    // 5. Unknown entity & missing entity in props
    let mut v = base_val.clone();
    v["props"]["ghost"] = serde_json::json!({});
    assert_reject(
        &mut session,
        serde_json::to_string(&v).unwrap().as_bytes(),
        |e| matches!(e, RestoreError::UnknownEntity(id) if id == "ghost"),
    );

    // (Dense-only "missing entity" case retired: in the sparse format an entity with no
    // deviations is simply absent, which is the canonical state, not an error.)

    // 6. Unknown property, wrong type, over-max_bytes text
    let mut v = base_val.clone();
    v["props"]["iron_door"]["extra"] = serde_json::json!(true);
    assert_reject(
        &mut session,
        serde_json::to_string(&v).unwrap().as_bytes(),
        |e| matches!(e, RestoreError::UnknownProperty { .. }),
    );

    // (Dense-only "missing property" case retired for the same reason.)

    let mut v = base_val.clone();
    v["props"]["iron_door"]["locked"] = serde_json::json!("not_a_bool");
    assert_reject(
        &mut session,
        serde_json::to_string(&v).unwrap().as_bytes(),
        |e| matches!(e, RestoreError::InvalidPropertyValue { .. }),
    );

    let mut v = base_val.clone();
    v["props"]["player"] = serde_json::json!({ "name": "Clerk" });
    assert_reject(
        &mut session,
        serde_json::to_string(&v).unwrap().as_bytes(),
        // An immutable slot is world data, never snapshot data -- even when the value is unchanged.
        |e| matches!(e, RestoreError::ImmutablePropertyModified { .. }),
    );

    // 7. Unknown relation, endpoint kind mismatch, many_to_one cardinality violation
    let mut v = base_val.clone();
    v["rels"]["bogus_rel"] = serde_json::json!([]);
    assert_reject(
        &mut session,
        serde_json::to_string(&v).unwrap().as_bytes(),
        |e| matches!(e, RestoreError::UnknownRelation(r) if r == "bogus_rel"),
    );

    let mut v = base_val.clone();
    v["rels"]["contained_in"] = serde_json::json!([["anteroom", "vault"]]);
    assert_reject(
        &mut session,
        serde_json::to_string(&v).unwrap().as_bytes(),
        |e| matches!(e, RestoreError::RelationKindMismatch { .. }),
    );

    let mut v = base_val.clone();
    v["rels"]["contained_in"] =
        serde_json::json!([["brass_key", "anteroom"], ["brass_key", "player"]]);
    assert_reject(
        &mut session,
        serde_json::to_string(&v).unwrap().as_bytes(),
        |e| matches!(e, RestoreError::CardinalityViolation(_)),
    );

    // 8. Invalid ending ID & invalid/overflowing u64 decimal string
    let mut v = base_val.clone();
    v["ended"] = serde_json::json!("nonexistent_ending");
    assert_reject(
        &mut session,
        serde_json::to_string(&v).unwrap().as_bytes(),
        |e| matches!(e, RestoreError::InvalidEnding(_)),
    );

    let mut v = base_val.clone();
    v["rng_state"] = serde_json::json!("18446744073709551616"); // 2^64 overflow
    assert_reject(
        &mut session,
        serde_json::to_string(&v).unwrap().as_bytes(),
        |e| matches!(e, RestoreError::InvalidU64 { field, .. } if field == "rng_state"),
    );
}

#[test]
fn compiler_rejects_cycles_while_true_immutable_mutation_and_digest_stability() {
    // 1. Circular predicate rejected at compile time.
    let cyclic = r#"{
      "schema_version": "thinkbrain-core-exp-1",
      "world_id": "cyclic_preds",
      "kinds": { "A": { "properties": {} } },
      "entities": [{ "id": "a", "kind": "A" }],
      "predicates": {
        "p1": { "params": {}, "expr": { "op": "call_pred", "name": "p2" } },
        "p2": { "params": {}, "expr": { "op": "call_pred", "name": "p1" } }
      },
      "actions": []
    }"#;
    let err = compile_world_bytes(cyclic.as_bytes()).expect_err("must reject cycle");
    assert!(
        err.diagnostics
            .iter()
            .any(|d| d.code == DiagnosticCode::CircularPredicate)
    );

    // 2. while_true trigger rejected cleanly.
    let while_true = r#"{
      "schema_version": "thinkbrain-core-exp-1",
      "world_id": "bad_trigger",
      "kinds": { "A": { "properties": {} } },
      "entities": [{ "id": "a", "kind": "A" }],
      "actions": [],
      "triggers": [{ "id": "t", "activation": "while_true", "when": { "op": "true" }, "effects": [] }]
    }"#;
    let err = compile_world_bytes(while_true.as_bytes()).expect_err("must reject while_true");
    assert!(
        err.diagnostics
            .iter()
            .any(|d| d.code == DiagnosticCode::InvalidSchema)
    );

    // 3. Canonical world_digest is whitespace-invariant yet changes on any semantic change.
    let raw = scenario_bytes("the_witness.json");
    let w1 = compile_world_bytes(&raw).expect("compile w1");
    let compact =
        serde_json::to_vec(&serde_json::from_slice::<serde_json::Value>(&raw).unwrap()).unwrap();
    let w2 = compile_world_bytes(&compact).expect("compile w2");
    assert_eq!(w1.world_digest(), w2.world_digest());

    let mut modified: serde_json::Value = serde_json::from_slice(&raw).unwrap();
    modified["entities"][0]["props"]["name"] = serde_json::json!("Helena");
    let w3 = compile_world_bytes(&serde_json::to_vec(&modified).unwrap()).expect("compile w3");
    assert_ne!(w1.world_digest(), w3.world_digest());
}

#[test]
fn strict_nested_schema_rejects_unknown_keys_typos_malformed_optionals_and_conflicts() {
    // 1. Misspelled rule guard "whne" must NEVER silently become an unconditional rule!
    let typo_rule_guard = r#"{
      "schema_version": "thinkbrain-core-exp-1",
      "world_id": "typo_guard",
      "kinds": { "A": { "properties": { "x": { "type": "bool", "default": false } } } },
      "entities": [{ "id": "a", "kind": "A" }],
      "actions": [{
        "id": "go", "label": "Go", "params": {},
        "allow_when": { "op": "true" }, "discover_when": { "op": "true" },
        "rules": [{
          "whne": { "op": "prop_eq", "entity": "a", "prop": "x", "value": true },
          "effects": [{ "op": "set_prop", "entity": "a", "prop": "x", "value": true }]
        }]
      }]
    }"#;
    let err = compile_world_bytes(typo_rule_guard.as_bytes()).expect_err("must reject whne");
    assert!(
        err.diagnostics
            .iter()
            .any(|d| d.code == DiagnosticCode::InvalidSchema && d.path.contains("whne"))
    );

    // 2. Misspelled bound policy key ("overflw_policy") in int property rejected.
    let typo_policy_key = r#"{
      "schema_version": "thinkbrain-core-exp-1",
      "world_id": "typo_policy_key",
      "kinds": { "A": { "properties": { "n": { "type": "int", "default": 0, "overflw_policy": "reject" } } } },
      "entities": [{ "id": "a", "kind": "A" }],
      "actions": []
    }"#;
    let err = compile_world_bytes(typo_policy_key.as_bytes()).expect_err("must reject typo key");
    assert!(
        err.diagnostics
            .iter()
            .any(|d| d.code == DiagnosticCode::InvalidSchema && d.path.contains("overflw_policy"))
    );

    // 3. Malformed optional fields (non-string action.category, non-string view text section title).
    let bad_category = r#"{
      "schema_version": "thinkbrain-core-exp-1",
      "world_id": "bad_cat",
      "kinds": { "A": { "properties": {} } },
      "entities": [{ "id": "a", "kind": "A" }],
      "actions": [{
        "id": "go", "category": 123, "label": "Go", "params": {},
        "allow_when": { "op": "true" }, "discover_when": { "op": "true" },
        "rules": [{ "effects": [] }]
      }]
    }"#;
    let err = compile_world_bytes(bad_category.as_bytes()).expect_err("must reject int category");
    assert!(
        err.diagnostics
            .iter()
            .any(|d| d.code == DiagnosticCode::TypeMismatch)
    );

    let bad_view_title = r#"{
      "schema_version": "thinkbrain-core-exp-1",
      "world_id": "bad_vtitle",
      "kinds": { "A": { "properties": {} } },
      "entities": [{ "id": "a", "kind": "A" }],
      "actions": [],
      "views": [{
        "id": "v", "title": "V",
        "sections": [{ "kind": "text", "title": 999, "text": "hi" }]
      }]
    }"#;
    let err =
        compile_world_bytes(bad_view_title.as_bytes()).expect_err("must reject int section title");
    assert!(
        err.diagnostics
            .iter()
            .any(|d| d.code == DiagnosticCode::TypeMismatch)
    );

    // 4. Conflicting text representations ("text" combined with "fallback" or "variants").
    let conflicting_text = r#"{
      "schema_version": "thinkbrain-core-exp-1",
      "world_id": "conflict_text",
      "kinds": { "A": { "properties": {} } },
      "entities": [{ "id": "a", "kind": "A" }],
      "actions": [{
        "id": "go", "label": "Go", "params": {},
        "allow_when": { "op": "true" }, "discover_when": { "op": "true" },
        "rules": [{ "effects": [{ "op": "emit", "text": "one", "fallback": "two" }] }]
      }]
    }"#;
    let err = compile_world_bytes(conflicting_text.as_bytes())
        .expect_err("must reject conflicting text/fallback");
    assert!(
        err.diagnostics
            .iter()
            .any(|d| d.code == DiagnosticCode::InvalidSchema)
    );

    // 5. Unknown nested key inside predicate op & effect op.
    let bad_pred_key = r#"{
      "schema_version": "thinkbrain-core-exp-1",
      "world_id": "bad_pred_key",
      "kinds": { "A": { "properties": {} } },
      "entities": [{ "id": "a", "kind": "A" }],
      "actions": [{
        "id": "go", "label": "Go", "params": {},
        "allow_when": { "op": "true", "extra": 1 }, "discover_when": { "op": "true" },
        "rules": [{ "effects": [] }]
      }]
    }"#;
    assert!(compile_world_bytes(bad_pred_key.as_bytes()).is_err());
}

#[test]
fn bounded_observation_empty_short_circuit_intermediate_steps_depth_and_metadata() {
    // 1. Short-circuit empty candidate set: 20 x 20 x 0 must NOT exhaust max_candidates_per_action = 5!
    let mut ents = Vec::new();
    for i in 0..20 {
        ents.push(format!(r#"{{ "id": "a_{i}", "kind": "A" }}"#));
        ents.push(format!(r#"{{ "id": "b_{i}", "kind": "B" }}"#));
    }
    let empty_set_world = format!(
        r#"{{
          "schema_version": "thinkbrain-core-exp-1",
          "world_id": "empty_short_circuit",
          "kinds": {{ "A": {{ "properties": {{}} }}, "B": {{ "properties": {{}} }}, "C": {{ "properties": {{}} }} }},
          "entities": [{}],
          "actions": [{{
            "id": "triple",
            "label": "Triple",
            "params": {{ "a": {{ "kind": "A" }}, "b": {{ "kind": "B" }}, "c": {{ "kind": "C" }} }},
            "allow_when": {{ "op": "true" }},
            "discover_when": {{ "op": "true" }},
            "rules": [{{ "effects": [] }}]
          }}]
        }}"#,
        ents.join(",")
    );
    let lim_short = Limits {
        max_candidates_per_action: 5,
        ..Default::default()
    };
    let w_short =
        compile_world_bytes_with_limits(empty_set_world.as_bytes(), lim_short).expect("compile");
    let s_short = Session::new(w_short, 0);
    let obs = s_short
        .observe()
        .expect("empty candidate set must short-circuit");
    assert!(obs.affordances.is_empty());

    // 2. Intermediate candidate enumeration steps ARE charged (10 x 10 x 10 with cap=8 fails before leaf 10).
    let mut ents2 = Vec::new();
    for i in 0..10 {
        ents2.push(format!(r#"{{ "id": "a_{i}", "kind": "A" }}"#));
        ents2.push(format!(r#"{{ "id": "b_{i}", "kind": "B" }}"#));
        ents2.push(format!(r#"{{ "id": "c_{i}", "kind": "C" }}"#));
    }
    let dense_world = format!(
        r#"{{
          "schema_version": "thinkbrain-core-exp-1",
          "world_id": "intermediate_budget",
          "kinds": {{ "A": {{ "properties": {{}} }}, "B": {{ "properties": {{}} }}, "C": {{ "properties": {{}} }} }},
          "entities": [{}],
          "actions": [{{
            "id": "triple",
            "label": "Triple",
            "params": {{ "a": {{ "kind": "A" }}, "b": {{ "kind": "B" }}, "c": {{ "kind": "C" }} }},
            "allow_when": {{ "op": "false" }},
            "discover_when": {{ "op": "true" }},
            "rules": [{{ "effects": [] }}]
          }}]
        }}"#,
        ents2.join(",")
    );
    let lim_inter = Limits {
        max_candidates_per_action: 8,
        ..Default::default()
    };
    let w_inter =
        compile_world_bytes_with_limits(dense_world.as_bytes(), lim_inter).expect("compile");
    let s_inter = Session::new(w_inter, 0);
    assert!(matches!(
        s_inter.observe(),
        Err(ObserveError::BudgetExceeded(ref m)) if m.contains("candidate enumeration budget")
    ));

    // 3. Predicate call depth bound enforced in BOTH step() and observe().
    let deep_pred_world = r#"{
      "schema_version": "thinkbrain-core-exp-1",
      "world_id": "deep_pred",
      "kinds": { "A": { "properties": {} } },
      "entities": [{ "id": "a", "kind": "A" }],
      "predicates": {
        "p1": { "params": {}, "expr": { "op": "call_pred", "name": "p2" } },
        "p2": { "params": {}, "expr": { "op": "call_pred", "name": "p3" } },
        "p3": { "params": {}, "expr": { "op": "call_pred", "name": "p4" } },
        "p4": { "params": {}, "expr": { "op": "true" } }
      },
      "actions": [{
        "id": "go", "label": "Go", "params": {},
        "allow_when": { "op": "call_pred", "name": "p1" },
        "discover_when": { "op": "true" },
        "rules": [{ "effects": [] }]
      }]
    }"#;
    let lim_depth = Limits {
        max_predicate_depth: 3,
        ..Default::default()
    };
    let w_depth =
        compile_world_bytes_with_limits(deep_pred_world.as_bytes(), lim_depth).expect("compile");
    let mut s_depth = Session::new(w_depth, 0);
    assert!(matches!(
        s_depth.step(act("go", &[])),
        StepOutcome::BudgetExceeded { .. }
    ));
    assert!(matches!(
        s_depth.observe(),
        Err(ObserveError::BudgetExceeded(ref m)) if m.contains("depth")
    ));

    // 4. Observation metadata byte accounting catches tiny max_observe_bytes even with empty sections.
    let lim_meta = Limits {
        max_observe_bytes: 16,
        ..Default::default()
    };
    let w_meta = compile_world_bytes_with_limits(&scenario_bytes("locked_door.json"), lim_meta)
        .expect("compile");
    let s_meta = Session::new(w_meta, 0);
    assert!(matches!(
        s_meta.observe(),
        Err(ObserveError::BudgetExceeded(ref m)) if m.contains("byte budget")
    ));
}

#[test]
fn snapshot_closure_large_defaults_and_growing_mutable_relations() {
    // 1. Repeated large default text: small source JSON (< 4 KiB) expands to ~70 KiB snapshot,
    //    exceeding a tight max_source_bytes (16 KiB) yet round-tripping cleanly under max_snapshot_bytes!
    let big_default = "A".repeat(1024);
    let mut ents = Vec::new();
    for i in 0..48 {
        ents.push(format!(r#"{{ "id": "doc_{i}", "kind": "Doc" }}"#));
    }
    let large_defaults_world = format!(
        r#"{{
          "schema_version": "thinkbrain-core-exp-1",
          "world_id": "large_defaults",
          "kinds": {{
            "Doc": {{ "properties": {{ "body": {{ "type": "text", "max_bytes": 1024, "default": "{big_default}" }} }} }}
          }},
          "entities": [{}],
          "actions": [{{
            "id": "edit", "label": "Edit", "params": {{}},
            "allow_when": {{ "op": "true" }}, "discover_when": {{ "op": "true" }},
            "rules": [{{ "effects": [{{ "op": "set_prop", "entity": "doc_0", "prop": "body", "value": "x" }}] }}]
          }}]
        }}"#,
        ents.join(",")
    );
    assert!(large_defaults_world.len() < 16 * 1024);
    // 48 * (1024 * 6 + 2) + overhead ~= 298 KiB worst-case with 6x JSON escaping.
    let lim_tight_src = Limits {
        max_source_bytes: 16 * 1024,
        max_snapshot_bytes: 384 * 1024,
        ..Default::default()
    };
    let w_big = compile_world_bytes_with_limits(large_defaults_world.as_bytes(), lim_tight_src)
        .expect("compile under coherent snapshot closure");
    // `body` is writable (an action sets it), so the closure charges every Doc for it. A snapshot
    // holding a full-size value in each is larger than the source limit and must round-trip.
    let mut s_big = Session::new(w_big.clone(), 1);
    let mut doc: serde_json::Value =
        serde_json::from_str(&s_big.export_snapshot_json().expect("export")).unwrap();
    for i in 0..48 {
        doc["props"][format!("doc_{i}")] = serde_json::json!({ "body": "B".repeat(1024) });
    }
    s_big
        .restore_snapshot_bytes(serde_json::to_string(&doc).unwrap().as_bytes())
        .expect("full-size values restore");
    // One byte over the declared max_bytes is refused, and nothing changes.
    let before = s_big.export_snapshot_json().unwrap();
    doc["props"]["doc_7"]["body"] = serde_json::json!("B".repeat(1025));
    assert!(matches!(
        s_big.restore_snapshot_bytes(serde_json::to_string(&doc).unwrap().as_bytes()),
        Err(RestoreError::InvalidPropertyValue { .. })
    ));
    assert_eq!(s_big.export_snapshot_json().unwrap(), before);
    let snap = before;
    assert!(
        snap.len() > 48 * 1024,
        "expanded snapshot ({}) must exceed max_source_bytes (16 KiB)",
        snap.len()
    );
    let mut s_restored = Session::new(w_big, 0);
    s_restored
        .restore_snapshot_bytes(snap.as_bytes())
        .expect("valid expanded snapshot must restore cleanly");
    assert_eq!(s_restored.inspect_debug(), s_big.inspect_debug());

    // 2. Compile-time snapshot closure rejects an expansion bomb whose worst-case exceeds max_snapshot_bytes.
    let lim_bomb = Limits {
        max_snapshot_bytes: 8 * 1024,
        ..Default::default()
    };
    let err = compile_world_bytes_with_limits(large_defaults_world.as_bytes(), lim_bomb)
        .expect_err("must reject world exceeding snapshot closure bound");
    assert!(
        err.diagnostics
            .iter()
            .any(|d| d.code == DiagnosticCode::LimitExceeded)
    );

    // 3. Growing mutable many_to_many relation store round-trips cleanly and enforces max_mutable_edges.
    let graph_world = r#"{
      "schema_version": "thinkbrain-core-exp-1",
      "world_id": "growing_rels",
      "kinds": { "Node": { "properties": {} } },
      "relations": {
        "linked": { "from_kinds": ["Node"], "to_kinds": ["Node"], "cardinality": "many_to_many", "mutable": true }
      },
      "entities": [
        { "id": "n0", "kind": "Node" },
        { "id": "n1", "kind": "Node" },
        { "id": "n2", "kind": "Node" },
        { "id": "n3", "kind": "Node" }
      ],
      "actions": [{
        "id": "link", "label": "Link",
        "params": { "a": { "kind": "Node" }, "b": { "kind": "Node" } },
        "allow_when": { "op": "true" }, "discover_when": { "op": "true" },
        "rules": [{ "effects": [{ "op": "set_rel", "rel": "linked", "from": "$a", "to": "$b" }] }]
      }]
    }"#;
    let lim_edges = Limits {
        max_mutable_edges: 3,
        ..Default::default()
    };
    let w_graph =
        compile_world_bytes_with_limits(graph_world.as_bytes(), lim_edges).expect("compile");
    let mut s_graph = Session::new(w_graph.clone(), 0);
    for (a, b) in [("n0", "n1"), ("n1", "n2"), ("n2", "n3")] {
        assert!(matches!(
            s_graph.step(act("link", &[("a", a), ("b", b)])),
            StepOutcome::Committed { .. }
        ));
    }
    // 4th edge exceeds max_mutable_edges (3) -> fails closed cleanly with full rollback!
    let rep_over = s_graph.step_with_diagnostics(act("link", &[("a", "n3"), ("b", "n0")]));
    assert!(matches!(rep_over.outcome, StepOutcome::Refused(ref r) if r.code == "action_refused"));
    assert_eq!(
        rep_over.diagnostic.as_ref().map(|d| d.code.as_str()),
        Some("mutable_edge_limit")
    );
    // Export & restore of the 3-edge session succeeds cleanly; tampered 4-edge snapshot fails closed!
    let g_snap = s_graph.export_snapshot_json().expect("export");
    let mut s_graph2 = Session::new(w_graph, 0);
    s_graph2
        .restore_snapshot_bytes(g_snap.as_bytes())
        .expect("restore 3 edges");
    assert_eq!(s_graph2.inspect_debug(), s_graph.inspect_debug());

    let mut tampered: serde_json::Value = serde_json::from_str(&g_snap).unwrap();
    tampered["rels"]["linked"] =
        serde_json::json!([["n0", "n1"], ["n1", "n2"], ["n2", "n3"], ["n3", "n0"]]);
    let err = s_graph2
        .restore_snapshot_bytes(serde_json::to_string(&tampered).unwrap().as_bytes())
        .expect_err("4 edges must fail restore");
    assert!(matches!(
        err,
        RestoreError::MutableEdgeLimitExceeded { count: 4, max: 3 }
    ));
    assert_eq!(s_graph2.inspect_debug(), s_graph.inspect_debug());
}

#[test]
fn discovery_and_refusal_safety_hidden_vs_nonexistent_and_rng_provisional_branches() {
    // 1. Hidden vs nonexistent vs wrong-kind bindings produce IDENTICAL player-facing refusals,
    //    while separate debug diagnostics distinguish them clearly for authors.
    let witness_world = compile_world_bytes(&scenario_bytes("the_witness.json")).expect("compile");
    let mut s_wit = Session::new(witness_world, 0);

    let r_nonexistent = s_wit.step_with_diagnostics(act(
        "confront",
        &[
            ("witness", "elena"),
            ("a", "claim_curfew"),
            ("b", "does_not_exist"),
        ],
    ));
    let r_wrong_kind = s_wit.step_with_diagnostics(act(
        "confront",
        &[("witness", "elena"), ("a", "claim_curfew"), ("b", "elena")],
    ));
    let r_hidden_ineligible = s_wit.step_with_diagnostics(act(
        "confront",
        &[
            ("witness", "elena"),
            ("a", "claim_curfew"),
            ("b", "claim_ferry"),
        ],
    ));

    assert_eq!(r_nonexistent.outcome, r_wrong_kind.outcome);
    assert_eq!(r_nonexistent.outcome, r_hidden_ineligible.outcome);
    assert!(matches!(
        r_nonexistent.outcome,
        StepOutcome::Refused(ref r) if r.code == "action_unavailable"
            && !r.message.contains("claim_ferry")
            && !r.message.contains("does_not_exist")
    ));
    assert_eq!(
        r_nonexistent.diagnostic.as_ref().map(|d| d.code.as_str()),
        Some("invalid_bindings")
    );
    assert_eq!(
        r_wrong_kind.diagnostic.as_ref().map(|d| d.code.as_str()),
        Some("invalid_bindings")
    );
    assert_eq!(
        r_hidden_ineligible
            .diagnostic
            .as_ref()
            .map(|d| d.code.as_str()),
        Some("not_eligible")
    );

    // 2. Refusal branches influenced by RNG (`choose_weighted`) or provisional mutation MUST NOT
    //    disclose which rolled-back branch ran in player-facing output.
    let rng_branch_world = r#"{
      "schema_version": "thinkbrain-core-exp-1",
      "world_id": "rng_refusal_branch",
      "kinds": { "Die": { "properties": { "flag": { "type": "bool", "default": false } } } },
      "entities": [{ "id": "d", "kind": "Die" }],
      "actions": [{
        "id": "gamble_reject",
        "label": "Gamble",
        "params": {},
        "allow_when": { "op": "true" },
        "discover_when": { "op": "true" },
        "rules": [{
          "effects": [{
            "op": "choose_weighted",
            "options": [
              { "weight": 1, "effects": [{ "op": "reject", "code": "branch_low", "text": "SECRET_BRANCH_LOW" }] },
              { "weight": 1, "effects": [{ "op": "reject", "code": "branch_high", "text": "SECRET_BRANCH_HIGH" }] }
            ]
          }]
        }]
      }]
    }"#;
    let w_rng = compile_world_bytes(rng_branch_world.as_bytes()).expect("compile");
    let mut saw_low = false;
    let mut saw_high = false;
    for seed in 0..32u64 {
        let mut s = Session::new(w_rng.clone(), seed);
        let before = s.inspect_debug();
        let rep = s.step_with_diagnostics(act("gamble_reject", &[]));
        // Player-facing outcome is identical & scrubbed across both RNG branches!
        assert!(matches!(
            rep.outcome,
            StepOutcome::Refused(ref r) if r.code == "action_refused"
                && r.message == "That action could not be completed."
        ));
        assert_eq!(s.inspect_debug(), before);
        match rep.diagnostic.as_ref().map(|d| d.code.as_str()) {
            Some("branch_low") => saw_low = true,
            Some("branch_high") => saw_high = true,
            other => panic!("unexpected debug code: {other:?}"),
        }
    }
    assert!(
        saw_low && saw_high,
        "test must exercise both RNG refusal branches"
    );
}

#[test]
fn transactional_boundaries_checked_step_overflow_and_metered_rng_rejection_sampling() {
    // 1. Checked step counter at u64::MAX fails closed instead of silently saturating.
    let world = compile_world_bytes(&scenario_bytes("locked_door.json")).expect("compile");
    let mut session = Session::new(world, 42);
    let snap = session.export_snapshot_json().expect("export");
    let mut at_max: serde_json::Value = serde_json::from_str(&snap).unwrap();
    at_max["step"] = serde_json::json!(u64::MAX.to_string());
    session
        .restore_snapshot_bytes(serde_json::to_string(&at_max).unwrap().as_bytes())
        .expect("restore u64::MAX step");
    assert_eq!(session.step_count(), u64::MAX);
    let before_max = session.inspect_debug();

    let rep = session.step_with_diagnostics(act("take_item", &[("item", "brass_key")]));
    assert!(matches!(rep.outcome, StepOutcome::Refused(ref r) if r.code == "action_refused"));
    assert_eq!(
        rep.diagnostic.as_ref().map(|d| d.code.as_str()),
        Some("step_counter_overflow")
    );
    assert_eq!(session.inspect_debug(), before_max);

    // 2. Metered RNG charges EVERY SplitMix64 sample inside randbelow's rejection-sampling loop!
    // span = (i64::MAX - (-1) + 1) = 2^63 + 1 has ~50% rejection rate on sample #1.
    let stop: u128 = (1u128 << 63) + 1;
    let limit: u128 =
        thinkbrain_core::rng::U64_MODULUS - (thinkbrain_core::rng::U64_MODULUS % stop);
    let rejecting_seed = (0u64..1024)
        .find(|&s| (thinkbrain_core::rng::next_u64(s).1 as u128) >= limit)
        .expect("must find seed that triggers rejection sampling on sample #1");

    let mut samples = 0usize;
    let _ = thinkbrain_core::rng::randbelow_metered(rejecting_seed, stop, &mut || {
        samples += 1;
        Ok::<(), ()>(())
    })
    .expect("unbounded metered draw");
    assert!(
        samples >= 2,
        "selected seed must require >= 2 SplitMix64 samples, got {samples}"
    );

    let rng_world = format!(
        r#"{{
          "schema_version": "thinkbrain-core-exp-1",
          "world_id": "metered_rejection",
          "kinds": {{ "Die": {{ "properties": {{ "val": {{ "type": "int", "default": 0, "overflow_policy": "clamp", "underflow_policy": "clamp" }} }} }} }},
          "entities": [{{ "id": "d", "kind": "Die" }}],
          "actions": [{{
            "id": "roll", "label": "Roll", "params": {{}},
            "allow_when": {{ "op": "true" }}, "discover_when": {{ "op": "true" }},
            "rules": [{{ "effects": [{{ "op": "roll_int", "entity": "d", "prop": "val", "min": -1, "max": {} }}] }}]
          }}]
        }}"#,
        i64::MAX
    );
    // With max_rng_samples_step = 1, the rejection retry MUST exhaust the budget and roll back!
    let lim_one = Limits {
        max_rng_samples_step: 1,
        ..Default::default()
    };
    let w_one = compile_world_bytes_with_limits(rng_world.as_bytes(), lim_one).expect("compile");
    let mut s_one = Session::new(w_one, rejecting_seed);
    let before_rng = s_one.inspect_debug();
    let rep_budget = s_one.step_with_diagnostics(act("roll", &[]));
    assert!(matches!(
        rep_budget.outcome,
        StepOutcome::BudgetExceeded { .. }
    ));
    assert_eq!(
        rep_budget.diagnostic.as_ref().map(|d| d.code.as_str()),
        Some("budget_exceeded")
    );
    assert_eq!(s_one.inspect_debug(), before_rng);

    // With sufficient sample budget, the exact same seed commits deterministically.
    let w_ok = compile_world_bytes(rng_world.as_bytes()).expect("compile");
    let mut s_ok = Session::new(w_ok, rejecting_seed);
    assert!(matches!(
        s_ok.step(act("roll", &[])),
        StepOutcome::Committed {
            step: DecimalU64(1),
            ..
        }
    ));
}

#[test]
fn snapshot_closure_escaped_text_6x_bound_relation_metadata_and_depth_coherence() {
    // 1. Worst-case 6x JSON escaping: control chars (\u0000, \u0001, \u001f), quotes ("), backslashes (\).
    // Build a 512-byte text string packed mostly with control chars + quotes + backslashes.
    let mut nasty = String::with_capacity(512);
    for i in 0..512 {
        match i % 8 {
            0 => nasty.push('\u{0000}'),
            1 => nasty.push('\u{0001}'),
            2 => nasty.push('\u{001f}'),
            3 => nasty.push('"'),
            4 => nasty.push('\\'),
            _ => nasty.push('\u{0007}'),
        }
    }
    assert_eq!(nasty.len(), 512);
    let escaped_literal = serde_json::to_string(&nasty).unwrap();
    // 20 entities * 512 raw bytes = 10,240 raw bytes, but JSON-escaped size is ~50+ KiB (up to 61,440B at 6x)!
    let mut ents = Vec::new();
    for i in 0..20 {
        ents.push(format!(r#"{{ "id": "e_{i}", "kind": "Note" }}"#));
    }
    let escaped_world = format!(
        r#"{{
          "schema_version": "thinkbrain-core-exp-1",
          "world_id": "escaped_defaults",
          "kinds": {{
            "Note": {{ "properties": {{ "body": {{ "type": "text", "max_bytes": 512, "default": {escaped_literal} }} }} }}
          }},
          "entities": [{}],
          "actions": [{{
            "id": "edit", "label": "Edit", "params": {{}},
            "allow_when": {{ "op": "true" }}, "discover_when": {{ "op": "true" }},
            "rules": [{{ "effects": [{{ "op": "set_prop", "entity": "e_0", "prop": "body", "value": "x" }}] }}]
          }}]
        }}"#,
        ents.join(",")
    );

    // A naive 1x estimate (~12 KiB) would allow max_snapshot_bytes = 32 KiB, yet the actual exported
    // snapshot with control-char escaping exceeds 32 KiB! Compiler MUST reject at compile time.
    let lim_underestimated = Limits {
        max_snapshot_bytes: 32 * 1024,
        ..Default::default()
    };
    let err = compile_world_bytes_with_limits(escaped_world.as_bytes(), lim_underestimated)
        .expect_err("must reject world whose 6x escaped snapshot exceeds max_snapshot_bytes");
    assert!(
        err.diagnostics
            .iter()
            .any(|d| d.code == DiagnosticCode::LimitExceeded)
    );

    // Under a coherent 6x bound (80 KiB > ~64 KiB worst-case), compile + export + restore MUST succeed
    // and preserve every control char, quote, and backslash bit-for-bit!
    let lim_ok = Limits {
        max_snapshot_bytes: 80 * 1024,
        ..Default::default()
    };
    let w_esc = compile_world_bytes_with_limits(escaped_world.as_bytes(), lim_ok)
        .expect("compile under coherent 6x bound");
    // A different, equally nasty value in every entity (a value equal to the default is not stored).
    let mut alt = nasty.clone();
    alt.replace_range(0..1, "\u{0002}");
    let mut s_esc = Session::new(w_esc.clone(), 1);
    let mut esc_doc: serde_json::Value =
        serde_json::from_str(&s_esc.export_snapshot_json().expect("export")).unwrap();
    for i in 0..20 {
        esc_doc["props"][format!("e_{i}")] = serde_json::json!({ "body": alt });
    }
    s_esc
        .restore_snapshot_bytes(serde_json::to_string(&esc_doc).unwrap().as_bytes())
        .expect("escaped values restore");
    let snap = s_esc.export_snapshot_json().expect("export");
    assert!(
        snap.len() > 32 * 1024 && snap.len() <= 80 * 1024,
        "actual escaped snapshot ({} B) must exceed 32 KiB and stay within 80 KiB",
        snap.len()
    );
    let mut s_esc2 = Session::new(w_esc, 0);
    s_esc2
        .restore_snapshot_bytes(snap.as_bytes())
        .expect("escaped snapshot must restore cleanly");
    assert_eq!(
        s_esc2.inspect_debug().props["e_0"]["body"],
        Value::Text(alt)
    );

    // 2. Relation-map metadata overhead: many mutable relations with long names must be counted
    //    even when max_mutable_edges == 0!
    let mut rel_defs = Vec::new();
    for i in 0..32 {
        rel_defs.push(format!(
            r#""mutable_relation_metadata_name_{i:02}": {{ "from_kinds": ["N"], "to_kinds": ["N"], "cardinality": "many_to_many", "mutable": true }}"#
        ));
    }
    let meta_rels_world = format!(
        r#"{{
          "schema_version": "thinkbrain-core-exp-1",
          "world_id": "rel_meta_closure",
          "kinds": {{ "N": {{ "properties": {{}} }} }},
          "relations": {{ {} }},
          "entities": [{{ "id": "n0", "kind": "N" }}],
          "actions": []
        }}"#,
        rel_defs.join(",")
    );
    // Compact closure: envelope (512) + world id + 32 * (6 + 34-byte name) ~= 1.8 KB. A 1,500 B cap
    // must fail closed at compile time, while 2,048 B must admit it and the real export must fit.
    let lim_small_meta = Limits {
        max_mutable_edges: 0,
        max_snapshot_bytes: 1_500,
        ..Default::default()
    };
    let err = compile_world_bytes_with_limits(meta_rels_world.as_bytes(), lim_small_meta)
        .expect_err("must count mutable relation-map metadata against max_snapshot_bytes");
    assert!(
        err.diagnostics
            .iter()
            .any(|d| d.code == DiagnosticCode::LimitExceeded)
    );
    let lim_ok_meta = Limits {
        max_mutable_edges: 0,
        max_snapshot_bytes: 2_048,
        ..Default::default()
    };
    let w_meta = compile_world_bytes_with_limits(meta_rels_world.as_bytes(), lim_ok_meta)
        .expect("compile with coherent relation metadata bound");
    let s_meta = Session::new(w_meta.clone(), 0);
    let m_snap = s_meta.export_snapshot_json().expect("export");
    assert!(m_snap.len() <= 2_048);
    let mut s_meta2 = Session::new(w_meta, 0);
    s_meta2
        .restore_snapshot_bytes(m_snap.as_bytes())
        .expect("restore");

    // 3. Snapshot depth coherence:
    //    - A world with mutable relations has source depth 4 (`relations.link.from_kinds[0]`) and
    //      snapshot depth 4 (`rels.link[0][0]`): fails closed at depth 3, succeeds + round-trips at depth 4.
    //    - A minimal relation-less world has source depth 3 (`entities[0].id`) and snapshot depth 2
    //      (`props.n0`): compiles + round-trips cleanly at depth 3.
    let shallow_rel_world = r#"{
      "schema_version": "thinkbrain-core-exp-1",
      "world_id": "depth_coherence",
      "kinds": { "N": { "properties": {} } },
      "relations": { "link": { "from_kinds": ["N"], "to_kinds": ["N"], "cardinality": "many_to_one", "mutable": true } },
      "entities": [{ "id": "n0", "kind": "N" }, { "id": "n1", "kind": "N" }],
      "initial_relations": [{ "rel": "link", "from": "n0", "to": "n1" }],
      "actions": []
    }"#;
    let lim_depth_3 = Limits {
        max_json_depth: 3,
        ..Default::default()
    };
    let err = compile_world_bytes_with_limits(shallow_rel_world.as_bytes(), lim_depth_3.clone())
        .expect_err("max_json_depth = 3 must fail closed on a world with relations");
    assert!(err.diagnostics.iter().any(|d| d.message.contains("depth")));

    let lim_depth_4 = Limits {
        max_json_depth: 4,
        ..Default::default()
    };
    let w_d4 = compile_world_bytes_with_limits(shallow_rel_world.as_bytes(), lim_depth_4)
        .expect("max_json_depth = 4 compiles and supports mutable-edge snapshot closure");
    let s_d4 = Session::new(w_d4.clone(), 0);
    let d4_snap = s_d4.export_snapshot_json().expect("export depth 4");
    let mut s_d4_restored = Session::new(w_d4, 0);
    s_d4_restored
        .restore_snapshot_bytes(d4_snap.as_bytes())
        .expect("depth 4 snapshot with mutable edge must restore cleanly");
    assert_eq!(s_d4_restored.inspect_debug(), s_d4.inspect_debug());

    let minimal_depth3_world = r#"{
      "schema_version": "thinkbrain-core-exp-1",
      "world_id": "depth3_minimal",
      "kinds": { "N": {} },
      "entities": [{ "id": "n0", "kind": "N" }],
      "actions": []
    }"#;
    let w_d3 = compile_world_bytes_with_limits(minimal_depth3_world.as_bytes(), lim_depth_3)
        .expect("minimal relation-less world compiles at depth 3");
    let s_d3 = Session::new(w_d3.clone(), 0);
    let d3_snap = s_d3.export_snapshot_json().expect("export depth 3");
    let mut s_d3_restored = Session::new(w_d3, 0);
    s_d3_restored
        .restore_snapshot_bytes(d3_snap.as_bytes())
        .expect("minimal world snapshot restores cleanly at depth 3");
    assert_eq!(s_d3_restored.inspect_debug(), s_d3.inspect_debug());
}
