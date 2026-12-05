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
