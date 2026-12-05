//! exp-1 shared-rules prototype (`call`, `first_match`, `emit.select`): negative and semantic
//! tests for the KAI-017 acceptance conditions. Experimental; not a frozen format.

use serde_json::{Value as J, json};
use std::collections::BTreeMap;
use thinkbrain_core::{Event, Limits, Session, StepOutcome, compile_world_bytes_with_limits};

fn world(blocks: J, effects: J, triggers: J) -> J {
    json!({
        "schema_version": "thinkbrain-core-exp-1",
        "world_id": "rules_proto",
        "kinds": { "Thing": { "properties": {
            "name": { "type": "text", "max_bytes": 32, "default": "" },
            "v": { "type": "int", "default": 0, "min": -100, "max": 100,
                   "overflow_policy": "clamp", "underflow_policy": "clamp" },
            "flag": { "type": "bool", "default": false }
        } } },
        "relations": { "owner": { "from_kinds": ["Thing"], "to_kinds": ["Thing"],
                                  "cardinality": "many_to_one", "mutable": true } },
        "entities": [
            { "id": "e1", "kind": "Thing", "props": { "name": "E1" } },
            { "id": "e2", "kind": "Thing", "props": { "name": "E2" } }
        ],
        "initial_relations": [],
        "blocks": blocks,
        "actions": [ { "id": "go", "category": "t", "label": "Go",
            "params": { "x": { "kind": "Thing" } },
            "allow_when": { "op": "true" }, "discover_when": { "op": "true" },
            "rules": [ { "effects": effects } ] } ],
        "triggers": triggers,
        "views": [],
        "endings": []
    })
}

fn compile(w: &J, limits: Limits) -> Result<thinkbrain_core::CompiledWorld, Vec<String>> {
    compile_world_bytes_with_limits(w.to_string().as_bytes(), limits).map_err(|e| {
        e.diagnostics
            .iter()
            .map(|d| format!("{:?}@{}", d.code, d.path))
            .collect()
    })
}

fn session(w: &J) -> Session {
    Session::new(compile(w, Limits::default()).expect("compiles"), 7)
}

fn go(s: &mut Session) -> (StepOutcome, Option<String>) {
    let mut b = BTreeMap::new();
    b.insert("x".to_owned(), "e1".to_owned());
    let r = s.step_with_diagnostics(Event::PlayerAction {
        action_id: "go".to_owned(),
        bindings: b,
    });
    let code = r.diagnostic.as_ref().map(|d| format!("{d:?}"));
    (r.outcome, code)
}

fn narrative(o: &StepOutcome) -> Vec<String> {
    match o {
        StepOutcome::Committed { narrative, .. } => narrative.clone(),
        other => panic!("expected commit, got {other:?}"),
    }
}

fn set_name(entity: &str, text: &str) -> J {
    json!({ "op": "set_prop", "entity": entity, "prop": "name", "value": text })
}

// ---- schema gating -----------------------------------------------------------------------

#[test]
fn exp0_worlds_reject_exp1_constructs() {
    let mut w = world(
        json!({}),
        json!([{ "op": "emit", "text": "hi" }]),
        json!([]),
    );
    w["schema_version"] = json!("thinkbrain-core-exp-0");
    let e = compile(&w, Limits::default()).unwrap_err();
    assert!(e.iter().any(|d| d.contains("blocks")), "{e:?}");

    let mut w = world(
        json!({}),
        json!([{ "op": "call", "block": "b", "args": {} }]),
        json!([]),
    );
    w.as_object_mut().unwrap().remove("blocks");
    w["schema_version"] = json!("thinkbrain-core-exp-0");
    assert!(compile(&w, Limits::default()).is_err());
}

#[test]
fn exp1_identity_differs_from_exp0() {
    let w = world(
        json!({}),
        json!([{ "op": "emit", "text": "hi" }]),
        json!([]),
    );
    let c = compile(&w, Limits::default()).unwrap();
    let plain = Limits::default().execution_profile_id();
    assert_ne!(c.execution_profile_id(), plain);
    assert_eq!(c.schema_version(), "thinkbrain-core-exp-1");
}

// ---- lexical isolation (condition 2) -----------------------------------------------------

