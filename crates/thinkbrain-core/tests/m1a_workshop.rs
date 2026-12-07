//! Mission M1a: The Workshop — comprehensive positive, negative, commerce, scope,
//! confidentiality, and lossless DecimalI64 verification tests.

use serde_json::{Value as JsonValue, json};
use std::collections::BTreeMap;
use thinkbrain_core::{
    DebugInspection, DiagnosticCode, Event, Limits, ObserveError, ObservedSection, Refusal,
    RestoreError, Session, StepOutcome, Value, compile_world_bytes,
    compile_world_bytes_with_limits,
};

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

fn compile_json(v: &JsonValue) -> thinkbrain_core::CompiledWorld {
    let raw = serde_json::to_vec(v).expect("serialize world json");
    compile_world_bytes(&raw).unwrap_or_else(|e| panic!("compile failed: {:?}", e.diagnostics))
}

fn compile_json_err(v: &JsonValue) -> thinkbrain_core::CompileError {
    let raw = serde_json::to_vec(v).expect("serialize world json");
    compile_world_bytes(&raw).expect_err("expected compilation failure")
}

fn total_coins(session: &Session, actors: &[&str]) -> i64 {
    let dbg = session.inspect_debug();
    actors
        .iter()
        .map(|a| match dbg.props[*a]["coins"] {
            Value::Int(n) => n,
            _ => panic!("expected int coins on {a}"),
        })
        .sum()
}

// ---------------------------------------------------------------------------
// 1. Commerce Proof: Dynamic Purchases, Balance Conservation, Overflow, Clamping
// ---------------------------------------------------------------------------

#[test]
fn commerce_merchants_stall_dynamic_purchase_conservation_and_rejections() {
    let raw = include_bytes!("../../../fixtures/scenarios/merchants_stall.json");
    let world = compile_world_bytes(raw).expect("compile merchants_stall");
    let mut session = Session::new(world, 7);

    let actors = ["player", "merchant_ada", "merchant_bram", "merchant_far"];
    let initial_sum = total_coins(&session, &actors);
    assert_eq!(initial_sum, 25 + 40 + 95 + 10);

    // Initial observation: pack is empty (rel_has_any to=player is false),
    // and scoped affordances list only co-located for-sale wares + connected room.
    let obs0 = session.observe().expect("observe initial");
    assert_eq!(obs0.views.len(), 1);
    match &obs0.views[0].sections[0] {
        ObservedSection::Text { text, .. } => {
            assert!(text.contains("empty pack"), "unexpected view text: {text}");
        }
        other => panic!("expected text section, got {other:?}"),
    }
    let buy_items: Vec<(&str, &str)> = obs0
        .affordances
        .iter()
        .filter(|a| a.action_id == "buy_item")
        .map(|a| (a.bindings["seller"].as_str(), a.bindings["item"].as_str()))
        .collect();
    assert_eq!(
        buy_items,
        vec![
            ("merchant_ada", "brass_lantern"),
            ("merchant_ada", "silver_compass"),
            ("merchant_bram", "guild_seal"),
        ]
    );

    // Negative: self-purchase rejected (distinct buyer/seller invariant)
    let r_self = session.step_with_diagnostics(act(
        "buy_item",
        &[("seller", "player"), ("item", "brass_lantern")],
    ));
    assert!(matches!(r_self.outcome, StepOutcome::Refused(_)));
    assert_eq!(total_coins(&session, &actors), initial_sum);

    // Negative: wrong ownership (Bram does not own Ada's brass_lantern)
    let r_wrong_owner = session.step_with_diagnostics(act(
        "buy_item",
        &[("seller", "merchant_bram"), ("item", "brass_lantern")],
    ));
    assert!(matches!(r_wrong_owner.outcome, StepOutcome::Refused(_)));
    assert_eq!(total_coins(&session, &actors), initial_sum);

    // Negative: item not for sale
    let r_not_for_sale = session.step_with_diagnostics(act(
        "buy_item",
        &[("seller", "merchant_ada"), ("item", "ada_ledger")],
    ));
    assert!(matches!(r_not_for_sale.outcome, StepOutcome::Refused(_)));

    // Positive: dynamic purchase of brass_lantern (15 coins) from Ada
    let r_buy = session.step_with_diagnostics(act(
        "buy_item",
        &[("seller", "merchant_ada"), ("item", "brass_lantern")],
    ));
    assert!(matches!(r_buy.outcome, StepOutcome::Committed { .. }));
    let dbg1 = session.inspect_debug();
    assert_eq!(dbg1.props["player"]["coins"], Value::Int(10));
    assert_eq!(dbg1.props["merchant_ada"]["coins"], Value::Int(55));
    assert_eq!(dbg1.props["brass_lantern"]["for_sale"], Value::Bool(false));
    assert!(
        dbg1.mutable_rels["contained_in"]
            .contains(&("brass_lantern".to_owned(), "player".to_owned()))
    );
    assert_eq!(total_coins(&session, &actors), initial_sum);

    // View now reports goods in pack via rel_has_any
    let obs1 = session.observe().expect("observe after purchase");
    match &obs1.views[0].sections[0] {
        ObservedSection::Text { text, .. } => {
            assert!(
                text.contains("goods in your pack"),
                "expected goods in pack, got: {text}"
            );
        }
        other => panic!("expected text section, got {other:?}"),
    }

    // Negative: insufficient funds for silver_compass (price 40 > player's 10)
    let snap_before_insuff = session.export_snapshot_json().expect("export");
    let r_insuff = session.step_with_diagnostics(act(
        "buy_item",
        &[("seller", "merchant_ada"), ("item", "silver_compass")],
    ));
    assert_eq!(
        r_insuff.outcome,
        StepOutcome::Refused(Refusal {
            code: "insufficient_funds".to_owned(),
            message: "You need 40 coins for Silver Compass, but only carry 10.".to_owned(),
        })
    );
    assert_eq!(
        session.export_snapshot_json().expect("export"),
        snap_before_insuff
    );
    assert_eq!(total_coins(&session, &actors), initial_sum);

    // Negative: recipient overflow for guild_seal (Bram has 95/100, price 10 -> 105 > 100)
    // Because seller credit is the first mutation (!tainted), Bram's overflow_text surfaces cleanly!
    let snap_before_ovf = session.export_snapshot_json().expect("export");
    let r_ovf = session.step_with_diagnostics(act(
        "buy_item",
        &[("seller", "merchant_bram"), ("item", "guild_seal")],
    ));
    assert_eq!(
        r_ovf.outcome,
        StepOutcome::Refused(Refusal {
            code: "int_overflow".to_owned(),
            message: "Their coffer cannot hold any more coins.".to_owned(),
        })
    );
    assert_eq!(
        session.export_snapshot_json().expect("export"),
        snap_before_ovf
    );
    assert_eq!(total_coins(&session, &actors), initial_sum);

    // Positive: move to back_alley and buy alley_trinket (price 5) from Farah
    assert!(matches!(
        session.step(act("move", &[("dest", "back_alley")])),
        StepOutcome::Committed { .. }
    ));
    assert!(matches!(
        session.step(act(
            "buy_item",
            &[("seller", "merchant_far"), ("item", "alley_trinket")]
        )),
        StepOutcome::Committed { .. }
    ));
    let dbg2 = session.inspect_debug();
    assert_eq!(dbg2.props["player"]["coins"], Value::Int(5));
    assert_eq!(dbg2.props["merchant_far"]["coins"], Value::Int(15));
    assert_eq!(total_coins(&session, &actors), initial_sum);
}

