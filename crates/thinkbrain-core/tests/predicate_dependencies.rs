//! Predicate dependency validation must not depend on native stack depth (ADR-003 / Ballast).

use serde_json::{Value as J, json};
use std::path::PathBuf;
use thinkbrain_core::{DiagnosticCode, Limits, compile_world_bytes_with_limits};

fn base() -> J {
    let mut p = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    p.push("../../fixtures/scenarios/locked_door.json");
    let mut d: J = serde_json::from_slice(&std::fs::read(p).unwrap()).unwrap();
    assert!(
        d.get("predicates")
            .is_none_or(|p| p.as_object().unwrap().is_empty())
    );
    d["predicates"] = json!({});
    d
}

fn call(name: &str) -> J {
    json!({ "expr": { "op": "call_pred", "name": name } })
}

fn compile(d: &J) -> Result<(), thinkbrain_core::CompileError> {
    // Workshop admission: the chains below need more than the conservative 20,000 nodes.
    compile_world_bytes_with_limits(
        &serde_json::to_vec(d).unwrap(),
        Limits::workshop_experimental(),
    )
    .map(|_| ())
}

/// Run on a deliberately small native stack: a recursive traversal of a long chain would overflow
/// it, an iterative one does not. (Debug frames are far larger than 256 B, so 256 KiB is tight.)
fn on_small_stack<T: Send + 'static>(f: impl FnOnce() -> T + Send + 'static) -> T {
    // wasm32-wasip1 has no threads (`std::thread::spawn` returns `Unsupported`), so there the
    // closure runs directly. That is a harness limitation, not an engine failure: the traversal is
    // iterative on every target, and the small-stack proof stays native-only.
    #[cfg(target_os = "wasi")]
    {
        f()
    }
    #[cfg(not(target_os = "wasi"))]
    std::thread::Builder::new()
        .stack_size(256 * 1024)
        .spawn(f)
        .unwrap()
        .join()
        .expect("must not overflow or panic")
}

const CHAIN: usize = 20_000;

fn chain(len: usize, close_cycle: bool) -> J {
    let mut d = base();
    let preds = d["predicates"].as_object_mut().unwrap();
    for i in 0..len {
        let name = format!("p{i:05}");
        if i + 1 < len {
            preds.insert(name, call(&format!("p{:05}", i + 1)));
        } else if close_cycle {
            preds.insert(name, call("p00000"));
        } else {
            preds.insert(name, json!({ "expr": { "op": "true" } }));
        }
    }
    d
}

#[test]
fn a_very_long_acyclic_chain_compiles_on_a_small_stack() {
    let d = chain(CHAIN, false);
    on_small_stack(move || compile(&d)).expect("a long acyclic chain is valid");
}

#[test]
fn a_cycle_at_the_end_of_a_very_long_chain_is_reported_once_on_a_small_stack() {
    let d = chain(CHAIN, true);
    let err = on_small_stack(move || compile(&d)).unwrap_err();
    let circ: Vec<_> = err
        .diagnostics
        .iter()
        .filter(|x| x.code == DiagnosticCode::CircularPredicate)
        .collect();
    assert_eq!(circ.len(), 1, "{circ:?}");
    assert_eq!(circ[0].path, "$.predicates.p00000");
    assert_eq!(
        circ[0].message,
        r#"circular predicate dependency involving "p00000""#
    );
}

#[test]
fn self_reference_and_two_cycle_are_reported() {
    let mut d = base();
    d["predicates"] = json!({ "loop_a": call("loop_a") });
    let err = compile(&d).unwrap_err();
    assert!(err.diagnostics.iter().any(|x| x.code == DiagnosticCode::CircularPredicate && x.path == "$.predicates.loop_a"));

    let mut d = base();
    d["predicates"] = json!({ "a": call("b"), "b": call("a") });
    let err = compile(&d).unwrap_err();
    let circ: Vec<_> = err
        .diagnostics
        .iter()
        .filter(|x| x.code == DiagnosticCode::CircularPredicate)
        .collect();
    assert_eq!(circ.len(), 1);
    assert_eq!(circ[0].path, "$.predicates.a");
}

#[test]
fn ordinary_shared_dependencies_are_not_cycles() {
    let mut d = base();
    d["predicates"] = json!({
        "top": { "expr": { "op": "and", "items": [
            { "op": "call_pred", "name": "left" },
            { "op": "call_pred", "name": "right" },
        ]}},
        "left": call("shared"),
        "right": call("shared"),
        "shared": call("leaf"),
        "leaf": { "expr": { "op": "true" } },
    });
    compile(&d).expect("a diamond is not a cycle");
}

#[test]
fn deep_chain_with_wide_fan_in_is_linear_and_valid() {
    // Every predicate also calls the final leaf: many edges onto one node, still acyclic.
    let mut d = chain(2_000, false);
    let preds = d["predicates"].as_object_mut().unwrap();
    for i in 0..1_999 {
        let name = format!("p{i:05}");
        preds[&name] = json!({ "expr": { "op": "and", "items": [
            { "op": "call_pred", "name": format!("p{:05}", i + 1) },
            { "op": "call_pred", "name": "p01999" },
        ]}});
    }
    on_small_stack(move || compile(&d)).expect("valid");
}