#[test]
fn shadowing_callee_param_does_not_leak_to_caller() {
    let blocks = json!({ "inner": { "params": { "x": "Thing" },
        "effects": [ set_name("$x", "changed"), { "op": "emit", "text": "in {$x.name}" } ] } });
    let effects = json!([
        { "op": "call", "block": "inner", "args": { "x": "e2" } },
        { "op": "emit", "text": "out {$x.name}" }
    ]);
    let mut s = session(&world(blocks, effects, json!([])));
    let (o, _) = go(&mut s);
    // the callee saw E2 (now renamed), the caller still sees E1 after the call returns
    assert_eq!(
        narrative(&o),
        vec!["in changed".to_owned(), "out E1".to_owned()]
    );
}

#[test]
fn reject_in_call_uses_callee_bindings_against_committed_state_and_unwinds() {
    let blocks = json!({ "boom": { "params": { "x": "Thing" }, "effects": [
        { "op": "reject", "code": "nope", "text": "refused for {$x.name}" } ] } });
    // (a) entering a frame does not itself taint: with no prior mutation the player sees the
    // authored text, rendered with the callee's binding (E2) against committed state.
    let clean = json!([
        { "op": "emit", "text": "never shown" },
        { "op": "call", "block": "boom", "args": { "x": "e2" } },
        set_name("e2", "after")
    ]);
    let mut s = session(&world(blocks.clone(), clean, json!([])));
    let before = s.export_snapshot_json().unwrap();
    let (o, diag) = go(&mut s);
    assert!(diag.unwrap().contains("nope"));
    match o {
        StepOutcome::Refused(r) => assert_eq!(r.message, "refused for E2"),
        other => panic!("{other:?}"),
    }
    assert_eq!(
        s.export_snapshot_json().unwrap(),
        before,
        "full rollback, later effects never ran"
    );

    // (b) after a provisional mutation the player message is scrubbed (taint), the authored
    // text stays in the diagnostic and still shows committed state ("E2", not "after"/"changed").
    let tainted = json!([
        set_name("e2", "provisional"),
        { "op": "call", "block": "boom", "args": { "x": "e2" } },
        set_name("e2", "after")
    ]);
    let mut s = session(&world(blocks, tainted, json!([])));
    let before = s.export_snapshot_json().unwrap();
    let (o, diag) = go(&mut s);
    match o {
        StepOutcome::Refused(r) => assert_eq!(r.code, "action_refused"),
        other => panic!("{other:?}"),
    }
    assert!(diag.unwrap().contains("refused for E2"));
    assert_eq!(s.export_snapshot_json().unwrap(), before);
}

#[test]
fn first_match_and_choose_weighted_inherit_the_lexical_frame() {
    let blocks = json!({ "b": { "params": { "x": "Thing" }, "effects": [
        { "op": "first_match", "arms": [
            { "when": { "op": "true" },
              "effects": [ { "op": "choose_weighted", "options": [
                  { "weight": 1, "effects": [ { "op": "emit", "text": "w {$x.name}" } ] } ] } ] } ] } ] } });
    let effects = json!([ { "op": "call", "block": "b", "args": { "x": "e2" } } ]);
    let mut s = session(&world(blocks, effects, json!([])));
    assert_eq!(narrative(&go(&mut s).0), vec!["w E2".to_owned()]);
}

// ---- call argument errors (condition 3) --------------------------------------------------

#[test]
fn absent_rel_target_argument_aborts_with_rollback() {
    let blocks = json!({ "b": { "params": { "t": "Thing" }, "effects": [ set_name("$t", "z") ] } });
    let effects = json!([
        set_name("e1", "mutated"),
        { "op": "call", "block": "b", "args": { "t": { "rel_target": "owner", "of": "$x" } } }
    ]);
    let mut s = session(&world(blocks, effects, json!([])));
    let before = s.export_snapshot_json().unwrap();
    let (o, diag) = go(&mut s);
    assert!(matches!(o, StepOutcome::Refused(_)), "{o:?}");
    assert!(diag.unwrap().contains("absent_relation_target"));
    assert_eq!(s.export_snapshot_json().unwrap(), before);
}

#[test]
fn call_validation_errors() {
    let b = json!({ "b": { "params": { "t": "Thing" }, "effects": [] } });
    for effects in [
        json!([{ "op": "call", "block": "missing", "args": {} }]),
        json!([{ "op": "call", "block": "b", "args": {} }]),
        json!([{ "op": "call", "block": "b", "args": { "t": "e1", "u": "e2" } }]),
        json!([{ "op": "call", "block": "b", "args": { "t": "nobody" } }]),
    ] {
        assert!(compile(&world(b.clone(), effects, json!([])), Limits::default()).is_err());
    }
}

