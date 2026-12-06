//! GEM-021 M-03: the compact sparse closure bound must upper-bound a real, pathological, valid
//! snapshot before any capacity credit is taken. The world uses the longest allowed identifiers,
//! the widest value of every type, control characters that expand six-fold when escaped, the
//! largest u64 headers and a full mutable-edge set. The bound is read back exactly by finding the
//! smallest `max_snapshot_*` cap at which the world compiles (the closure passes iff bound <= cap).

use serde_json::{Value as J, json};
use thinkbrain_core::{
    CompiledWorld, Limits, Session, compile_world_bytes_with_limits, parse_strict_json,
};

const N: usize = 3;

fn ident(prefix: &str, i: usize) -> String {
    // 64 bytes exactly: prefix + 2-digit index + padding.
    let head = format!("{prefix}{i:02}");
    format!("{head}{}", "x".repeat(64 - head.len()))
}

fn world() -> J {
    let text_p = ident("t", 0);
    let int_p = ident("i", 0);
    let enum_p = ident("m", 0);
    let bool_p = ident("b", 0);
    let long_variant = ident("v", 0);
    let rel = ident("r", 0);
    let world_id = ident("w", 0);
    let ending = ident("z", 0);
    let eids: Vec<String> = (0..N).map(|i| ident("e", i)).collect();
    let entities: Vec<J> = eids
        .iter()
        .map(|e| json!({ "id": e, "kind": "k" }))
        .collect();
    let mut props = serde_json::Map::new();
    props.insert(
        text_p.clone(),
        json!({ "type": "text", "max_bytes": 100, "default": "" }),
    );
    props.insert(
        int_p.clone(),
        json!({ "type": "int", "default": 0, "min": i64::MIN, "max": i64::MAX,
                "overflow_policy": "clamp", "underflow_policy": "clamp" }),
    );
    props.insert(
        enum_p.clone(),
        json!({ "type": "enum", "values": ["a", long_variant], "default": "a" }),
    );
    props.insert(bool_p.clone(), json!({ "type": "bool", "default": true }));
    json!({
        "schema_version": "thinkbrain-core-exp-1",
        "world_id": world_id,
        "kinds": { "k": { "properties": props } },
        "relations": { rel.clone(): { "from_kinds": ["k"], "to_kinds": ["k"],
                                      "cardinality": "many_to_many", "mutable": true } },
        "entities": entities,
        "initial_relations": [],
        "actions": [ { "id": "go", "category": "t", "label": "Go",
            "params": { "a": { "kind": "k" }, "b": { "kind": "k" } },
            "allow_when": { "op": "true" }, "discover_when": { "op": "true" },
            "rules": [ { "effects": [
                { "op": "set_prop", "entity": "$a", "prop": text_p, "value": "x" },
                { "op": "set_prop", "entity": "$a", "prop": int_p, "value": 1 },
                { "op": "set_prop", "entity": "$a", "prop": enum_p, "value": "a" },
                { "op": "set_prop", "entity": "$a", "prop": bool_p, "value": false },
                { "op": "set_rel", "rel": rel, "from": "$a", "to": "$b" } ] } ] } ],
        "triggers": [], "views": [],
        "endings": [ { "id": ending, "when": { "op": "prop_eq", "entity": eids[0],
                       "prop": bool_p, "value": true }, "text": "end" } ]
    })
}

fn limits(max_bytes: usize, max_nodes: usize) -> Limits {
    let mut l = Limits::default().with_sparse_snapshots();
    l.max_mutable_edges = N * N;
    l.max_snapshot_bytes = max_bytes;
    l.max_snapshot_nodes = max_nodes;
    l
}

fn compiles(w: &J, l: Limits) -> bool {
    compile_world_bytes_with_limits(w.to_string().as_bytes(), l).is_ok()
}

/// Smallest value of `cap` in `[lo, hi]` for which `ok(cap)` holds (ok is monotone).
fn smallest(mut lo: usize, mut hi: usize, ok: impl Fn(usize) -> bool) -> usize {
    assert!(ok(hi), "must compile at the upper end");
    while lo < hi {
        let mid = lo + (hi - lo) / 2;
        if ok(mid) {
            hi = mid;
        } else {
            lo = mid + 1;
        }
    }
    lo
}

