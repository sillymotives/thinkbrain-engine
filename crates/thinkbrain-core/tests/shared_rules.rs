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
    // MIN rem 6 (2^63 = 2 mod 6, so MIN = 4) and exact 2^53+1 remainder (= 3), no narrowing
    assert_eq!(
        sel(json!({ "rem": [{ "int": "-9223372036854775808" }, i(6)] })).unwrap(),
        "t4"
    );
    assert_eq!(
        sel(json!({ "rem": [{ "int": "9007199254740993" }, i(6)] })).unwrap(),
        "t3"
    );
    assert_eq!(
        sel(json!({ "rem": [{ "int": "9223372036854775807" }, i(6)] })).unwrap(),
        "t1"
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
    let (o, diag) = go(&mut s);
    // The action already mutated state when the trigger failed, so the refusal is scrubbed
    // (generic player text) while the author diagnostic names the real cause.
    let StepOutcome::Refused(r) = &o else {
        panic!("expected a scrubbed refusal, got {o:?}");
    };
    assert_eq!(r.code, "action_refused");
    assert_eq!(r.message, "That action could not be completed.");
    let diag = diag.expect("author diagnostic present");
    assert!(diag.contains("absent_relation_target"), "{diag}");
    assert!(
        !r.message.contains("scribbled") && !r.message.contains("owner"),
        "player text must not leak internals"
    );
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
fn tight_budget_two_operand_failure_never_precedes_an_earlier_charge() {
    // rem[<absent target prop>, <zero prop>]: the lhs failure must win whenever the budget
    // reaches it, and a budget error may only appear for budgets below that point.
    let absent_v =
        json!({ "prop": { "entity": { "rel_target": "owner", "of": "e1" }, "prop": "v" } });
    let zero_v = json!({ "prop": { "entity": "e1", "prop": "v" } });
    let w = select_world(json!({ "rem": [absent_v, zero_v] }));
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
                assert!(!seen_refusal, "budget error after a refusal at n={n}");
            }
            StepOutcome::Refused(_) => {
                let d = diag.unwrap();
                assert!(d.contains("absent_relation_target"), "n={n}: {d}");
                assert!(!d.contains("expr_rem_divisor"), "n={n}: later error first");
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

// ======================= KAI-018 follow-ups =================================================

fn wide() -> Limits {
    // JSON depth headroom so the *effect* depth diagnostic is what fires, not the parser's.
    Limits {
        max_json_depth: 160,
        ..Limits::workshop_experimental()
    }
}

fn wrap(inner: J, level: usize) -> J {
    // one container level per call; alternates first_match / choose_weighted
    if level.is_multiple_of(2) {
        json!([{ "op": "first_match", "arms": [ { "when": { "op": "true" }, "effects": inner } ] }])
    } else {
        json!([{ "op": "choose_weighted", "options": [ { "weight": 1, "effects": inner } ] }])
    }
}

fn nest(n: usize, leaf: J) -> J {
    let mut fx = leaf;
    for i in 0..n {
        fx = wrap(fx, i);
    }
    fx
}

fn codes(r: Result<thinkbrain_core::CompiledWorld, Vec<String>>) -> Vec<String> {
    r.expect_err("expected compile failure")
}

#[test]
fn mixed_nesting_depth_is_exact_at_limit_and_limit_plus_one() {
    let leaf = json!([{ "op": "emit", "text": "leaf" }]);
    // pure containers in a rule: 8 ok, 9 refused with LimitExceeded at the rule path
    assert!(compile(&world(json!({}), nest(8, leaf.clone()), json!([])), wide()).is_ok());
    let e = codes(compile(
        &world(json!({}), nest(9, leaf.clone()), json!([])),
        wide(),
    ));
    assert!(
        e.iter()
            .any(|d| d == "LimitExceeded@$.actions[0].rules[0].effects"),
        "{e:?}"
    );
    // block of depth 4 called from a root already nested 3 deep: 3 + 1 (call) + 4 = 8 ok
    let blocks = json!({ "deep": { "params": {}, "effects": nest(4, leaf.clone()) } });
    let call = json!([{ "op": "call", "block": "deep", "args": {} }]);
    assert!(
        compile(
            &world(blocks.clone(), nest(3, call.clone()), json!([])),
            wide()
        )
        .is_ok()
    );
    let e = codes(compile(
        &world(blocks.clone(), nest(4, call.clone()), json!([])),
        wide(),
    ));
    assert!(
        e.iter()
            .any(|d| d == "LimitExceeded@$.actions[0].rules[0].effects"),
        "{e:?}"
    );
    // the same through a trigger root
    let trig = |fx: J| {
        json!([{ "id": "t", "activation": "becomes_true",
        "when": { "op": "prop_eq", "entity": "e1", "prop": "flag", "value": true }, "effects": fx }])
    };
    let plain = json!([{ "op": "emit", "text": "x" }]);
    assert!(
        compile(
            &world(blocks.clone(), plain.clone(), trig(nest(3, call.clone()))),
            wide()
        )
        .is_ok()
    );
    let e = codes(compile(&world(blocks, plain, trig(nest(4, call))), wide()));
    assert!(
        e.iter().any(|d| d == "LimitExceeded@$.triggers[0].effects"),
        "{e:?}"
    );
    // an over-deep expression is a LimitExceeded too (aligned with the other depth codes)
    let mut ex = json!({ "int": 1 });
    for _ in 0..40 {
        ex = json!({ "sub": [ex, { "int": 0 }] });
    }
    let e = codes(compile(&select_world(ex), wide().tap_depth(32)));
    assert!(e.iter().any(|d| d.starts_with("LimitExceeded@")), "{e:?}");
}

trait TapDepth {
    fn tap_depth(self, d: usize) -> Self;
}
impl TapDepth for Limits {
    fn tap_depth(mut self, d: usize) -> Self {
        self.max_predicate_depth = d;
        self
    }
}

#[test]
fn long_caller_first_chain_compiles_linearly_and_runs_on_the_heap_stack() {
    let n = 3_000usize;
    let mut m = serde_json::Map::new();
    for i in 0..n {
        // names sort caller-first: b0000 calls b0001 calls ...
        let effects = if i + 1 == n {
            json!([{ "op": "emit", "text": "bottom" }])
        } else {
            json!([{ "op": "call", "block": format!("b{:04}", i + 1), "args": {} }])
        };
        m.insert(
            format!("b{i:04}"),
            json!({ "params": {}, "effects": effects }),
        );
    }
    let blocks = J::Object(m);
    let root = json!([{ "op": "call", "block": "b0000", "args": {} }]);
    let w = world(blocks, root, json!([]));
    let big = |d: usize| Limits {
        max_blocks: 5_000,
        max_effect_depth: Some(d),
        max_effect_steps: 10_000,
        ..Limits::workshop_experimental()
    };
    // over the default bound: rejected, and quickly (the quadratic retain loop took seconds here)
    let t = std::time::Instant::now();
    let e = codes(compile(
        &w,
        Limits {
            max_blocks: 5_000,
            ..Limits::workshop_experimental()
        },
    ));
    assert!(
        e.iter().any(|d| d.starts_with("LimitExceeded@$.blocks.")),
        "{e:?}"
    );
    assert!(
        t.elapsed().as_secs() < 5,
        "analysis too slow: {:?}",
        t.elapsed()
    );
    // within a raised bound it runs 3,000 frames deep without native recursion
    let c = compile(&w, big(4_000)).expect("compiles");
    let mut s = Session::new(c, 7);
    assert_eq!(narrative(&go(&mut s).0), vec!["bottom".to_owned()]);
}

#[test]
fn dense_diamond_compiles_without_expansion_and_exhausts_the_effect_budget() {
    // 20 layers of two blocks, each calling both blocks of the next layer: 2^20 leaf visits.
    let layers = 20usize;
    let mut m = serde_json::Map::new();
    for l in 0..layers {
        for side in ["a", "b"] {
            let effects = if l + 1 == layers {
                json!([{ "op": "emit", "text": "x" }])
            } else {
                json!([{ "op": "call", "block": format!("l{:02}a", l + 1), "args": {} },
                       { "op": "call", "block": format!("l{:02}b", l + 1), "args": {} }])
            };
            m.insert(
                format!("l{l:02}{side}"),
                json!({ "params": {}, "effects": effects }),
            );
        }
    }
    let lim = Limits {
        max_effect_depth: Some(32),
        max_blocks: 64,
        ..Limits::workshop_experimental()
    };
    let w = world(
        J::Object(m),
        json!([{ "op": "call", "block": "l00a", "args": {} }]),
        json!([]),
    );
    let t = std::time::Instant::now();
    let c = compile(&w, lim).expect("analysis does not expand the DAG");
    assert!(t.elapsed().as_secs() < 2);
    let mut s = Session::new(c, 7);
    let before = s.export_snapshot_json().unwrap();
    let (o, _) = go(&mut s);
    assert!(matches!(o, StepOutcome::BudgetExceeded { .. }), "{o:?}");
    assert_eq!(s.export_snapshot_json().unwrap(), before);
}

#[test]
fn exp0_world_cannot_acquire_exp1_profile_identity() {
    let mut w = world(json!({}), json!([{ "op": "emit", "text": "x" }]), json!([]));
    w.as_object_mut().unwrap().remove("blocks");
    w["schema_version"] = json!("thinkbrain-core-exp-0");
    let l = Limits {
        max_effect_depth: Some(8),
        ..Limits::default()
    };
    let e = codes(compile(&w, l));
    assert!(
        e.iter().any(|d| d.starts_with("UnsupportedSchemaVersion@")),
        "{e:?}"
    );
    // and an exp-0 world compiled normally keeps the exp-0 identity
    let c = compile(&w, Limits::default()).unwrap();
    assert_eq!(
        c.execution_profile_id(),
        Limits::default().execution_profile_id()
    );
}

/// Computed independently (Python hashlib) from the documented canonical form + exp-1 prefix.
const EXP1_CONSERVATIVE_PROFILE_ID: &str =
    "afef11d8c902fd8b8d4e458d5b71bca6f136b99471284ad1a7711d4ed9df6c36";

#[test]
fn exp1_conservative_profile_identity_is_pinned() {
    let c = compile(
        &world(json!({}), json!([{ "op": "emit", "text": "x" }]), json!([])),
        Limits::default(),
    )
    .unwrap();
    assert_eq!(c.execution_profile_id(), EXP1_CONSERVATIVE_PROFILE_ID);
}

// ---- metering boundaries -----------------------------------------------------------------

/// Smallest `max_predicate_evals_step` under which the action commits.
fn min_pred_budget(w: &J) -> usize {
    for n in 0..400usize {
        let l = Limits {
            max_predicate_evals_step: n,
            ..Limits::default()
        };
        let Ok(c) = compile(w, l) else { continue };
        match go(&mut Session::new(c, 7)).0 {
            StepOutcome::Committed { .. } => return n,
            StepOutcome::BudgetExceeded { .. } => {}
            other => panic!("n={n}: {other:?}"),
        }
    }
    panic!("never committed");
}

#[test]
fn expression_and_call_charges_are_exact() {
    let base = min_pred_budget(&world(
        json!({}),
        json!([{ "op": "emit", "text": "t0" }]),
        json!([]),
    ));
    // select (1) + nodes of rem[sub[0,1],6] (rem, sub, 0, 1, 6 = 5) = 6 extra evaluations
    let expr = json!({ "rem": [{ "sub": [{ "int": 0 }, { "int": 1 }] }, { "int": 6 }] });
    assert_eq!(min_pred_budget(&select_world(expr)), base + 6);
    // call with two arguments costs two evaluations, and an empty-args call costs none
    let b2 = json!({ "b": { "params": { "p": "Thing", "q": "Thing" }, "effects": [] } });
    let call2 = json!([{ "op": "call", "block": "b", "args": { "p": "e1", "q": "e2" } },
                       { "op": "emit", "text": "t0" }]);
    assert_eq!(min_pred_budget(&world(b2, call2, json!([]))), base + 2);
    let b0 = json!({ "b": { "params": {}, "effects": [] } });
    let call0 = json!([{ "op": "call", "block": "b", "args": {} }, { "op": "emit", "text": "t0" }]);
    assert_eq!(min_pred_budget(&world(b0, call0, json!([]))), base);
    // first_match charges every arm tested: two false arms then a true arm = 3 arm predicates
    let fm = |n_false: usize| {
        let mut arms: Vec<J> = (0..n_false)
            .map(|_| json!({ "when": { "op": "false" }, "effects": [] }))
            .collect();
        arms.push(json!({ "when": { "op": "true" }, "effects": [{ "op": "emit", "text": "t0" }] }));
        world(
            json!({}),
            json!([{ "op": "first_match", "arms": arms }]),
            json!([]),
        )
    };
    assert_eq!(min_pred_budget(&fm(2)), base + 3);
}

fn with_gadget(mut w: J) -> J {
    w["kinds"]["Gadget"] =
        json!({ "properties": { "name": { "type": "text", "max_bytes": 32, "default": "" } } });
    w["relations"]["link"] = json!({ "from_kinds": ["Thing"], "to_kinds": ["Thing", "Gadget"],
        "cardinality": "many_to_one", "mutable": true });
    w["entities"]
        .as_array_mut()
        .unwrap()
        .push(json!({ "id": "g1", "kind": "Gadget", "props": { "name": "G1" } }));
    w["initial_relations"] = json!([{ "rel": "link", "from": "e1", "to": "g1" }]);
    w
}

#[test]
fn runtime_kind_mismatch_and_sorted_argument_order() {
    // "link" may point at a Gadget, so an argument typed Thing passes compile but fails at runtime.
    let link = json!({ "rel_target": "link", "of": "e1" });
    let absent = json!({ "rel_target": "owner", "of": "e1" });
    let blocks = json!({ "b": { "params": { "a": "Thing", "b": "Thing" }, "effects": [] } });
    // a = absent, b = mismatch: sorted order reaches `a` first
    let w1 = with_gadget(world(
        blocks.clone(),
        json!([{ "op": "call", "block": "b", "args": { "a": absent, "b": link } }]),
        json!([]),
    ));
    let (o, d) = go(&mut session(&w1));
    assert!(matches!(o, StepOutcome::Refused(_)));
    assert!(d.unwrap().contains("absent_relation_target"));
    // a = mismatch, b = absent: `a` fails first, with the other code
    let w2 = with_gadget(world(
        blocks,
        json!([{ "op": "call", "block": "b", "args": { "a": link, "b": absent } }]),
        json!([]),
    ));
    let (o, d) = go(&mut session(&w2));
    assert!(matches!(o, StepOutcome::Refused(_)));
    assert!(d.unwrap().contains("call_arg_kind_mismatch"));
}

#[test]
fn operand_failure_order_is_left_to_right() {
    let absent_v =
        json!({ "prop": { "entity": { "rel_target": "owner", "of": "e1" }, "prop": "v" } });
    let zero_v = json!({ "prop": { "entity": "e1", "prop": "v" } }); // v defaults to 0
    // lhs absent target is reported before rhs zero divisor
    let (_, d) = go(&mut session(&select_world(
        json!({ "rem": [absent_v.clone(), zero_v.clone()] }),
    )));
    assert!(d.unwrap().contains("absent_relation_target"));
    // lhs fine, rhs zero divisor
    let (_, d) = go(&mut session(&select_world(
        json!({ "rem": [{ "int": 1 }, zero_v.clone()] }),
    )));
    assert!(d.unwrap().contains("expr_rem_divisor"));
    // lhs overflow before rhs absent target
    let ovf = json!({ "sub": [{ "int": "-9223372036854775808" }, { "int": 1 }] });
    let (_, d) = go(&mut session(&select_world(
        json!({ "sub": [ovf, absent_v] }),
    )));
    assert!(d.unwrap().contains("expr_overflow"));
}

#[test]
fn select_charges_only_the_selected_template() {
    let long = "z".repeat(200);
    let mk = |idx: i64, second: &str| {
        world(
            json!({}),
            json!([{ "op": "emit", "select": { "index": { "int": idx },
            "texts": ["ok", second] } }]),
            json!([]),
        )
    };
    let tight = Limits {
        max_narrative_bytes: 16,
        ..Limits::default()
    };
    // an unselected oversized template does not count against the narrative budget
    let c = compile(&mk(0, &long), tight.clone()).unwrap();
    assert_eq!(
        narrative(&go(&mut Session::new(c, 7)).0),
        vec!["ok".to_owned()]
    );
    // selecting it does
    let c = compile(&mk(1, &long), tight).unwrap();
    assert!(matches!(
        go(&mut Session::new(c, 7)).0,
        StepOutcome::BudgetExceeded { .. }
    ));
    // an unselected template that would fail (absent relation target) does not fail the step
    let w = mk(0, "{rel_target(owner, e1).name}");
    assert_eq!(narrative(&go(&mut session(&w)).0), vec!["ok".to_owned()]);
    // selecting it fails closed
    let w = mk(1, "{rel_target(owner, e1).name}");
    assert!(matches!(go(&mut session(&w)).0, StepOutcome::Refused(_)));
}

#[test]
fn no_match_first_match_does_not_taint_a_later_reject() {
    let w = world(
        json!({}),
        json!([
            { "op": "first_match", "arms": [ { "when": { "op": "false" }, "effects": [] } ] },
            { "op": "reject", "code": "plain", "text": "plain refusal" }
        ]),
        json!([]),
    );
    let (o, d) = go(&mut session(&w));
    match o {
        StepOutcome::Refused(r) => assert_eq!(r.message, "plain refusal"),
        other => panic!("{other:?}"),
    }
    assert!(d.unwrap().contains("plain"));
}

#[test]
fn trigger_call_arguments_resolve_against_post_action_state() {
    let blocks = json!({ "note": { "params": { "t": "Thing" },
        "effects": [ { "op": "emit", "text": "trig {$t.name}" } ] } });
    let triggers = json!([{ "id": "t", "activation": "becomes_true",
        "when": { "op": "rel_has", "rel": "owner", "from": "e1", "to": "e2" },
        "effects": [ { "op": "call", "block": "note",
            "args": { "t": { "rel_target": "owner", "of": "e1" } } } ] }]);
    // the action creates the relation; the trigger's rel_target argument must already see it
    let effects = json!([ { "op": "set_rel", "rel": "owner", "from": "e1", "to": "e2" } ]);
    let mut s = session(&world(blocks, effects, triggers));
    assert_eq!(narrative(&go(&mut s).0), vec!["trig E2".to_owned()]);
}

#[cfg(feature = "athenaeum-instrument")]
mod write_sets {
    use super::*;
    fn slots(effects: J, blocks: J) -> std::collections::BTreeSet<(String, String)> {
        session(&world(blocks, effects, json!([]))).experimental_writable_slots()
    }
    fn has(s: &std::collections::BTreeSet<(String, String)>, p: &str) -> bool {
        s.contains(&("Thing".to_owned(), p.to_owned()))
    }
    #[test]
    fn property_written_only_through_a_block_is_writable() {
        let blocks = json!({ "b": { "params": { "t": "Thing" }, "effects": [
            { "op": "set_prop", "entity": "$t", "prop": "flag", "value": true } ] } });
        let s = slots(
            json!([{ "op": "call", "block": "b", "args": { "t": "$x" } }]),
            blocks,
        );
        assert!(has(&s, "flag") && !has(&s, "v") && !has(&s, "name"));
    }
    #[test]
    fn property_written_only_in_a_first_match_arm_or_else_is_writable() {
        let fx = json!([{ "op": "first_match", "arms": [ { "when": { "op": "true" },
            "effects": [ { "op": "adjust_int", "entity": "$x", "prop": "v", "delta": 1 } ] } ],
            "else": [ set_name("$x", "n") ] }]);
        let s = slots(fx, json!({}));
        assert!(has(&s, "v") && has(&s, "name") && !has(&s, "flag"));
    }
    #[test]
    fn property_written_only_in_a_weighted_branch_is_writable() {
        let fx = json!([{ "op": "choose_weighted", "options": [
            { "weight": 1, "effects": [ { "op": "set_prop", "entity": "$x", "prop": "flag", "value": true } ] } ] }]);
        let s = slots(fx, json!({}));
        assert!(has(&s, "flag") && !has(&s, "v"));
    }
    #[test]
    fn a_block_nested_in_a_branch_is_found() {
        let blocks = json!({ "b": { "params": { "t": "Thing" }, "effects": [
            { "op": "adjust_int", "entity": "$t", "prop": "v", "delta": 1 } ] } });
        let fx = json!([{ "op": "first_match", "arms": [ { "when": { "op": "true" },
            "effects": [ { "op": "call", "block": "b", "args": { "t": "e2" } } ] } ] }]);
        assert!(has(&slots(fx, blocks), "v"));
    }
}