#[test]
fn commerce_atomic_rollback_and_clamping_hazard_proof() {
    // World 1: Debit buyer FIRST, then credit seller (who overflows max=100).
    // Proves atomic rollback of buyer.coins AND confidentiality scrubbing when tainted!
    let atomic_world = json!({
        "schema_version": "thinkbrain-core-exp-1",
        "world_id": "commerce_atomic_rollback",
        "kinds": {
            "Actor": {
                "properties": {
                    "coins": {
                        "type": "int",
                        "default": 0,
                        "min": 0,
                        "max": 100,
                        "underflow_policy": "reject",
                        "underflow_text": "You do not have enough coins.",
                        "overflow_policy": "reject",
                        "overflow_text": "Seller coffer full."
                    }
                }
            },
            "Item": {
                "properties": {
                    "price": { "type": "int", "default": 10, "min": 0, "max": 100 }
                }
            }
        },
        "relations": {
            "owned_by": {
                "from_kinds": ["Item"],
                "to_kinds": ["Actor"],
                "cardinality": "many_to_one",
                "mutable": true
            }
        },
        "entities": [
            { "id": "buyer", "kind": "Actor", "props": { "coins": 20 } },
            { "id": "seller", "kind": "Actor", "props": { "coins": 95 } },
            { "id": "gem", "kind": "Item", "props": { "price": 10 } },
            { "id": "crown", "kind": "Item", "props": { "price": 50 } }
        ],
        "initial_relations": [
            { "rel": "owned_by", "from": "gem", "to": "seller" },
            { "rel": "owned_by", "from": "crown", "to": "seller" }
        ],
        "actions": [
            {
                "id": "buy",
                "label": "Buy",
                "params": { "item": "Item" },
                "allow_when": { "op": "rel_has", "rel": "owned_by", "from": "$item", "to": "seller" },
                "discover_when": { "op": "true" },
                "rules": [
                    {
                        "effects": [
                            { "op": "adjust_int_by_prop", "entity": "buyer", "prop": "coins", "mode": "sub", "by_entity": "$item", "by_prop": "price" },
                            { "op": "adjust_int_by_prop", "entity": "seller", "prop": "coins", "mode": "add", "by_entity": "$item", "by_prop": "price" },
                            { "op": "set_rel", "rel": "owned_by", "from": "$item", "to": "buyer" }
                        ]
                    }
                ]
            }
        ]
    });

    let mut s = Session::new(compile_json(&atomic_world), 1);

    // Direct underflow on first mutation (!tainted): surfaces diegetic underflow_text!
    let r_under = s.step_with_diagnostics(act("buy", &[("item", "crown")]));
    assert_eq!(
        r_under.outcome,
        StepOutcome::Refused(Refusal {
            code: "int_underflow".to_owned(),
            message: "You do not have enough coins.".to_owned(),
        })
    );
    assert_eq!(s.inspect_debug().props["buyer"]["coins"], Value::Int(20));

    // Buyer debit succeeds (20 -> 10, tainted=true!), then seller credit overflows (95+10=105>100):
    // 1. Buyer coins MUST roll back atomically to 20 (zero lost coins).
    // 2. Ownership MUST remain with seller.
    // 3. Player refusal MUST be scrubbed to uniform action_refused (tainted confidentiality).
    // 4. Diagnostic MUST still report int_overflow for author/debug tooling.
    let snap_before = s.export_snapshot_json().expect("export");
    let r_ovf = s.step_with_diagnostics(act("buy", &[("item", "gem")]));
    assert_eq!(
        r_ovf.outcome,
        StepOutcome::Refused(Refusal {
            code: "action_refused".to_owned(),
            message: "That action could not be completed.".to_owned(),
        })
    );
    assert_eq!(
        r_ovf.diagnostic.as_ref().map(|d| d.code.as_str()),
        Some("int_overflow")
    );
    assert_eq!(s.export_snapshot_json().expect("export"), snap_before);
    assert_eq!(total_coins(&s, &["buyer", "seller"]), 115);

    // Negative price in authoring MUST fail compilation when min: 0 is declared.
    let mut bad_price = atomic_world.clone();
    bad_price["entities"][2]["props"]["price"] = json!(-5);
    let err = compile_json_err(&bad_price);
    assert!(
        err.diagnostics
            .iter()
            .any(|d| d.code == DiagnosticCode::OutOfBounds),
        "expected OutOfBounds for negative price, got {:?}",
        err.diagnostics
    );

    // Clamping hazard demonstration: if an author mistakenly configures `clamp` on coins,
    // an invalid purchase commits and destroys/creates coins (115 -> 110); whereas `reject`
    // (above) rejects the invalid purchase and preserves exact conservation (115 == 115).
    let mut clamped_world = atomic_world;
    clamped_world["kinds"]["Actor"]["properties"]["coins"] = json!({
        "type": "int",
        "default": 0,
        "min": 0,
        "max": 100,
        "underflow_policy": "clamp",
        "overflow_policy": "clamp"
    });
    let mut s_clamped = Session::new(compile_json(&clamped_world), 1);
    assert!(matches!(
        s_clamped.step(act("buy", &[("item", "gem")])),
        StepOutcome::Committed { .. }
    ));
    // Demonstrates why clamping MUST NOT be used on commerce balances: 20-10=10, min(95+10,100)=100 -> 110 != 115!
    assert_ne!(total_coins(&s_clamped, &["buyer", "seller"]), 115);
}

