// M-11 heap & WASM linear-memory measurement harness (evidence only; NOT part of Core behaviour).
// Reuses the exact counting-allocator methodology from `m11-measure:crates/thinkbrain-core/examples/m11_heap.rs`
// (families A-E) and extends it with Errata (`fixtures/errata/world.json`), repeated sessions,
// and `wasm32-wasip1` guest linear-memory (`memory.size`) reporting.
//
// Usage:
//   cargo run --release --locked -p thinkbrain-cli --example m11_heap
//   wasmtime --dir=. target/wasm32-wasip1/release/examples/m11_heap.wasm
//
// Distinguishes:
//   - `peak_heap_B` / `retained_B`: exact Rust GlobalAlloc bytes above entry baseline (heap only).
//   - `wasm_linear_B`: WASM guest linear memory (`memory.size * 65536`; 0 on native targets).
// Not RSS/PSS, not browser memory, and not a device claim.

use serde_json::{Value as J, json};
use std::alloc::{GlobalAlloc, Layout, System};
use std::collections::BTreeMap;
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use std::time::Instant;
use thinkbrain_core::{Event, Limits, Session, compile_world_bytes_with_limits};

struct Counting;
static CUR: AtomicUsize = AtomicUsize::new(0);
static PEAK: AtomicUsize = AtomicUsize::new(0);

unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        let p = unsafe { System.alloc(l) };
        if !p.is_null() {
            let c = CUR.fetch_add(l.size(), Relaxed) + l.size();
            PEAK.fetch_max(c, Relaxed);
        }
        p
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        unsafe { System.dealloc(p, l) };
        CUR.fetch_sub(l.size(), Relaxed);
    }
    unsafe fn realloc(&self, p: *mut u8, l: Layout, n: usize) -> *mut u8 {
        let q = unsafe { System.realloc(p, l, n) };
        if !q.is_null() {
            if n >= l.size() {
                let c = CUR.fetch_add(n - l.size(), Relaxed) + (n - l.size());
                PEAK.fetch_max(c, Relaxed);
            } else {
                CUR.fetch_sub(l.size() - n, Relaxed);
            }
        }
        q
    }
}

#[global_allocator]
static A: Counting = Counting;

#[cfg(target_arch = "wasm32")]
fn wasm_linear_bytes() -> usize {
    core::arch::wasm32::memory_size(0) * 65_536
}

#[cfg(not(target_arch = "wasm32"))]
fn wasm_linear_bytes() -> usize {
    0
}

struct Sample {
    peak: usize,
    kept: isize,
    lin: usize,
    ms: f64,
}

/// Run `f`; return `(result, Sample)` where `peak`/`kept` are exact allocator bytes above
/// entry baseline and `lin` is guest wasm linear memory (`memory.size * 65536`; 0 on native).
fn measure<T>(f: impl FnOnce() -> T) -> (T, Sample) {
    let base = CUR.load(Relaxed);
    PEAK.store(base, Relaxed);
    let t = Instant::now();
    let r = f();
    let ms = t.elapsed().as_secs_f64() * 1000.0;
    let peak = PEAK.load(Relaxed).saturating_sub(base);
    let kept = CUR.load(Relaxed) as isize - base as isize;
    let lin = wasm_linear_bytes();
    (
        r,
        Sample {
            peak,
            kept,
            lin,
            ms,
        },
    )
}

fn row(preset: &str, phase: &str, n: usize, src: usize, s: Sample) {
    println!(
        "{preset}\t{phase}\t{n}\t{src}\t{}\t{}\t{}\t{:.2}",
        s.peak, s.kept, s.lin, s.ms
    );
}

