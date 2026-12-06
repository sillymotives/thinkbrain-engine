// M-11 heap measurement harness (evidence only; NOT part of Core behaviour).
// Usage: m11_heap            (prints TSV; no arguments)
// Exact counting allocator (unsafe, example only; `#![forbid(unsafe_code)]` applies to the core
// crate). For each admission preset it finds the LARGEST valid world of one fixed family that the
// preset admits (bisecting on entity count), then reports, in bytes above the baseline taken just
// before each phase: peak and retained heap for compile, Session::new, export, worst-case
// restore, a rejected restore, and the cost of REFUSING hostile-but-cheap and closure-rejected
// compiles. Peak is the allocator's high-water mark (heap only: not stack, not code, not RSS/PSS).
// Timings are indicative wall-clock only. Nothing here is a device number.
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

/// Run `f`; return (result, peak bytes above entry baseline, retained bytes above baseline after
/// `f` returns, milliseconds).
fn measure<T>(f: impl FnOnce() -> T) -> (T, usize, isize, f64) {
    let base = CUR.load(Relaxed);
    PEAK.store(base, Relaxed);
    let t = Instant::now();
    let r = f();
    let ms = t.elapsed().as_secs_f64() * 1000.0;
    let peak = PEAK.load(Relaxed).saturating_sub(base);
    let kept = CUR.load(Relaxed) as isize - base as isize;
    (r, peak, kept, ms)
}

/// One fixed family: `n` entities of kind N, each overriding six immutable text slots, with two
/// writable int slots written by the single action. Valid at every size the presets admit.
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

/// Largest `n` in `1..=hi` the preset admits (admission is monotone in n for this family).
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

fn row(preset: &str, phase: &str, n: usize, src: usize, peak: usize, kept: isize, ms: f64) {
    println!("{preset}\t{phase}\t{n}\t{src}\t{peak}\t{kept}\t{ms:.2}");
}

/// Family C: writable-heavy. `w` writable text slots per entity (all set by one action), so the
/// save-size closure, not admission, decides how many entities fit, and a snapshot can approach
/// the 2 MiB cap.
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
    let (r, peak, kept, ms) = measure(|| s.restore_snapshot_bytes(full.as_bytes()));
    let phase = if r.is_ok() {
        "restore_worst_ok"
    } else {
        "restore_worst_REFUSED"
    };
    if let Err(e) = &r {
        eprintln!("{name}: {e}");
    }
    row(name, phase, n, full.len(), peak, kept, ms);
    let (exp, peak, kept, ms) = measure(|| s.export_snapshot_json().unwrap());
    row(name, "export_worst", n, exp.len(), peak, kept, ms);
    let mut bad = full.into_bytes();
    bad.push(b' ');
    let (r2, peak, kept, ms) = measure(|| s.restore_snapshot_bytes(&bad));
    assert!(r2.is_err());
    row(
        name,
        "restore_rejected_trailing",
        n,
        bad.len(),
        peak,
        kept,
        ms,
    );
}

/// Family E: dense predicates. `acts` actions, each guarded by one `and` of `p` flat `prop_eq`
/// terms (never true at runtime, always compiled). Presses the byte and node ceilings with
/// expression-tree content instead of entity records.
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
        eprintln!("{name}: even one predicate per action is refused");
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
    let (c, peak, kept, ms) = measure(|| {
        compile_world_bytes_with_limits(&raw, lim.clone()).expect("admitted world compiles")
    });
    row(name, "compile", acts * lo, raw.len(), peak, kept, ms);
    let (_s, peak, kept, ms) = measure(|| Session::new(c, 7));
    row(name, "session_new", acts * lo, raw.len(), peak, kept, ms);
    // one past the largest admitted: which ceiling refused it, and at what cost
    let over = world_e(acts, lo + 1);
    let (r, peak, kept, ms) = measure(|| compile_world_bytes_with_limits(&over, lim.clone()));
    if let Err(e) = &r {
        eprintln!(
            "{name}: p={} refused: {}",
            lo + 1,
            e.diagnostics
                .first()
                .map(|d| d.message.as_str())
                .unwrap_or("?")
        );
    }
    row(
        name,
        "refuse_one_past",
        acts * (lo + 1),
        over.len(),
        peak,
        kept,
        ms,
    );
}