// ---------------------------------------------------------------------------
// 2. prop_cmp_prop & adjust_int_by_prop (Positive, Extreme i64, Negative)
// ---------------------------------------------------------------------------

#[test]
fn prop_cmp_prop_and_adjust_int_by_prop_semantics_and_extremes() {
    let world = json!({
        "schema_version": "thinkbrain-core-exp-1",
        "world_id": "arith_and_cmp",
        "kinds": {
            "Box": {
                "properties": {
                    "val": {
                        "type": "int",
                        "default": 0,
                        "overflow_policy": "reject",
                        "underflow_policy": "reject"
                    },
                    "tag": { "type": "text", "max_bytes": 16, "default": "x" }
                }
            },
            "Plain": {
                "properties": {
                    "name": { "type": "text", "max_bytes": 16, "default": "p" }
                }
            }
        },
        "relations": {
            "points_to": {
                "from_kinds": ["Box"],
                "to_kinds": ["Box", "Plain"],
                "cardinality": "many_to_one",
                "mutable": true
            }
        },
        "entities": [
            { "id": "a", "kind": "Box", "props": { "val": 10 } },
            { "id": "b", "kind": "Box", "props": { "val": 20 } },
            { "id": "c", "kind": "Box", "props": { "val": 10 } },
            { "id": "max_box", "kind": "Box", "props": { "val": "9223372036854775807" } },
            { "id": "min_box", "kind": "Box", "props": { "val": "-9223372036854775808" } },
            { "id": "plain_ent", "kind": "Plain", "props": { "name": "nope" } }
        ],
        "initial_relations": [
            { "rel": "points_to", "from": "a", "to": "b" },
            { "rel": "points_to", "from": "c", "to": "plain_ent" }
        ],
        "actions": [
            {
                "id": "check_all_cmps",
                "label": "Check",
                "allow_when": {
                    "op": "and",
                    "items": [
                        { "op": "prop_cmp_prop", "a_entity": "a", "a_prop": "val", "cmp": "lt", "b_entity": "b", "b_prop": "val" },
                        { "op": "prop_cmp_prop", "a_entity": "a", "a_prop": "val", "cmp": "lte", "b_entity": "c", "b_prop": "val" },
                        { "op": "prop_cmp_prop", "a_entity": "b", "a_prop": "val", "cmp": "gt", "b_entity": "a", "b_prop": "val" },
                        { "op": "prop_cmp_prop", "a_entity": "c", "a_prop": "val", "cmp": "gte", "b_entity": "a", "b_prop": "val" },
                        { "op": "not", "item": { "op": "prop_cmp_prop", "a_entity": { "rel_target": "points_to", "of": "b" }, "a_prop": "val", "cmp": "lt", "b_entity": "a", "b_prop": "val" } }
                    ]
                },
                "discover_when": { "op": "true" },
                "rules": [
                    {
                        "effects": [
                            { "op": "adjust_int_by_prop", "entity": "a", "prop": "val", "mode": "add", "by_entity": "a", "by_prop": "val" },
                            { "op": "adjust_int_by_prop", "entity": "b", "prop": "val", "mode": "sub", "by_entity": "c", "by_prop": "val" }
                        ]
                    }
                ]
            },
            {
                "id": "cmp_bad_target",
                "label": "Bad",
                "allow_when": {
                    "op": "prop_cmp_prop",
                    "a_entity": { "rel_target": "points_to", "of": "c" },
                    "a_prop": "val",
                    "cmp": "lt",
                    "b_entity": "a",
                    "b_prop": "val"
                },
                "discover_when": { "op": "false" },
                "rules": [{ "effects": [{ "op": "emit", "text": "ok" }] }]
            },
            {
                "id": "sub_extreme_overflow",
                "label": "Extreme sub",
                "allow_when": { "op": "true" },
                "discover_when": { "op": "false" },
                "rules": [
                    {
                        "effects": [
                            { "op": "adjust_int_by_prop", "entity": "max_box", "prop": "val", "mode": "sub", "by_entity": "min_box", "by_prop": "val" }
                        ]
                    }
                ]
            },
            {
                "id": "sub_extreme_underflow",
                "label": "Extreme underflow",
                "allow_when": { "op": "true" },
                "discover_when": { "op": "false" },
                "rules": [
                    {
                        "effects": [
                            { "op": "adjust_int_by_prop", "entity": "min_box", "prop": "val", "mode": "sub", "by_entity": "max_box", "by_prop": "val" }
                        ]
                    }
                ]
            },
            {
                "id": "add_absent_target",
                "label": "Absent",
                "allow_when": { "op": "true" },
                "discover_when": { "op": "false" },
                "rules": [
                    {
                        "effects": [
                            { "op": "adjust_int_by_prop", "entity": "a", "prop": "val", "mode": "add", "by_entity": { "rel_target": "points_to", "of": "b" }, "by_prop": "val" }
                        ]
                    }
                ]
            }
        ]
    });

    let mut s = Session::new(compile_json(&world), 0);

    // All 4 comparisons + absent rel_target -> false + self-add (10+10=20) + sub (20-10=10)
    assert!(matches!(
        s.step(act("check_all_cmps", &[])),
        StepOutcome::Committed { .. }
    ));
    let dbg = s.inspect_debug();
    assert_eq!(dbg.props["a"]["val"], Value::Int(20));
    assert_eq!(dbg.props["b"]["val"], Value::Int(10));

    // Multi-kind rel_target resolving to Plain (lacks `val`) -> runtime IncompatiblePropertyReference
    let r_bad = s.step_with_diagnostics(act("cmp_bad_target", &[]));
    assert!(matches!(r_bad.outcome, StepOutcome::Refused(_)));
    assert_eq!(
        r_bad.diagnostic.as_ref().map(|d| d.code.as_str()),
        Some("incompatible_property_reference")
    );

    // Extreme checked i128: i64::MAX - i64::MIN overflows cleanly (no Rust panic) -> int_overflow
    let r_hi = s.step_with_diagnostics(act("sub_extreme_overflow", &[]));
    assert_eq!(
        r_hi.diagnostic.as_ref().map(|d| d.code.as_str()),
        Some("int_overflow")
    );

    // Extreme checked i128: i64::MIN - i64::MAX underflows cleanly -> int_underflow
    let r_lo = s.step_with_diagnostics(act("sub_extreme_underflow", &[]));
    assert_eq!(
        r_lo.diagnostic.as_ref().map(|d| d.code.as_str()),
        Some("int_underflow")
    );

    // Absent 1-hop by_entity target fails closed with absent_relation_target
    let r_abs = s.step_with_diagnostics(act("add_absent_target", &[]));
    assert_eq!(
        r_abs.diagnostic.as_ref().map(|d| d.code.as_str()),
        Some("absent_relation_target")
    );

    // Compile-time negative checks: non-int prop in prop_cmp_prop, invalid mode in adjust_int_by_prop
    let bad_cmp = json!({
        "schema_version": "thinkbrain-core-exp-1",
        "world_id": "bad_cmp",
        "kinds": { "Box": { "properties": { "tag": { "type": "text", "max_bytes": 8, "default": "" }, "n": { "type": "int", "default": 0 } } } },
        "entities": [{ "id": "x", "kind": "Box" }],
        "actions": [{
            "id": "a", "label": "A",
            "allow_when": { "op": "prop_cmp_prop", "a_entity": "x", "a_prop": "tag", "cmp": "lt", "b_entity": "x", "b_prop": "n" },
            "discover_when": { "op": "true" },
            "rules": [{ "effects": [{ "op": "emit", "text": "ok" }] }]
        }]
    });
    assert!(
        compile_json_err(&bad_cmp)
            .diagnostics
            .iter()
            .any(|d| d.code == DiagnosticCode::TypeMismatch)
    );

    let bad_mode = json!({
        "schema_version": "thinkbrain-core-exp-1",
        "world_id": "bad_mode",
        "kinds": { "Box": { "properties": { "n": { "type": "int", "default": 0 } } } },
        "entities": [{ "id": "x", "kind": "Box" }],
        "actions": [{
            "id": "a", "label": "A",
            "allow_when": { "op": "true" },
            "discover_when": { "op": "true" },
            "rules": [{ "effects": [{ "op": "adjust_int_by_prop", "entity": "x", "prop": "n", "mode": "mul", "by_entity": "x", "by_prop": "n" }] }]
        }]
    });
    assert!(
        compile_json_err(&bad_mode)
            .diagnostics
            .iter()
            .any(|d| d.code == DiagnosticCode::InvalidSchema)
    );
}

