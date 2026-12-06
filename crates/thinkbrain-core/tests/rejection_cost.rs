//! GEM-022 M-03: a world the snapshot closure refuses must be refused *before* the compiler builds
//! the canonical document and hashes it. The observable is allocation: a closure-rejected compile
//! must allocate clearly less in total than the same world accepted, because the rejected path
//! never serialises the world (the canonical bytes are about as large as the source).
//!
//! The counting allocator is test-only (the core crate itself is `forbid(unsafe_code)`). One test
//! function only: the counters are process-global, so nothing else may allocate concurrently.
use serde_json::{Value as J, json};
use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use thinkbrain_core::{Limits, compile_world_bytes_with_limits};

struct Counting;
static TOTAL: AtomicUsize = AtomicUsize::new(0);
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        TOTAL.fetch_add(l.size(), Relaxed);
        unsafe { System.alloc(l) }
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        unsafe { System.dealloc(p, l) }
    }
    unsafe fn realloc(&self, p: *mut u8, l: Layout, n: usize) -> *mut u8 {
        if n > l.size() {
            TOTAL.fetch_add(n - l.size(), Relaxed);
        }
        unsafe { System.realloc(p, l, n) }
    }
}
#[global_allocator]
static A: Counting = Counting;

/// `n` entities, six immutable text slots and one writable int slot each.
fn world(n: usize) -> J {
    let mut props = serde_json::Map::new();
    props.insert(
        "w".into(),
        json!({ "type": "int", "default": 0, "min": 0, "max": 9,
                "overflow_policy": "clamp", "underflow_policy": "clamp" }),
    );
    for i in 0..6 {
        props.insert(
            format!("t{i}"),
            json!({ "type": "text", "max_bytes": 24, "default": "some default text" }),
        );
    }
    let entities: Vec<J> = (0..n)
        .map(|i| json!({ "id": format!("c{i}"), "kind": "Concept" }))
        .collect();
    json!({
        "schema_version": "thinkbrain-core-exp-1", "world_id": "rejection_cost",
        "kinds": { "Concept": { "properties": props } },
        "relations": {}, "entities": entities, "initial_relations": [],
        "actions": [ { "id": "bump", "category": "t", "label": "Bump",
            "params": { "c": { "kind": "Concept" } },
            "allow_when": { "op": "true" }, "discover_when": { "op": "true" },
            "rules": [ { "effects": [
                { "op": "adjust_int", "entity": "$c", "prop": "w", "delta": 1 } ] } ] } ],
        "triggers": [], "views": [], "endings": []
    })
}

fn wide(max_snapshot_bytes: usize) -> Limits {
    Limits {
        max_entities: 100_000,
        max_source_bytes: 64 * 1024 * 1024,
        max_json_nodes: 5_000_000,
        max_snapshot_bytes,
        ..Limits::default()
    }
}

/// Total bytes requested from the allocator while compiling (cumulative, not peak).
fn allocated_by_compile(raw: &[u8], limits: Limits) -> (usize, bool) {
    let before = TOTAL.load(Relaxed);
    let ok = compile_world_bytes_with_limits(raw, limits).is_ok();
    (TOTAL.load(Relaxed) - before, ok)
}

#[test]
fn a_closure_rejected_world_is_never_serialised_or_hashed() {
    let raw = world(3000).to_string().into_bytes();
    // Warm anything lazily initialised so it is not charged to one side.
    let _ = allocated_by_compile(&raw, wide(2 * 1024 * 1024));

    let (accepted, ok) = allocated_by_compile(&raw, wide(2 * 1024 * 1024));
    assert!(ok, "the world must compile under the default snapshot cap");
    let (rejected, ok) = allocated_by_compile(&raw, wide(4096));
    assert!(!ok, "a 4 KiB snapshot cap must refuse 3,000 writable slots");

    // The accepted path additionally builds the canonical bytes (a Vec that grows by doubling, so
    // at least the document's size) and hashes them. Require a gap of half the source size: far
    // above noise, and impossible if the rejected path still serialises.
    let gap = accepted.saturating_sub(rejected);
    eprintln!(
        "alloc total: rejected {rejected} B, accepted {accepted} B, gap {gap} B, source {} B",
        raw.len()
    );
    assert!(
        gap >= raw.len() / 2,
        "rejected compile allocated {rejected} B, accepted {accepted} B (gap {gap} B); \
         the closure check must run before canonical serialisation (source {} B)",
        raw.len()
    );
}
