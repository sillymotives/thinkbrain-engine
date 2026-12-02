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
      "schema_version": "thinkbrain-core-exp-0",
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
    let r_pred = session.step(act("check_absent_pred", &[]));
    assert!(matches!(r_pred, StepOutcome::Refused(ref r) if r.code == "not_eligible"));

    // Effect over absent relation target fails closed and rolls back earlier provisional mutation!
    let r_eff = session.step(act("touch_absent_effect", &[]));
    assert!(matches!(r_eff, StepOutcome::Refused(ref r) if r.code == "absent_relation_target"));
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
      "schema_version": "thinkbrain-core-exp-0",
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
      "schema_version": "thinkbrain-core-exp-0",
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
      "schema_version": "thinkbrain-core-exp-0",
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
      "schema_version": "thinkbrain-core-exp-0",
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
    let r = session.step(act("read_container_summary", &[]));
    assert!(
        matches!(r, StepOutcome::Refused(ref rf) if rf.code == "incompatible_property_reference")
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
      "schema_version": "thinkbrain-core-exp-0",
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
          "schema_version": "thinkbrain-core-exp-0",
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

    assert!(
        matches!(session.step(act("inc_reject", &[])), StepOutcome::Refused(ref r) if r.code == "int_overflow")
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

    assert!(
        matches!(session.step(act("dec_reject", &[])), StepOutcome::Refused(ref r) if r.code == "int_underflow")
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
      "schema_version": "thinkbrain-core-exp-0",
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

    let out = session.step(act("mutate_then_reject", &[]));
    match out {
        StepOutcome::Refused(r) => {
            assert_eq!(r.code, "denied");
            // Refusal MUST render against COMMITTED state only (never PROVISIONAL_LEAK_TOKEN or rolled secret_roll)!
            assert_eq!(r.message, "Refused at PUBLIC_SAFE_LABEL (0).");
            assert!(!r.message.contains("PROVISIONAL_LEAK_TOKEN"));
            assert!(!r.message.contains("PROVISIONAL_EMIT"));
        }
        other => panic!("expected Refused, got {other:?}"),
    }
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

    let mut v = base_val.clone();
    v["props"].as_object_mut().unwrap().remove("brass_key");
    assert_reject(
        &mut session,
        serde_json::to_string(&v).unwrap().as_bytes(),
        |e| matches!(e, RestoreError::MissingEntity(id) if id == "brass_key"),
    );

    // 6. Unknown property, missing property, wrong type, over-max_bytes text
    let mut v = base_val.clone();
    v["props"]["iron_door"]["extra"] = serde_json::json!(true);
    assert_reject(
        &mut session,
        serde_json::to_string(&v).unwrap().as_bytes(),
        |e| matches!(e, RestoreError::UnknownProperty { .. }),
    );

    let mut v = base_val.clone();
    v["props"]["iron_door"]
        .as_object_mut()
        .unwrap()
        .remove("locked");
    assert_reject(
        &mut session,
        serde_json::to_string(&v).unwrap().as_bytes(),
        |e| matches!(e, RestoreError::MissingProperty { .. }),
    );

    let mut v = base_val.clone();
    v["props"]["iron_door"]["locked"] = serde_json::json!("not_a_bool");
    assert_reject(
        &mut session,
        serde_json::to_string(&v).unwrap().as_bytes(),
        |e| matches!(e, RestoreError::InvalidPropertyValue { .. }),
    );

    let mut v = base_val.clone();
    v["props"]["player"]["name"] = serde_json::json!("X".repeat(100));
    assert_reject(
        &mut session,
        serde_json::to_string(&v).unwrap().as_bytes(),
        |e| matches!(e, RestoreError::InvalidPropertyValue { .. }),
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
      "schema_version": "thinkbrain-core-exp-0",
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
      "schema_version": "thinkbrain-core-exp-0",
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