// ---------------------------------------------------------------------------
// 3. Bounded Relation Occupancy (rel_has_any)
// ---------------------------------------------------------------------------

#[test]
fn rel_has_any_directed_symmetric_and_compile_validation() {
    let world = json!({
        "schema_version": "thinkbrain-core-exp-1",
        "world_id": "occupancy_test",
        "kinds": {
            "Chamber": { "properties": { "drained": { "type": "bool", "default": false } } },
            "Boat": { "properties": { "name": { "type": "text", "max_bytes": 16, "default": "b" } } },
            "Node": { "properties": {} }
        },
        "relations": {
            "moored_in": {
                "from_kinds": ["Boat"],
                "to_kinds": ["Chamber"],
                "cardinality": "many_to_one",
                "mutable": true
            },
            "linked": {
                "from_kinds": ["Node"],
                "to_kinds": ["Node"],
                "cardinality": "many_to_many",
                "symmetric": true,
                "mutable": false
            }
        },
        "entities": [
            { "id": "lock_basin", "kind": "Chamber" },
            { "id": "canal", "kind": "Chamber" },
            { "id": "barge", "kind": "Boat", "props": { "name": "Barge" } },
            { "id": "n_a", "kind": "Node" },
            { "id": "n_b", "kind": "Node" },
            { "id": "n_lone", "kind": "Node" }
        ],
        "initial_relations": [
            { "rel": "moored_in", "from": "barge", "to": "lock_basin" },
            { "rel": "linked", "from": "n_b", "to": "n_a" }
        ],
        "actions": [
            {
                "id": "drain_empty_lock",
                "label": "Drain",
                "allow_when": {
                    "op": "and",
                    "items": [
                        { "op": "not", "item": { "op": "rel_has_any", "rel": "moored_in", "to": "lock_basin" } },
                        { "op": "rel_has_any", "rel": "linked", "from": "n_a" },
                        { "op": "rel_has_any", "rel": "linked", "to": "n_b" },
                        { "op": "not", "item": { "op": "rel_has_any", "rel": "linked", "from": "n_lone" } }
                    ]
                },
                "discover_when": { "op": "true" },
                "rules": [{ "effects": [{ "op": "set_prop", "entity": "lock_basin", "prop": "drained", "value": true }] }]
            },
            {
                "id": "move_barge_out",
                "label": "Move barge",
                "allow_when": { "op": "rel_has_any", "rel": "moored_in", "from": "barge" },
                "discover_when": { "op": "true" },
                "rules": [{ "effects": [{ "op": "set_rel", "rel": "moored_in", "from": "barge", "to": "canal" }] }]
            }
        ]
    });

    let mut s = Session::new(compile_json(&world), 0);

    // Lock basin is occupied -> cannot drain
    assert!(matches!(
        s.step(act("drain_empty_lock", &[])),
        StepOutcome::Refused(_)
    ));

    // Move barge to canal -> lock basin is now unoccupied -> drain succeeds!
    assert!(matches!(
        s.step(act("move_barge_out", &[])),
        StepOutcome::Committed { .. }
    ));
    assert!(matches!(
        s.step(act("drain_empty_lock", &[])),
        StepOutcome::Committed { .. }
    ));
    assert_eq!(
        s.inspect_debug().props["lock_basin"]["drained"],
        Value::Bool(true)
    );

    // Compile-time negatives: both from & to, neither from nor to, kind mismatch
    for bad_pred in [
        json!({ "op": "rel_has_any", "rel": "moored_in", "from": "barge", "to": "lock_basin" }),
        json!({ "op": "rel_has_any", "rel": "moored_in" }),
        json!({ "op": "rel_has_any", "rel": "moored_in", "from": "lock_basin" }),
    ] {
        let mut w = world.clone();
        w["actions"][0]["allow_when"] = bad_pred;
        assert!(compile_world_bytes(&serde_json::to_vec(&w).unwrap()).is_err());
    }
}