/// Family A / B: `n` entities of kind N, each overriding `k` immutable text slots, with two
/// writable int slots written by the single action.
fn world(n: usize, k: usize) -> Vec<u8> {
    let mut props = serde_json::Map::new();
    for w in ["v", "w"] {
        props.insert(
            w.into(),
            json!({ "type": "int", "default": 0, "min": 0, "max": 99,
                    "overflow_policy": "clamp", "underflow_policy": "clamp" }),
        );
    }
    for i in 0..k {
        props.insert(
            format!("t{i}"),
            json!({ "type": "text", "max_bytes": 16, "default": "d" }),
        );
    }
    let entities: Vec<J> = (0..n)
        .map(|i| {
            let mut o = serde_json::Map::new();
            for j in 0..k {
                o.insert(format!("t{j}"), J::String(format!("{j}x{i}")));
            }
            json!({ "id": format!("e{i}"), "kind": "N", "props": o })
        })
        .collect();
    serde_json::to_vec(&json!({
        "schema_version": "thinkbrain-core-exp-1", "world_id": "m11",
        "kinds": { "N": { "properties": props } },
        "relations": {}, "entities": entities, "initial_relations": [],
        "actions": [ { "id": "go", "category": "t", "label": "Go",
            "params": { "e": { "kind": "N" } },
            "allow_when": { "op": "true" }, "discover_when": { "op": "true" },
            "rules": [ { "effects": [
                { "op": "adjust_int", "entity": "$e", "prop": "v", "delta": 1 },
                { "op": "adjust_int", "entity": "$e", "prop": "w", "delta": 1 } ] } ] } ],
        "triggers": [], "views": [], "endings": []
    }))
    .unwrap()
}

fn admitted(n: usize, k: usize, lim: &Limits) -> bool {
    compile_world_bytes_with_limits(&world(n, k), lim.clone()).is_ok()
}