// ---- first_match (condition 4) -----------------------------------------------------------

#[test]
fn first_match_rules() {
    let arm = |c: bool, t: &str| {
        json!({ "when": { "op": if c { "true" } else { "false" } },
                                         "effects": [ { "op": "emit", "text": t } ] })
    };
    // empty arms rejected
    let w = world(
        json!({}),
        json!([{ "op": "first_match", "arms": [] }]),
        json!([]),
    );
    assert!(compile(&w, Limits::default()).is_err());
    // first true arm wins, later arms never run
    let w = world(
        json!({}),
        json!([{ "op": "first_match",
        "arms": [arm(false, "a"), arm(true, "b"), arm(true, "c")], "else": [
            { "op": "emit", "text": "e" } ] }]),
        json!([]),
    );
    assert_eq!(narrative(&go(&mut session(&w)).0), vec!["b".to_owned()]);
    // no match + no else: charged no-op, commit succeeds
    let w = world(
        json!({}),
        json!([{ "op": "first_match", "arms": [arm(false, "a")] },
        { "op": "emit", "text": "after" }]),
        json!([]),
    );
    assert_eq!(narrative(&go(&mut session(&w)).0), vec!["after".to_owned()]);
    // explicit empty else equals omitted
    let w2 = world(
        json!({}),
        json!([{ "op": "first_match", "arms": [arm(false, "a")], "else": [] },
        { "op": "emit", "text": "after" }]),
        json!([]),
    );
    assert_eq!(
        narrative(&go(&mut session(&w2)).0),
        vec!["after".to_owned()]
    );
}

#[test]
fn first_match_tests_arms_against_provisional_state() {
    let w = world(
        json!({}),
        json!([
            { "op": "set_prop", "entity": "$x", "prop": "flag", "value": true },
            { "op": "first_match", "arms": [
                { "when": { "op": "prop_eq", "entity": "$x", "prop": "flag", "value": true },
                  "effects": [ { "op": "emit", "text": "saw provisional" } ] } ] }
        ]),
        json!([]),
    );
    assert_eq!(
        narrative(&go(&mut session(&w)).0),
        vec!["saw provisional".to_owned()]
    );
}

// ---- emit.select and arithmetic (condition 3) --------------------------------------------

fn select_world(index: J) -> J {
    let texts: Vec<String> = (0..6).map(|i| format!("t{i}")).collect();
    world(
        json!({}),
        json!([{ "op": "emit", "select": { "index": index, "texts": texts } }]),
        json!([]),
    )
}

fn sel(index: J) -> Result<String, String> {
    let (o, diag) = go(&mut session(&select_world(index)));
    match o {
        StepOutcome::Committed { narrative, .. } => Ok(narrative[0].clone()),
        _ => Err(diag.unwrap_or_default()),
    }
}

#[test]
fn select_arithmetic_edges() {
    let i = |n: i64| json!({ "int": n });
    assert_eq!(sel(i(3)).unwrap(), "t3");
    // negative dividends are valid under rem_euclid: (0 - 1) rem 6 == 5
    assert_eq!(
        sel(json!({ "rem": [{ "sub": [i(0), i(1)] }, i(6)] })).unwrap(),
        "t5"
    );
    // MIN rem 1 == 0, no overflow
    assert_eq!(
        sel(json!({ "rem": [{ "int": "-9223372036854775808" }, i(1)] })).unwrap(),
        "t0"
    );
    // MIN - 1 overflows, fails closed
    assert!(
        sel(json!({ "sub": [{ "int": "-9223372036854775808" }, i(1)] }))
            .unwrap_err()
            .contains("expr_overflow")
    );
    // negative index and an index at 2^32 (would wrap on a narrowing wasm32 cast) are out of range
    assert!(
        sel(i(-1))
            .unwrap_err()
            .contains("select_index_out_of_range")
    );
    assert!(
        sel(i(4_294_967_296))
            .unwrap_err()
            .contains("select_index_out_of_range")
    );
    assert!(sel(i(6)).unwrap_err().contains("select_index_out_of_range"));
    // full-width canonical DecimalI64 is accepted without 2^53 narrowing
    assert!(
        sel(json!({ "int": "9007199254740993" }))
            .unwrap_err()
            .contains("select_index_out_of_range")
    );
    // property read, then rem by a runtime zero fails closed
    assert!(
        sel(json!({ "rem": [i(1), { "prop": { "entity": "e1", "prop": "v" } }] }))
            .unwrap_err()
            .contains("expr_rem_divisor")
    );
}