// ---------------------------------------------------------------------------
// 4. Declarative Parameter Candidate Scopes, Experimentation, & Budgets
// ---------------------------------------------------------------------------

#[test]
fn param_scopes_prevent_cartesian_blowup_preserve_experimentation_and_enforce_budgets() {
    // Build a world with 10 rooms, 40 items (4 per room), and 10 merchants (1 per room).
    // Unscoped 2-param action (seller: Merchant, item: Item) has 10 * 40 = 400 tuples,
    // which exceeds default max_candidates_per_action (256).
    // Scoped action narrows seller to player's room (1) and item to seller's items (4) -> succeeds cleanly!
    let mut entities = vec![json!({ "id": "player", "kind": "Actor" })];
    let mut init_rels = vec![json!({ "rel": "in_room", "from": "player", "to": "room_0" })];

    for r in 0..10 {
        entities.push(json!({ "id": format!("room_{r}"), "kind": "Room" }));
        entities.push(json!({ "id": format!("merch_{r}"), "kind": "Merchant" }));
        init_rels.push(
            json!({ "rel": "in_room", "from": format!("merch_{r}"), "to": format!("room_{r}") }),
        );
        for k in 0..4 {
            let idx = r * 4 + k;
            let visible = k < 3; // 4th item is hidden from scope, yet still valid for experimentation!
            entities.push(json!({
                "id": format!("item_{idx:02}"),
                "kind": "Item",
                "props": { "visible": visible }
            }));
            init_rels.push(json!({
                "rel": "held_by",
                "from": format!("item_{idx:02}"),
                "to": format!("merch_{r}")
            }));
        }
    }

    let base_world = |with_scopes: bool| {
        let params = if with_scopes {
            json!({
                // Declared alphabetically before `seller` to prove topological ordering!
                "item": {
                    "kind": "Item",
                    "scope": {
                        "op": "and",
                        "items": [
                            { "op": "rel_to", "rel": "held_by", "target": "$seller" },
                            { "op": "prop_eq", "prop": "visible", "value": true }
                        ]
                    }
                },
                "seller": {
                    "kind": "Merchant",
                    "scope": {
                        "op": "rel_to",
                        "rel": "in_room",
                        "target": { "rel_target": "in_room", "of": "player" }
                    }
                }
            })
        } else {
            json!({ "item": "Item", "seller": "Merchant" })
        };
        json!({
            "schema_version": "thinkbrain-core-exp-1",
            "world_id": "scoped_market",
            "kinds": {
                "Room": { "properties": {} },
                "Actor": { "properties": {} },
                "Merchant": { "properties": {} },
                "Item": { "properties": { "visible": { "type": "bool", "default": true } } }
            },
            "relations": {
                "in_room": {
                    "from_kinds": ["Actor", "Merchant"],
                    "to_kinds": ["Room"],
                    "cardinality": "many_to_one",
                    "mutable": true
                },
                "held_by": {
                    "from_kinds": ["Item"],
                    "to_kinds": ["Merchant", "Actor"],
                    "cardinality": "many_to_one",
                    "mutable": true
                }
            },
            "entities": entities,
            "initial_relations": init_rels,
            "actions": [
                {
                    "id": "inspect_ware",
                    "label": "Inspect",
                    "params": params,
                    "allow_when": {
                        "op": "and",
                        "items": [
                            { "op": "same_rel_target", "rel_a": "in_room", "a": "player", "rel_b": "in_room", "b": "$seller" },
                            { "op": "rel_has", "rel": "held_by", "from": "$item", "to": "$seller" }
                        ]
                    },
                    "discover_when": { "op": "true" },
                    "rules": [{ "effects": [{ "op": "emit", "text": "Examined." }] }]
                }
            ]
        })
    };

    // Unscoped blows default candidate budget (400 > 256)
    let unscoped_session = Session::new(compile_json(&base_world(false)), 0);
    assert!(matches!(
        unscoped_session.observe(),
        Err(ObserveError::BudgetExceeded(_))
    ));

    // Scoped succeeds cleanly under default limits and lists ONLY the 3 visible items of merch_0!
    let mut scoped_session = Session::new(compile_json(&base_world(true)), 0);
    let obs = scoped_session.observe().expect("scoped observe succeeds");
    let listed: Vec<&str> = obs
        .affordances
        .iter()
        .map(|a| a.bindings["item"].as_str())
        .collect();
    assert_eq!(listed, vec!["item_00", "item_01", "item_02"]);

    // Unadvertised experimentation preserved: item_03 has visible=false (excluded by scope),
    // yet allow_when holds -> submitting typed PlayerAction for item_03 MUST succeed in step()!
    let exp = scoped_session.step(act(
        "inspect_ware",
        &[("seller", "merch_0"), ("item", "item_03")],
    ));
    assert!(matches!(exp, StepOutcome::Committed { .. }));

    // Budget enforcement on scope scanning: tight max_predicate_evals_observe catches the 40-item scan!
    let tight_limits = Limits {
        max_predicate_evals_observe: 15,
        ..Limits::default()
    };
    let raw_scoped = serde_json::to_vec(&base_world(true)).unwrap();
    let tight_world = compile_world_bytes_with_limits(&raw_scoped, tight_limits).expect("compile");
    let tight_session = Session::new(tight_world, 0);
    assert!(matches!(
        tight_session.observe(),
        Err(ObserveError::BudgetExceeded(_))
    ));
}