fn main() {
    println!("preset\tphase\tentities\tsource_bytes\tpeak_heap_B\tretained_B\tms_indicative");
    let presets: Vec<(&str, Limits)> = vec![
        ("conservative", Limits::conservative()),
        ("expanded", Limits::expanded()),
        ("open_horizon", Limits::workshop_open_horizon()),
    ];
    for (pname, lim) in presets {
        main_e(pname, &lim);
        main_c(pname, &lim, false);
        main_c(pname, &lim, true);
        for (fam, k) in [("A", 6usize), ("B", lim.max_props_per_kind - 2)] {
            let name = &format!("{pname}/{fam}");
            let n = largest_admitted(&lim, k, lim.max_entities.min(100_000));
            let raw = world(n, k);
            let src = raw.len();

            // 1. compile (valid, at the preset's largest size for this family)
            let (c, peak, kept, ms) = measure(|| {
                compile_world_bytes_with_limits(&raw, lim.clone()).expect("admitted world compiles")
            });
            row(name, "compile", n, src, peak, kept, ms);

            // 2. session construction
            let (mut s, peak, kept, ms) = measure(|| Session::new(c, 7));
            row(name, "session_new", n, src, peak, kept, ms);

            // 3. one action + export of a fresh-ish snapshot
            let (_o, peak, kept, ms) = measure(|| {
                s.step(Event::PlayerAction {
                    action_id: "go".to_owned(),
                    bindings: BTreeMap::from([("e".to_owned(), "e0".to_owned())]),
                })
            });
            row(name, "one_step", n, src, peak, kept, ms);
            let (snap0, peak, kept, ms) = measure(|| s.export_snapshot_json().unwrap());
            row(name, "export_small", n, snap0.len(), peak, kept, ms);

            // 4. worst-case restore: every entity deviates in both writable slots (the most the
            //    closure admits for this world), canonical bytes built from the exporter's own header.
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
            let (r, peak, kept, ms) = measure(|| t.restore_snapshot_bytes(full.as_bytes()));
            row(
                name,
                if r.is_ok() {
                    "restore_worst_ok"
                } else {
                    "restore_worst_REFUSED"
                },
                n,
                full.len(),
                peak,
                kept,
                ms,
            );
            if let Err(e) = &r {
                eprintln!("{name}: worst-case restore refused: {e}");
            }

            // 5. rejected restore: same bytes with one trailing space (non-canonical, found last)
            let mut bad = full.clone().into_bytes();
            bad.push(b' ');
            let (r2, peak, kept, ms) = measure(|| t.restore_snapshot_bytes(&bad));
            assert!(r2.is_err());
            row(
                name,
                "restore_rejected_trailing",
                n,
                bad.len(),
                peak,
                kept,
                ms,
            );

            // 6. refusal costs. (a) over the entity cap by one (cheap structural refusal)
            let over = if fam == "A" {
                world(lim.max_entities + 1, k)
            } else {
                Vec::new()
            };
            if fam == "A" {
                let (r3, peak, kept, ms) =
                    measure(|| compile_world_bytes_with_limits(&over, lim.clone()).is_err());
                assert!(r3);
                row(
                    name,
                    "refuse_entities_cap_plus_1",
                    lim.max_entities + 1,
                    over.len(),
                    peak,
                    kept,
                    ms,
                );
            }
            // (b) the largest admitted world, refused by the snapshot closure (tiny save cap)
            let mut tight = lim.clone();
            tight.max_snapshot_bytes = 4096;
            let (r4, peak, kept, ms) =
                measure(|| compile_world_bytes_with_limits(&raw, tight).is_err());
            assert!(r4);
            row(name, "refuse_closure", n, src, peak, kept, ms);
            // (c) source one byte over the cap: refused before parsing
            let mut big = raw.clone();
            big.resize(lim.max_source_bytes + 1, b' ');
            let (r5, peak, kept, ms) =
                measure(|| compile_world_bytes_with_limits(&big, lim.clone()).is_err());
            assert!(r5);
            row(
                name,
                "refuse_source_cap_plus_1",
                n,
                big.len(),
                peak,
                kept,
                ms,
            );
        }
    }
}
