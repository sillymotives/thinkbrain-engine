//! Grand Consolidation (Core) regressions: GEM-008 baseline findings on the integrated candidate.
//! Experimental branch; no format freeze.

use serde_json::{Value as J, json};
use thinkbrain_core::{
    CompiledWorld, DiagnosticCode, Limits, Session, compile_world_bytes_with_limits,
};

fn compile(w: &J, l: Limits) -> Result<CompiledWorld, Vec<(DiagnosticCode, String)>> {
    compile_world_bytes_with_limits(w.to_string().as_bytes(), l).map_err(|e| {
        e.diagnostics
            .iter()
            .map(|d| (d.code, d.path.clone()))
            .collect()
    })
}

// ---- GEM-008 #3: mixed-kind property bounds are order independent --------------------------

/// `lo` and `hi` are the two target kind names; `lo` declares the narrow bounds. The relation's
/// kinds are visited in sorted name order, so swapping the names swaps which kind comes first.
fn bounds_world(lo: &str, hi: &str, literal: J, prop: J) -> J {
    json!({
        "schema_version": "thinkbrain-core-exp-0",
        "world_id": "mixed_bounds",
        "kinds": {
            lo: { "properties": { "v": { "type": "int", "default": 0, "min": 0, "max": 10 },
                                   "t": { "type": "text", "max_bytes": 4, "default": "" } } },
            hi: { "properties": { "v": { "type": "int", "default": 0, "min": 0, "max": 100 },
                                   "t": { "type": "text", "max_bytes": 40, "default": "" } } },
            "Holder": {}
        },
        "relations": { "pick": { "from_kinds": ["Holder"], "to_kinds": [lo, hi],
                                  "cardinality": "many_to_one", "mutable": true } },
        "entities": [ { "id": "h", "kind": "Holder" }, { "id": "a", "kind": lo },
                      { "id": "b", "kind": hi } ],
        "initial_relations": [ { "rel": "pick", "from": "h", "to": "a" } ],
        "actions": [ { "id": "go", "category": "t", "label": "Go", "params": {},
            "allow_when": { "op": "true" }, "discover_when": { "op": "true" },
            "rules": [ { "effects": [ { "op": "set_prop",
                "entity": { "rel_target": "pick", "of": "h" },
                "prop": prop, "value": literal } ] } ] } ],
        "triggers": [], "views": [], "endings": []
    })
}

#[test]
fn multi_kind_literal_bounds_do_not_depend_on_kind_name_order() {
    // Either kind may be the narrow one: "Alpha" sorts first, "Zeta" last.
    for (lo, hi) in [("Alpha", "Zeta"), ("Zeta", "Alpha")] {
        // 50 fits the wide kind only: it must be rejected whichever kind is visited first.
        let err = compile(
            &bounds_world(lo, hi, json!(50), json!("v")),
            Limits::default(),
        )
        .expect_err(&format!("({lo},{hi}) 50 must be rejected"));
        assert!(
            err.iter().any(|(_, p)| p.ends_with(".value")),
            "({lo},{hi}): {err:?}"
        );
        // 5 fits both kinds: accepted whichever order.
        compile(
            &bounds_world(lo, hi, json!(5), json!("v")),
            Limits::default(),
        )
        .unwrap_or_else(|e| panic!("({lo},{hi}) 5 must compile: {e:?}"));
        // text: 5 bytes fit only the wide kind
        assert!(
            compile(
                &bounds_world(lo, hi, json!("abcde"), json!("t")),
                Limits::default()
            )
            .is_err(),
            "({lo},{hi}) wide-only text must be rejected"
        );
        compile(
            &bounds_world(lo, hi, json!("abcd"), json!("t")),
            Limits::default(),
        )
        .unwrap_or_else(|e| panic!("({lo},{hi}) 4-byte text must compile: {e:?}"));
    }
}

// ---- GEM-008 #2: indexed observation is billed the same however large the hub ----------------

fn hub_world(noise: usize) -> J {
    let mut entities = vec![json!({ "id": "hub", "kind": "Hub" })];
    let mut rels = Vec::new();
    for i in 0..3 {
        entities.push(json!({ "id": format!("a{i}"), "kind": "Wanted" }));
        rels.push(json!({ "rel": "tag", "from": format!("a{i}"), "to": "hub" }));
    }
    for i in 0..noise {
        entities.push(json!({ "id": format!("n{i:04}"), "kind": "Noise" }));
        rels.push(json!({ "rel": "tag", "from": format!("n{i:04}"), "to": "hub" }));
    }
    json!({
        "schema_version": "thinkbrain-core-exp-0",
        "world_id": "hub",
        "kinds": { "Hub": {}, "Wanted": {}, "Noise": {} },
        "relations": { "tag": { "from_kinds": ["Wanted", "Noise"], "to_kinds": ["Hub"],
                                 "cardinality": "many_to_one", "mutable": false } },
        "entities": entities,
        "initial_relations": rels,
        "actions": [],
        "triggers": [],
        "views": [ { "id": "v", "title": "V", "sections": [ { "kind": "entity_list",
            "title": "Wanted", "entity_kind": "Wanted",
            "filter": { "op": "rel_has", "rel": "tag", "from": "$self", "to": "hub" },
            "label": "item" } ] } ],
        "endings": []
    })
}

/// Smallest observation predicate budget under which `observe()` succeeds, and its listing.
fn min_observe_budget(w: &J) -> (usize, usize) {
    min_observe_budget_mode(w, false)
}

#[allow(unused_variables)]
fn set_work_based(s: &mut Session, on: bool) {
    #[cfg(feature = "athenaeum-instrument")]
    s.experimental_set_work_based_observe_charge(on);
}

fn min_observe_budget_mode(w: &J, work_based: bool) -> (usize, usize) {
    for n in 0..4000usize {
        let l = Limits {
            max_predicate_evals_observe: n,
            max_entities: 4096,
            max_json_nodes: 10_000_000,
            ..Limits::default()
        };
        let Ok(c) = compile(w, l) else { continue };
        let mut sess = Session::new(c, 1);
        set_work_based(&mut sess, work_based);
        if let Ok(o) = sess.observe() {
            let items = format!("{:?}", o.views).matches("entity_id").count();
            return (n, items);
        }
    }
    panic!("never observable");
}

#[test]
fn hub_degree_does_not_change_observation_cost_or_result() {
    let (small_budget, small_items) = min_observe_budget(&hub_world(2));
    let (big_budget, big_items) = min_observe_budget(&hub_world(300));
    assert_eq!(small_items, 3);
    assert_eq!(big_items, 3);
    // Billed as the scan bills it: |Wanted| evaluations, independent of the hub's other edges.
    assert_eq!(
        small_budget, big_budget,
        "observation cost must not depend on neighbours of other kinds"
    );
}

#[cfg(feature = "athenaeum-instrument")]
#[test]
fn work_based_mode_bounds_hub_work_and_bills_each_neighbour_once() {
    // Experimental work-based billing: a hub with 300 neighbours of another kind must not cost
    // more than the 3-candidate scan, and a hit is billed once (not neighbour + evaluation).
    let (small, _) = min_observe_budget_mode(&hub_world(2), true);
    let (big, items) = min_observe_budget_mode(&hub_world(300), true);
    assert_eq!(items, 3);
    assert_eq!(small, big, "hub degree must not inflate work-based cost");
    assert!(
        big <= 4,
        "bounded by the scan (3 candidates) plus the probe: {big}"
    );
}