#[test]
fn param_scope_compile_time_rejects_cycles_and_self_reference() {
    let make = |params: JsonValue| {
        json!({
            "schema_version": "thinkbrain-core-exp-1",
            "world_id": "cycle_scope",
            "kinds": { "Node": { "properties": {} } },
            "relations": {
                "edge": {
                    "from_kinds": ["Node"],
                    "to_kinds": ["Node"],
                    "cardinality": "many_to_many",
                    "mutable": false
                }
            },
            "entities": [{ "id": "n1", "kind": "Node" }],
            "actions": [{
                "id": "a", "label": "A",
                "params": params,
                "allow_when": { "op": "true" },
                "discover_when": { "op": "true" },
                "rules": [{ "effects": [{ "op": "emit", "text": "ok" }] }]
            }]
        })
    };

    // Mutual cycle: $x -> $y -> $x
    let mutual = make(json!({
        "x": { "kind": "Node", "scope": { "op": "rel_to", "rel": "edge", "target": "$y" } },
        "y": { "kind": "Node", "scope": { "op": "rel_to", "rel": "edge", "target": "$x" } }
    }));
    assert!(
        compile_json_err(&mutual)
            .diagnostics
            .iter()
            .any(|d| d.code == DiagnosticCode::CircularScope)
    );

    // Direct self-reference: $x -> $x
    let self_ref = make(json!({
        "x": { "kind": "Node", "scope": { "op": "rel_from", "rel": "edge", "source": "$x" } }
    }));
    assert!(
        compile_json_err(&self_ref)
            .diagnostics
            .iter()
            .any(|d| d.code == DiagnosticCode::CircularScope)
    );
}

#[test]
fn discover_when_false_bypasses_enumeration_budget_while_allowing_explicit_step() {
    // 20 items x 20 characters = 400 unscoped pairs, exceeding default max_candidates_per_action (256).
    let mut entities = Vec::new();
    for i in 0..20 {
        entities.push(json!({ "id": format!("item_{i:02}"), "kind": "Item" }));
        entities.push(json!({
            "id": format!("char_{i:02}"),
            "kind": "Character",
            "props": { "secret_unlocked": false }
        }));
    }

    let make_world = |discover_false: bool| {
        json!({
            "schema_version": "thinkbrain-core-exp-1",
            "world_id": "hidden_experimentation_bypass",
            "kinds": {
                "Item": { "properties": {} },
                "Character": {
                    "properties": {
                        "secret_unlocked": { "type": "bool", "default": false }
                    }
                }
            },
            "entities": entities,
            "actions": [
                {
                    "id": "ordinary_ping",
                    "label": "Ping",
                    "allow_when": { "op": "true" },
                    "discover_when": { "op": "true" },
                    "rules": [{ "effects": [{ "op": "emit", "text": "Ping." }] }]
                },
                {
                    "id": "hidden_offer",
                    "label": "Offer secretly",
                    "params": {
                        "item": "Item",
                        "target": "Character"
                    },
                    "allow_when": {
                        "op": "prop_eq",
                        "entity": "$target",
                        "prop": "secret_unlocked",
                        "value": false
                    },
                    "discover_when": { "op": if discover_false { "false" } else { "true" } },
                    "rules": [
                        {
                            "effects": [
                                { "op": "set_prop", "entity": "$target", "prop": "secret_unlocked", "value": true },
                                { "op": "emit", "text": "A hidden exchange succeeds." }
                            ]
                        }
                    ]
                }
            ]
        })
    };

    // Control proof: with discover_when: true, 20 x 20 = 400 combinations exceeds default
    // max_candidates_per_action (256) and fails observation with BudgetExceeded.
    let control = Session::new(compile_json(&make_world(false)), 0);
    assert!(matches!(
        control.observe(),
        Err(ObserveError::BudgetExceeded(_))
    ));

    // With discover_when: false, observation bypasses enumeration entirely and succeeds!
    let mut hidden = Session::new(compile_json(&make_world(true)), 0);
    let obs = hidden
        .observe()
        .expect("observe must bypass discover_when: false enumeration");
    assert_eq!(obs.affordances.len(), 1);
    assert_eq!(obs.affordances[0].action_id, "ordinary_ping");
    assert!(
        obs.affordances
            .iter()
            .all(|a| a.action_id != "hidden_offer"),
        "hidden_offer must never appear in observed affordances"
    );

    // Explicit experimentation via Session::step() still succeeds on a valid binding!
    let res = hidden.step(act(
        "hidden_offer",
        &[("item", "item_17"), ("target", "char_12")],
    ));
    assert!(matches!(res, StepOutcome::Committed { .. }));
    assert_eq!(
        hidden.inspect_debug().props["char_12"]["secret_unlocked"],
        Value::Bool(true)
    );

    // Re-attempting now that allow_when is false refuses cleanly with action_unavailable.
    let retry = hidden.step(act(
        "hidden_offer",
        &[("item", "item_17"), ("target", "char_12")],
    ));
    assert_eq!(
        retry,
        StepOutcome::Refused(Refusal {
            code: "action_unavailable".to_owned(),
            message: "That action cannot be performed.".to_owned(),
        })
    );
}

