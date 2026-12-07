//! Palimpsest measurement: capacity ceiling and costs of the compact sparse (exp-2) snapshot, the only
//! snapshot format. Prints TSV. `export_bytes_all_touched` is the compact on-the-wire size. Experimental; run with `cargo run --release -p thinkbrain-core --example palimpsest_measure`.
use serde_json::{Value as J, json};
use std::time::Instant;
use thinkbrain_core::{Limits, Session, compile_world_bytes_with_limits};

fn world(n: usize, imm_text: usize, text_bytes: usize, writable_ints: usize) -> J {
    let mut props = serde_json::Map::new();
    for i in 0..writable_ints {
        props.insert(
            format!("w{i}"),
            json!({ "type": "int", "default": 0, "min": 0, "max": 9,
                    "overflow_policy": "clamp", "underflow_policy": "clamp" }),
        );
    }
    for i in 0..imm_text {
        props.insert(
            format!("t{i}"),
            json!({ "type": "text", "max_bytes": text_bytes, "default": "" }),
        );
    }
    let entities: Vec<J> = (0..n)
        .map(|i| json!({ "id": format!("c{i}"), "kind": "Concept" }))
        .collect();
    let effects: Vec<J> = (0..writable_ints)
        .map(|i| json!({ "op": "adjust_int", "entity": "$c", "prop": format!("w{i}"), "delta": 1 }))
        .collect();
    json!({
        "schema_version": "thinkbrain-core-exp-1", "world_id": "m",
        "kinds": { "Concept": { "properties": props } },
        "relations": {}, "entities": entities, "initial_relations": [],
        "actions": [ { "id": "bump", "category": "t", "label": "Bump",
            "params": { "c": { "kind": "Concept" } },
            "allow_when": { "op": "true" }, "discover_when": { "op": "true" },
            "rules": [ { "effects": effects } ] } ],
        "triggers": [], "views": [], "endings": []
    })
}

fn wide() -> Limits {
    Limits {
        max_entities: 1_000_000,
        max_source_bytes: 512 * 1024 * 1024,
        max_json_nodes: 50_000_000,
        ..Limits::default()
    }
}

fn ok(n: usize, shape: (usize, usize, usize)) -> bool {
    let w = world(n, shape.0, shape.1, shape.2);
    compile_world_bytes_with_limits(w.to_string().as_bytes(), wide()).is_ok()
}

fn ceiling(shape: (usize, usize, usize)) -> usize {
    let (mut lo, mut hi) = (1usize, 1usize);
    while ok(hi, shape) {
        lo = hi;
        hi *= 2;
        if hi > 400_000 {
            return lo;
        }
    }
    while hi - lo > 1 {
        let mid = (lo + hi) / 2;
        if ok(mid, shape) { lo = mid } else { hi = mid }
    }
    lo
}

fn median(mut v: Vec<f64>) -> f64 {
    v.sort_by(|a, b| a.partial_cmp(b).unwrap());
    v[v.len() / 2]
}

fn main() {
    println!(
        "shape\tmax_concepts\tworst_bytes_per_concept\tcompile_ms_at_max\texport_bytes_all_touched\texport_ms\trestore_ms"
    );
    // (immutable text slots, text max_bytes, writable int slots)
    for (name, shape) in [
        ("light 4x24+1w", (4, 24, 1)),
        ("medium 8x24+1w", (8, 24, 1)),
        ("heavy 12x48+2w", (12, 48, 2)),
    ] {
        let max = ceiling(shape);
        let raw = world(max, shape.0, shape.1, shape.2).to_string();
        let t = Instant::now();
        let c = compile_world_bytes_with_limits(raw.as_bytes(), wide()).unwrap();
        let compile_ms = t.elapsed().as_secs_f64() * 1e3;
        let per = (2 * 1024 * 1024) / max.max(1);
        let mut s = Session::new(c, 1);
        // touch every writable slot of the first min(max, 2000) concepts to get a realistic save
        for i in 0..max.min(2000) {
            let mut b = std::collections::BTreeMap::new();
            b.insert("c".to_owned(), format!("c{i}"));
            let _ = s.step(thinkbrain_core::Event::PlayerAction {
                action_id: "bump".to_owned(),
                bindings: b,
            });
        }
        let t = Instant::now();
        let snap = s.export_snapshot_json().unwrap();
        let export_ms = t.elapsed().as_secs_f64() * 1e3;
        let mut r = Session::new(
            compile_world_bytes_with_limits(raw.as_bytes(), wide()).unwrap(),
            1,
        );
        let t = Instant::now();
        r.restore_snapshot_bytes(snap.as_bytes()).unwrap();
        let restore_ms = t.elapsed().as_secs_f64() * 1e3;
        println!(
            "{name}\t{max}\t~{per}\t{compile_ms:.1}\t{}\t{export_ms:.2}\t{restore_ms:.2}",
            snap.len()
        );
    }

    // Compile-time cost (includes the write-set analysis) at one world size (median of 31).
    println!("\ncompile_cost\tconcepts\tmedian_ms");
    for n in [500usize, 1000, 10000, 15000] {
        let raw = world(n, 8, 24, 2).to_string();
        let v: Vec<f64> = (0..31)
            .map(|_| {
                let t = Instant::now();
                let _ = compile_world_bytes_with_limits(raw.as_bytes(), wide()).unwrap();
                t.elapsed().as_secs_f64() * 1e3
            })
            .collect();
        println!("compile_cost\t{n}\t{:.1}", median(v));
    }
}