fn pathological_snapshot(session: &Session, w: &J) -> String {
    let mut v: J = serde_json::from_str(&session.export_snapshot_json().unwrap()).unwrap();
    let p = |c: char, i| ident(&c.to_string(), i);
    let longest = p('v', 0);
    let mut props = serde_json::Map::new();
    for i in 0..N {
        let e = p('e', i);
        // Control characters escape to six bytes each, the widest expansion JSON gives.
        props.insert(
            e,
            json!({
                p('t', 0): "\u{1}".repeat(100),
                p('i', 0): i64::MIN.to_string(),
                p('m', 0): longest,
                p('b', 0): false,
            }),
        );
    }
    v["props"] = J::Object(props);
    let mut edges = Vec::new();
    for a in 0..N {
        for b in 0..N {
            edges.push((p('e', a), p('e', b)));
        }
    }
    edges.sort();
    v["rels"][p('r', 0)] = J::Array(edges.iter().map(|(a, b)| json!([a, b])).collect());
    for k in ["step", "rng_seed", "rng_state"] {
        v[k] = json!(u64::MAX.to_string());
    }
    v["ended"] = json!(p('z', 0));
    let _ = w;
    serde_json::to_string(&v).unwrap()
}

#[test]
fn the_compact_closure_bound_covers_a_saturated_snapshot() {
    let w = world();
    let wide = limits(8 << 20, 1_000_000);
    let compiled: CompiledWorld =
        compile_world_bytes_with_limits(w.to_string().as_bytes(), wide.clone())
            .unwrap_or_else(|e| panic!("{:?}", e.diagnostics));
    let session = Session::new(compiled, 7);
    let snap = pathological_snapshot(&session, &w);

    // The save must itself be valid: restore it and require byte-identical export.
    let mut s = Session::new(
        compile_world_bytes_with_limits(w.to_string().as_bytes(), wide).unwrap(),
        7,
    );
    s.restore_snapshot_bytes(snap.as_bytes())
        .unwrap_or_else(|e| panic!("pathological snapshot must be valid: {e:?}"));
    let exported = s.export_snapshot_json().unwrap();
    assert_eq!(exported, snap);
    let actual_bytes = exported.len();

    // Parsed node count, measured by the same parser the restore path uses.
    let actual_nodes = smallest(1, 1_000_000, |n| {
        parse_strict_json(exported.as_bytes(), 8 << 20, 16, n).is_ok()
    });

    // The closure's own bound, read back exactly.
    let bound_bytes = smallest(1, 8 << 20, |c| compiles(&w, limits(c, 1_000_000)));
    let bound_nodes = smallest(1, 1_000_000, |c| compiles(&w, limits(8 << 20, c)));

    println!(
        "actual {actual_bytes} B / {actual_nodes} nodes; bound {bound_bytes} B / {bound_nodes} nodes"
    );
    assert!(
        actual_bytes <= bound_bytes,
        "bytes: {actual_bytes} > {bound_bytes}"
    );
    assert!(
        actual_nodes <= bound_nodes,
        "nodes: {actual_nodes} > {bound_nodes}"
    );
    // A bound that is wildly loose would waste the capacity credit it exists to grant.
    assert!(
        bound_bytes * 100 <= actual_bytes * 115,
        "bytes bound over 15% loose"
    );
    assert!(
        bound_nodes * 100 <= actual_nodes * 115,
        "node bound over 15% loose"
    );
}

#[test]
fn a_world_whose_bound_exceeds_the_cap_never_gets_that_far() {
    // One byte under the bound refuses the world, so no snapshot can exceed the cap at runtime.
    let w = world();
    let bound = smallest(1, 8 << 20, |c| compiles(&w, limits(c, 1_000_000)));
    assert!(!compiles(&w, limits(bound - 1, 1_000_000)));
    assert!(compiles(&w, limits(bound, 1_000_000)));
}