#[test]
fn literal_and_shape_rejections() {
    let i = |n: i64| json!({ "int": n });
    for bad in [
        json!({ "int": "05" }),
        json!({ "int": "+5" }),
        json!({ "int": 1.5 }),
        json!({ "rem": [i(1), i(0)] }),
        json!({ "rem": [i(1), i(-2)] }),
        json!({ "sub": [i(1)] }),
        json!({ "int": 1, "sub": [i(1), i(1)] }),
        json!({ "prop": { "entity": "e1", "prop": "name" } }), // text, not int
    ] {
        assert!(
            compile(&select_world(bad.clone()), Limits::default()).is_err(),
            "{bad}"
        );
    }
    // select cannot be mixed with text / variants / fallback
    let w = world(
        json!({}),
        json!([{ "op": "emit", "text": "x",
        "select": { "index": { "int": 0 }, "texts": ["a"] } }]),
        json!([]),
    );
    assert!(compile(&w, Limits::default()).is_err());
}

// ---- blocks graph and depth (condition 1) ------------------------------------------------

fn chain(n: usize) -> J {
    // b1 calls b2 ... bn (flat). Depth of b_i is n - i; a root calling b1 has depth n.
    let mut m = serde_json::Map::new();
    for i in 1..=n {
        let effects = if i == n {
            json!([{ "op": "emit", "text": "leaf" }])
        } else {
            json!([{ "op": "call", "block": format!("b{}", i + 1), "args": {} }])
        };
        m.insert(format!("b{i}"), json!({ "params": {}, "effects": effects }));
    }
    J::Object(m)
}

#[test]
fn depth_bound_is_static_and_covers_roots_and_unused_blocks() {
    let call_b1 = json!([{ "op": "call", "block": "b1", "args": {} }]);
    // root depth 8 is at the default bound, 9 exceeds it
    assert!(
        compile(
            &world(chain(8), call_b1.clone(), json!([])),
            Limits::default()
        )
        .is_ok()
    );
    assert!(compile(&world(chain(9), call_b1, json!([])), Limits::default()).is_err());
    // an over-deep block that nothing calls is still refused
    let unused = json!([{ "op": "emit", "text": "x" }]);
    assert!(compile(&world(chain(10), unused, json!([])), Limits::default()).is_err());
    // a trigger root counts too
    let trig = json!([{ "id": "t", "activation": "becomes_true",
        "when": { "op": "prop_eq", "entity": "e1", "prop": "flag", "value": true },
        "effects": [{ "op": "call", "block": "b1", "args": {} }] }]);
    assert!(
        compile(
            &world(chain(9), json!([{ "op": "emit", "text": "x" }]), trig),
            Limits::default()
        )
        .is_err()
    );
}

#[test]
fn nested_first_match_and_weighted_count_toward_depth() {
    let mut fx = json!([{ "op": "emit", "text": "leaf" }]);
    for _ in 0..9 {
        fx = json!([{ "op": "first_match", "arms": [ { "when": { "op": "true" }, "effects": fx } ] }]);
    }
    assert!(compile(&world(json!({}), fx, json!([])), Limits::default()).is_err());
}

#[test]
fn cycles_are_rejected_including_unused_blocks_and_diamonds_are_fine() {
    let call = |b: &str| json!({ "op": "call", "block": b, "args": {} });
    let cyc = json!({ "a": { "params": {}, "effects": [call("b")] },
                      "b": { "params": {}, "effects": [call("a")] } });
    let e = compile(
        &world(cyc, json!([{ "op": "emit", "text": "x" }]), json!([])),
        Limits::default(),
    )
    .unwrap_err();
    assert!(e.iter().any(|d| d.contains("CircularBlock")), "{e:?}");
    let selfc = json!({ "a": { "params": {}, "effects": [call("a")] } });
    assert!(
        compile(
            &world(selfc, json!([{ "op": "emit", "text": "x" }]), json!([])),
            Limits::default()
        )
        .is_err()
    );
    // diamond: top -> l, r ; l -> leaf ; r -> leaf
    let dia = json!({
        "top": { "params": {}, "effects": [call("l"), call("r")] },
        "l": { "params": {}, "effects": [call("leaf")] },
        "r": { "params": {}, "effects": [call("leaf")] },
        "leaf": { "params": {}, "effects": [{ "op": "emit", "text": "d" }] } });
    let mut s = session(&world(dia, json!([call("top")]), json!([])));
    assert_eq!(
        narrative(&go(&mut s).0),
        vec!["d".to_owned(), "d".to_owned()]
    );
}