// ---------------------------------------------------------------------------
// 5. Optional Diegetic Bound-Refusal Text & Confidentiality Preservation
// ---------------------------------------------------------------------------

#[test]
fn diegetic_bound_text_respects_taint_and_rng_confidentiality() {
    let world = json!({
        "schema_version": "thinkbrain-core-exp-1",
        "world_id": "bound_confidentiality",
        "kinds": {
            "Meter": {
                "properties": {
                    "val": {
                        "type": "int",
                        "default": 5,
                        "min": 0,
                        "max": 10,
                        "underflow_policy": "reject",
                        "underflow_text": "Meter cannot drop below zero.",
                        "overflow_policy": "reject",
                        "overflow_text": "Meter cannot rise above ten."
                    },
                    "flag": { "type": "bool", "default": false }
                }
            }
        },
        "entities": [{ "id": "m", "kind": "Meter" }],
        "actions": [
            {
                "id": "clean_overflow",
                "label": "Clean overflow",
                "allow_when": { "op": "true" },
                "discover_when": { "op": "true" },
                "rules": [{ "effects": [{ "op": "adjust_int", "entity": "m", "prop": "val", "delta": 99 }] }]
            },
            {
                "id": "tainted_by_prop_overflow",
                "label": "Tainted prop",
                "allow_when": { "op": "true" },
                "discover_when": { "op": "true" },
                "rules": [{
                    "effects": [
                        { "op": "set_prop", "entity": "m", "prop": "flag", "value": true },
                        { "op": "adjust_int", "entity": "m", "prop": "val", "delta": 99 }
                    ]
                }]
            },
            {
                "id": "tainted_by_rng_overflow",
                "label": "Tainted RNG",
                "allow_when": { "op": "true" },
                "discover_when": { "op": "true" },
                "rules": [{
                    "effects": [
                        { "op": "roll_int", "entity": "m", "prop": "val", "min": 11, "max": 20 }
                    ]
                }]
            }
        ]
    });

    let mut s = Session::new(compile_json(&world), 42);
    let snap0 = s.export_snapshot_json().expect("export");

    // 1. Untainted overflow surfaces authored diegetic overflow_text
    let r_clean = s.step_with_diagnostics(act("clean_overflow", &[]));
    assert_eq!(
        r_clean.outcome,
        StepOutcome::Refused(Refusal {
            code: "int_overflow".to_owned(),
            message: "Meter cannot rise above ten.".to_owned(),
        })
    );

    // 2. Prior provisional mutation taints tx -> player refusal scrubbed to uniform action_refused!
    let r_prop = s.step_with_diagnostics(act("tainted_by_prop_overflow", &[]));
    assert_eq!(
        r_prop.outcome,
        StepOutcome::Refused(Refusal {
            code: "action_refused".to_owned(),
            message: "That action could not be completed.".to_owned(),
        })
    );
    assert_eq!(
        r_prop.diagnostic.as_ref().map(|d| d.code.as_str()),
        Some("int_overflow")
    );

    // 3. RollInt overflow taints tx via RNG draw -> player refusal scrubbed AND RNG rolled back!
    let r_rng = s.step_with_diagnostics(act("tainted_by_rng_overflow", &[]));
    assert_eq!(
        r_rng.outcome,
        StepOutcome::Refused(Refusal {
            code: "action_refused".to_owned(),
            message: "That action could not be completed.".to_owned(),
        })
    );
    assert_eq!(
        r_rng.diagnostic.as_ref().map(|d| d.code.as_str()),
        Some("int_overflow")
    );
    assert_eq!(s.export_snapshot_json().expect("export"), snap0);

    // Compile-time negatives: overflow_text with clamp policy, empty text, >256B text
    let mut clamp_with_text = world.clone();
    clamp_with_text["kinds"]["Meter"]["properties"]["val"]["overflow_policy"] = json!("clamp");
    assert!(
        compile_json_err(&clamp_with_text)
            .diagnostics
            .iter()
            .any(|d| d.code == DiagnosticCode::InvalidSchema)
    );

    let mut empty_text = world.clone();
    empty_text["kinds"]["Meter"]["properties"]["val"]["overflow_text"] = json!("");
    assert!(
        compile_json_err(&empty_text)
            .diagnostics
            .iter()
            .any(|d| d.code == DiagnosticCode::OutOfBounds)
    );

    let mut huge_text = world;
    huge_text["kinds"]["Meter"]["properties"]["val"]["underflow_text"] = json!("a".repeat(257));
    assert!(
        compile_json_err(&huge_text)
            .diagnostics
            .iter()
            .any(|d| d.code == DiagnosticCode::OutOfBounds)
    );
}

// ---------------------------------------------------------------------------
// 6. Lossless DecimalI64 across Authoring, Snapshots, and DTOs
// ---------------------------------------------------------------------------