fn largest_admitted(lim: &Limits, k: usize, hi: usize) -> usize {
    let (mut lo, mut hi) = (1usize, hi);
    if admitted(hi, k, lim) {
        return hi;
    }
    while lo + 1 < hi {
        let mid = (lo + hi) / 2;
        if admitted(mid, k, lim) {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    lo
}

/// Family C / D: writable-heavy. `w` writable text (C) or int (D) slots per entity.
fn world_c(n: usize, w: usize, ints: bool) -> Vec<u8> {
    let mut props = serde_json::Map::new();
    let mut effects = Vec::new();
    for i in 0..w {
        let (ty, val) = if ints {
            (
                json!({ "type": "int", "default": 0, "min": 0, "max": 9223372036854775806i64,
                        "overflow_policy": "clamp", "underflow_policy": "clamp" }),
                json!(1234567890123456789i64),
            )
        } else {
            (
                json!({ "type": "text", "max_bytes": 16, "default": "d" }),
                json!("0123456789abcdef"),
            )
        };
        props.insert(format!("w{i}"), ty);
        effects.push(
            json!({ "op": "set_prop", "entity": "$e", "prop": format!("w{i}"),
            "value": val }),
        );
    }
    let entities: Vec<J> = (0..n)
        .map(|i| json!({ "id": format!("e{i}"), "kind": "N" }))
        .collect();
    serde_json::to_vec(&json!({
        "schema_version": "thinkbrain-core-exp-1", "world_id": "m11c",
        "kinds": { "N": { "properties": props } },
        "relations": {}, "entities": entities, "initial_relations": [],
        "actions": [ { "id": "go", "category": "t", "label": "Go",
            "params": { "e": { "kind": "N" } },
            "allow_when": { "op": "true" }, "discover_when": { "op": "true" },
            "rules": [ { "effects": effects } ] } ],
        "triggers": [], "views": [], "endings": []
    }))
    .unwrap()
}

fn main_c(pname: &str, lim: &Limits, ints: bool) {
    let name = &format!("{pname}/{}", if ints { "D" } else { "C" });
    let w = lim.max_props_per_kind.min(120);
    let (mut lo, mut hi) = (1usize, lim.max_entities.min(100_000));
    let ok = |n: usize| compile_world_bytes_with_limits(&world_c(n, w, ints), lim.clone()).is_ok();
    if !ok(hi) {
        while lo + 1 < hi {
            let mid = (lo + hi) / 2;
            if ok(mid) {
                lo = mid;
            } else {
                hi = mid;
            }
        }
        hi = lo;
    }
    let n = hi;
    let raw = world_c(n, w, ints);
    let c = compile_world_bytes_with_limits(&raw, lim.clone()).unwrap();
    let mut s = Session::new(c, 7);
    let snap0 = s.export_snapshot_json().unwrap();
    let mut v: J = serde_json::from_str(&snap0).unwrap();
    let mut props = serde_json::Map::new();
    for i in 0..n {
        let mut o = serde_json::Map::new();
        for j in 0..w {
            o.insert(
                format!("w{j}"),
                if ints {
                    J::String("1234567890123456789".to_owned())
                } else {
                    J::String("0123456789abcdef".to_owned())
                },
            );
        }
        props.insert(format!("e{i}"), J::Object(o));
    }
    v["props"] = J::Object(props);
    let full = serde_json::to_string(&v).unwrap();
    let (r, m) = measure(|| s.restore_snapshot_bytes(full.as_bytes()));
    let phase = if r.is_ok() {
        "restore_worst_ok"
    } else {
        "restore_worst_REFUSED"
    };
    row(name, phase, n, full.len(), m);
    let (exp, m) = measure(|| s.export_snapshot_json().unwrap());
    row(name, "export_worst", n, exp.len(), m);
    let mut bad = full.into_bytes();
    bad.push(b' ');
    let (r2, m) = measure(|| s.restore_snapshot_bytes(&bad));
    assert!(r2.is_err());
    row(name, "restore_rejected_trailing", n, bad.len(), m);
}

/// Family E: dense predicates. `acts` actions, each guarded by one `and` of `p` flat `prop_eq` terms.
fn world_e(acts: usize, p: usize) -> Vec<u8> {
    let term = json!({ "op": "prop_eq", "entity": "e0", "prop": "flag", "value": true });
    let items: Vec<J> = (0..p).map(|_| term.clone()).collect();
    let actions: Vec<J> = (0..acts)
        .map(|i| {
            json!({ "id": format!("a{i}"), "category": "t", "label": "A",
                "allow_when": { "op": "and", "items": items },
                "discover_when": { "op": "true" },
                "rules": [ { "effects": [ { "op": "set_prop", "entity": "e0",
                    "prop": "flag", "value": true } ] } ] })
        })
        .collect();
    serde_json::to_vec(&json!({
        "schema_version": "thinkbrain-core-exp-1", "world_id": "m11e",
        "kinds": { "N": { "properties": { "flag": { "type": "bool", "default": false } } } },
        "relations": {}, "entities": [ { "id": "e0", "kind": "N" } ],
        "initial_relations": [], "actions": actions, "triggers": [], "views": [], "endings": []
    }))
    .unwrap()
}

fn main_e(pname: &str, lim: &Limits) {
    let name = &format!("{pname}/E");
    let acts = lim.max_actions;
    let ok = |p: usize| compile_world_bytes_with_limits(&world_e(acts, p), lim.clone()).is_ok();
    if !ok(1) {
        return;
    }
    let (mut lo, mut hi) = (1usize, 1usize);
    while ok(hi * 2) && hi < 1 << 20 {
        hi *= 2;
    }
    lo = lo.max(hi);
    hi *= 2;
    while lo + 1 < hi {
        let mid = (lo + hi) / 2;
        if ok(mid) {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    let raw = world_e(acts, lo);
    let (c, m) = measure(|| {
        compile_world_bytes_with_limits(&raw, lim.clone()).expect("admitted world compiles")
    });
    row(name, "compile", acts * lo, raw.len(), m);
    let (_s, m) = measure(|| Session::new(c, 7));
    row(name, "session_new", acts * lo, raw.len(), m);
    let over = world_e(acts, lo + 1);
    let (r, m) = measure(|| compile_world_bytes_with_limits(&over, lim.clone()));
    assert!(r.is_err());
    row(name, "refuse_one_past", acts * (lo + 1), over.len(), m);
}

/// Real Errata candidate workload (`fixtures/errata/world.json` + longest walkthrough from `oracle.json`).
fn measure_errata() {
    let raw = include_bytes!("../../../fixtures/errata/world.json");
    let oracle: J =
        serde_json::from_slice(include_bytes!("../../../fixtures/errata/oracle.json")).unwrap();
    let longest = oracle["walkthroughs"]
        .as_array()
        .unwrap()
        .iter()
        .max_by_key(|w| w["steps"].as_array().unwrap().len())
        .unwrap();
    let seed = longest["seed"].as_u64().unwrap();
    let events: Vec<Event> = longest["steps"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|row| row.get("event").filter(|e| !e.is_null()))
        .map(|e| {
            let action_id = e["action_id"].as_str().unwrap().to_owned();
            let bindings = e["bindings"]
                .as_object()
                .map(|m| {
                    m.iter()
                        .map(|(k, v)| (k.clone(), v.as_str().unwrap().to_owned()))
                        .collect()
                })
                .unwrap_or_default();
            Event::PlayerAction {
                action_id,
                bindings,
            }
        })
        .collect();
    let lim = Limits::conservative();
    let name = "errata/conservative";

    {
        // 1. Compile Errata Core world
        let (compiled, m) =
            measure(|| compile_world_bytes_with_limits(raw, lim.clone()).expect("errata compiles"));
        let ents = compiled.entity_count();
        row(name, "compile", ents, raw.len(), m);

        // 2. Session creation
        let (mut session, m) = measure(|| Session::new(compiled.clone(), seed));
        row(name, "session_new", ents, raw.len(), m);

        // 3. Initial observation
        let (_obs, m) = measure(|| session.observe().unwrap());
        row(name, "observe_initial", ents, raw.len(), m);

        // 4. Longest walkthrough (typed events + observe per step)
        let (step_count, m) = measure(|| {
            for ev in &events {
                let _ = session.step(ev.clone());
                let _ = session.observe().unwrap();
            }
            events.len()
        });
        row(name, "walkthrough_longest", step_count, raw.len(), m);

        // 5. Export sparse snapshot at end of walkthrough
        let (snap, m) = measure(|| session.export_snapshot_json().unwrap());
        row(name, "export_snapshot", ents, snap.len(), m);

        // 6. Sparse restore into a fresh session
        let mut fresh = Session::new(compiled.clone(), seed);
        let (r_ok, m) = measure(|| fresh.restore_snapshot_bytes(snap.as_bytes()));
        assert!(r_ok.is_ok());
        row(name, "restore_fresh_ok", ents, snap.len(), m);

        // 7. Sparse restore over an already-populated session (simultaneous live heap)
        let (r_pop, m) = measure(|| session.restore_snapshot_bytes(snap.as_bytes()));
        assert!(r_pop.is_ok());
        row(name, "restore_populated_ok", ents, snap.len(), m);

        // 8. Rejected restore (trailing space over populated session)
        let mut bad_snap = snap.as_bytes().to_vec();
        bad_snap.push(b' ');
        let (r_bad, m) = measure(|| session.restore_snapshot_bytes(&bad_snap));
        assert!(r_bad.is_err());
        row(name, "restore_rejected_trailing", ents, bad_snap.len(), m);

        // 9. Sustained 200-step session (replaying legal/refused actions + observe each step)
        let mut sustained = Session::new(compiled.clone(), seed);
        let (n_steps, m) = measure(|| {
            let mut count = 0usize;
            while count < 200 {
                let obs = sustained.observe().unwrap();
                if obs.ended.is_some() || obs.affordances.is_empty() {
                    sustained = Session::new(compiled.clone(), seed.wrapping_add(count as u64));
                    continue;
                }
                let aff = &obs.affordances[count % obs.affordances.len()];
                let _ = sustained.step(Event::PlayerAction {
                    action_id: aff.action_id.clone(),
                    bindings: aff.bindings.clone(),
                });
                count += 1;
            }
            count
        });
        row(name, "sustained_200_steps", n_steps, raw.len(), m);
    }

    let ents = 195usize;
    // 10. Repeated 10x full session load/play/export/restore/drop cycles (after dropping prior
    //     sessions): verifies zero heap leak and flat WASI linear memory across sessions 1..=10.
    let (cycles, m) = measure(|| {
        for i in 0..10u64 {
            let c = compile_world_bytes_with_limits(raw, lim.clone()).unwrap();
            let mut s = Session::new(c, seed + i);
            for ev in &events {
                let _ = s.step(ev.clone());
                let _ = s.observe().unwrap();
            }
            let exported = s.export_snapshot_json().unwrap();
            s.restore_snapshot_bytes(exported.as_bytes()).unwrap();
        }
        10usize
    });
    row(name, "repeated_10_sessions", cycles, raw.len(), m);

    // 11. Refused workloads: +1 byte over 256 KiB cap, truncated JSON, tiny closure cap
    let mut big = raw.to_vec();
    big.resize(lim.max_source_bytes + 1, b' ');
    let (r_big, m) = measure(|| compile_world_bytes_with_limits(&big, lim.clone()).is_err());
    assert!(r_big);
    row(name, "refuse_source_cap_plus_1", ents, big.len(), m);

    let trunc = &raw[..raw.len() / 2];
    let (r_trunc, m) = measure(|| compile_world_bytes_with_limits(trunc, lim.clone()).is_err());
    assert!(r_trunc);
    row(name, "refuse_truncated_json", ents, trunc.len(), m);

    let mut tight = lim.clone();
    tight.max_snapshot_bytes = 256;
    let (r_tight, m) = measure(|| compile_world_bytes_with_limits(raw, tight).is_err());
    assert!(r_tight);
    row(name, "refuse_closure", ents, raw.len(), m);
}

fn main() {
    let run_synthetic = std::env::args().any(|a| a == "--all");
    println!(
        "preset\tphase\tentities\tsource_bytes\tpeak_heap_B\tretained_B\twasm_linear_B\tms_indicative"
    );
    row(
        "startup",
        "baseline",
        0,
        0,
        Sample {
            peak: CUR.load(Relaxed),
            kept: CUR.load(Relaxed) as isize,
            lin: wasm_linear_bytes(),
            ms: 0.0,
        },
    );

    // Run Errata first so its WASI linear-memory high-water mark is NOT masked by larger
    // synthetic workshop-experimental allocations.
    measure_errata();

    let mut presets: Vec<(&str, Limits)> = vec![("conservative", Limits::conservative())];
    if run_synthetic {
        presets.push(("workshop_experimental", Limits::workshop_experimental()));
    }

    for (pname, lim) in presets {
        main_e(pname, &lim);
        main_c(pname, &lim, false);
        main_c(pname, &lim, true);
        for (fam, k) in [("A", 6usize), ("B", lim.max_props_per_kind - 2)] {
            let name = &format!("{pname}/{fam}");
            let n = largest_admitted(&lim, k, lim.max_entities.min(100_000));
            let raw = world(n, k);
            let src = raw.len();

            let (c, m) = measure(|| {
                compile_world_bytes_with_limits(&raw, lim.clone()).expect("admitted world compiles")
            });
            row(name, "compile", n, src, m);

            let (mut s, m) = measure(|| Session::new(c, 7));
            row(name, "session_new", n, src, m);

            let (_o, m) = measure(|| {
                s.step(Event::PlayerAction {
                    action_id: "go".to_owned(),
                    bindings: BTreeMap::from([("e".to_owned(), "e0".to_owned())]),
                })
            });
            row(name, "one_step", n, src, m);
            let (snap0, m) = measure(|| s.export_snapshot_json().unwrap());
            row(name, "export_small", n, snap0.len(), m);

            let mut v: J = serde_json::from_str(&snap0).unwrap();
            let mut props = serde_json::Map::new();
            for i in 0..n {
                props.insert(format!("e{i}"), json!({ "v": "50", "w": "50" }));
            }
            v["props"] = J::Object(props);
            let full = serde_json::to_string(&v).unwrap();
            let mut t = {
                let c2 = compile_world_bytes_with_limits(&raw, lim.clone()).unwrap();
                Session::new(c2, 7)
            };
            let (r, m) = measure(|| t.restore_snapshot_bytes(full.as_bytes()));
            row(
                name,
                if r.is_ok() {
                    "restore_worst_ok"
                } else {
                    "restore_worst_REFUSED"
                },
                n,
                full.len(),
                m,
            );

            let mut bad = full.clone().into_bytes();
            bad.push(b' ');
            let (r2, m) = measure(|| t.restore_snapshot_bytes(&bad));
            assert!(r2.is_err());
            row(name, "restore_rejected_trailing", n, bad.len(), m);

            if fam == "A" {
                let over = world(lim.max_entities + 1, k);
                let (r3, m) =
                    measure(|| compile_world_bytes_with_limits(&over, lim.clone()).is_err());
                assert!(r3);
                row(
                    name,
                    "refuse_entities_cap_plus_1",
                    lim.max_entities + 1,
                    over.len(),
                    m,
                );
            }
            let mut tight = lim.clone();
            tight.max_snapshot_bytes = 4096;
            let (r4, m) = measure(|| compile_world_bytes_with_limits(&raw, tight).is_err());
            assert!(r4);
            row(name, "refuse_closure", n, src, m);

            let mut big = raw.clone();
            big.resize(lim.max_source_bytes + 1, b' ');
            let (r5, m) = measure(|| compile_world_bytes_with_limits(&big, lim.clone()).is_err());
            assert!(r5);
            row(name, "refuse_source_cap_plus_1", n, big.len(), m);
        }
    }
}