#[test]
fn max_blocks_is_an_admission_limit() {
    let blocks = chain(3);
    let l = Limits {
        max_blocks: 2,
        ..Limits::default()
    };
    assert!(compile(&world(blocks.clone(), json!([]), json!([])), l).is_err());
    // admission limits do not change identity
    let w = world(blocks, json!([{ "op": "emit", "text": "x" }]), json!([]));
    let a = compile(&w, Limits::default()).unwrap();
    let b = compile(
        &w,
        Limits {
            max_blocks: 1000,
            ..Limits::default()
        },
    )
    .unwrap();
    assert_eq!(a.execution_profile_id(), b.execution_profile_id());
}

// ---- triggers (condition 5) --------------------------------------------------------------

#[test]
fn trigger_called_block_failing_after_mutations_rolls_everything_back() {
    let blocks = json!({ "bad": { "params": { "t": "Thing" }, "effects": [
        set_name("e2", "scribbled"),
        { "op": "choose_weighted", "options": [
            { "weight": 1, "effects": [ { "op": "emit", "text": "rng" } ] } ] },
        { "op": "emit", "text": "emitted" },
        // fails: `$t` is bound to e1, whose owner is absent
        { "op": "set_prop", "entity": { "rel_target": "owner", "of": "$t" }, "prop": "v", "value": 1 }
    ] } });
    let triggers = json!([{ "id": "t", "activation": "becomes_true",
        "when": { "op": "prop_eq", "entity": "e1", "prop": "flag", "value": true },
        "effects": [ { "op": "call", "block": "bad", "args": { "t": "e1" } } ] }]);
    let effects = json!([ { "op": "set_prop", "entity": "$x", "prop": "flag", "value": true } ]);
    let mut s = session(&world(blocks, effects, triggers));
    let before = s.export_snapshot_json().unwrap();
    let (o, _) = go(&mut s);
    assert!(!matches!(o, StepOutcome::Committed { .. }), "{o:?}");
    assert_eq!(
        s.export_snapshot_json().unwrap(),
        before,
        "state, rng and step all rolled back"
    );
}

// ---- metering (condition 3) --------------------------------------------------------------

#[test]
fn tight_budget_never_reports_a_later_error_before_an_earlier_charge() {
    let blocks = json!({ "b": { "params": { "t": "Thing" }, "effects": [ set_name("$t", "z") ] } });
    let effects = json!([
        { "op": "call", "block": "b", "args": { "t": { "rel_target": "owner", "of": "$x" } } }
    ]);
    let w = world(blocks, effects, json!([]));
    let mut seen_refusal = false;
    for n in 0..40usize {
        let l = Limits {
            max_predicate_evals_step: n,
            ..Limits::default()
        };
        let Ok(c) = compile(&w, l) else { continue };
        let (o, diag) = go(&mut Session::new(c, 7));
        match o {
            StepOutcome::BudgetExceeded { .. } => {
                assert!(
                    !seen_refusal,
                    "budget error after a larger budget already refused (n={n})"
                );
            }
            StepOutcome::Refused(_) => {
                assert!(diag.unwrap().contains("absent_relation_target"));
                seen_refusal = true;
            }
            other => panic!("n={n}: {other:?}"),
        }
    }
    assert!(seen_refusal);
}

#[test]
fn effect_step_budget_counts_call_and_first_match_as_one_each() {
    let blocks = json!({ "b": { "params": {}, "effects": [ { "op": "emit", "text": "x" } ] } });
    let effects = json!([ { "op": "call", "block": "b", "args": {} },
        { "op": "first_match", "arms": [ { "when": { "op": "true" },
            "effects": [ { "op": "emit", "text": "y" } ] } ] } ]);
    // call(1) + emit(1) + first_match(1) + emit(1) = 4 effect steps
    let w = world(blocks, effects, json!([]));
    for (cap, ok) in [(3usize, false), (4, true)] {
        let l = Limits {
            max_effect_steps: cap,
            ..Limits::default()
        };
        let (o, _) = go(&mut Session::new(compile(&w, l).unwrap(), 7));
        assert_eq!(
            matches!(o, StepOutcome::Committed { .. }),
            ok,
            "cap {cap}: {o:?}"
        );
    }
}