#[test]
fn decimal_i64_lossless_across_authoring_snapshots_and_dtos() {
    let huge_pos = (1i64 << 53) + 1; // 9007199254740993 (not exactly representable in IEEE-754 f64)
    let huge_neg = -huge_pos;

    let world = json!({
        "schema_version": "thinkbrain-core-exp-1",
        "world_id": "decimal_i64_world",
        "kinds": {
            "Ledger": {
                "properties": {
                    "min_edge": {
                        "type": "int",
                        "default": "-9223372036854775808",
                        "min": "-9223372036854775808",
                        "max": "9223372036854775807",
                        "overflow_policy": "reject",
                        "underflow_policy": "reject"
                    },
                    "max_edge": {
                        "type": "int",
                        "default": "9223372036854775807",
                        "min": "-9223372036854775808",
                        "max": "9223372036854775807",
                        "overflow_policy": "reject",
                        "underflow_policy": "reject"
                    },
                    "beyond_f64": {
                        "type": "int",
                        "default": "9007199254740993"
                    },
                    "numeric_label": {
                        "type": "text",
                        "max_bytes": 32,
                        "default": "9007199254740993"
                    }
                }
            }
        },
        "entities": [
            {
                "id": "vault",
                "kind": "Ledger",
                "props": {
                    "min_edge": "-9223372036854775808",
                    "max_edge": "9223372036854775807",
                    "beyond_f64": huge_neg.to_string()
                }
            }
        ],
        "actions": [
            {
                "id": "nudge",
                "label": "Nudge",
                "allow_when": {
                    "op": "prop_cmp",
                    "entity": "vault",
                    "prop": "beyond_f64",
                    "cmp": "lt",
                    "value": "9007199254740993"
                },
                "discover_when": { "op": "true" },
                "rules": [{
                    "effects": [
                        { "op": "adjust_int", "entity": "vault", "prop": "beyond_f64", "delta": "18014398509481986" }
                    ]
                }]
            }
        ]
    });

    let mut s = Session::new(compile_json(&world), 11);
    assert!(matches!(
        s.step(act("nudge", &[])),
        StepOutcome::Committed { .. }
    ));

    // Surface 1: DebugInspection / Value tagged wire DTO unambiguously distinguishes Int vs Text
    let dbg = s.inspect_debug();
    assert_eq!(dbg.props["vault"]["min_edge"], Value::Int(i64::MIN));
    assert_eq!(dbg.props["vault"]["max_edge"], Value::Int(i64::MAX));
    assert_eq!(dbg.props["vault"]["beyond_f64"], Value::Int(huge_pos));
    assert_eq!(
        dbg.props["vault"]["numeric_label"],
        Value::Text(huge_pos.to_string())
    );

    let dto_json = serde_json::to_string(&dbg).expect("serialize DebugInspection");
    let dto_parsed: JsonValue = serde_json::from_str(&dto_json).expect("parse dto");
    assert_eq!(
        dto_parsed["props"]["vault"]["beyond_f64"],
        json!({ "type": "int", "value": "9007199254740993" })
    );
    assert_eq!(
        dto_parsed["props"]["vault"]["numeric_label"],
        json!({ "type": "text", "value": "9007199254740993" })
    );
    let dto_roundtrip: DebugInspection =
        serde_json::from_str(&dto_json).expect("deserialize DebugInspection");
    assert_eq!(dto_roundtrip, dbg);

    // Surface 2: Snapshot encodes PropType::Int as canonical DecimalI64 strings and round-trips losslessly
    let snap_str = s.export_snapshot_json().expect("export snapshot");
    let snap_json: JsonValue = serde_json::from_str(&snap_str).expect("parse snapshot json");
    // The i64 extremes live in immutable slots: they are world data (covered by the digest), never
    // snapshot data. Their lossless value is asserted through `DebugInspection` above and survives
    // the restore below (`s2.inspect_debug() == dbg`).
    assert!(snap_json["props"]["vault"].get("min_edge").is_none());
    assert!(snap_json["props"]["vault"].get("max_edge").is_none());
    assert_eq!(
        snap_json["props"]["vault"]["beyond_f64"],
        json!("9007199254740993")
    );

    let mut s2 = Session::new(compile_json(&world), 99);
    s2.restore_snapshot_bytes(snap_str.as_bytes())
        .expect("restore lossless DecimalI64 snapshot");
    assert_eq!(s2.inspect_debug(), dbg);

    // Snapshot restore MUST reject raw JSON numbers and non-canonical DecimalI64 strings!
    let before_bad = s2.export_snapshot_json().expect("export");
    for bad_val in [
        json!(42),
        json!("+42"),
        json!("042"),
        json!("-0"),
        json!("9223372036854775808"),
    ] {
        let mut tampered = snap_json.clone();
        tampered["props"]["vault"]["beyond_f64"] = bad_val;
        let bytes = serde_json::to_vec(&tampered).unwrap();
        let err = s2
            .restore_snapshot_bytes(&bytes)
            .expect_err("expected strict DecimalI64 restore failure");
        assert!(
            matches!(err, RestoreError::InvalidPropertyValue { .. }),
            "expected InvalidPropertyValue, got {err:?}"
        );
    }
    assert_eq!(s2.export_snapshot_json().expect("export"), before_bad);

    // Surface 3: Authoring rejects non-canonical DecimalI64 strings
    for bad_author in ["+5", "01", "-0", " 5", "9223372036854775808"] {
        let mut bad_w = world.clone();
        bad_w["kinds"]["Ledger"]["properties"]["beyond_f64"]["default"] = json!(bad_author);
        assert!(
            compile_world_bytes(&serde_json::to_vec(&bad_w).unwrap()).is_err(),
            "expected authoring to reject {bad_author:?}"
        );
    }
}
