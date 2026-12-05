// Shared-rules prototype measurement harness (NOT part of Core).
// Usage: rules_bench <world.json>   -- compile time, step/observe timing, snapshot size.
use std::time::Instant;
use thinkbrain_core::{Event, Limits, Session, compile_world_bytes_with_limits};

fn capacity() -> Limits {
    let mut l = Limits::workshop_experimental();
    l.max_kinds = 128;
    l.max_props_per_kind = 128;
    l.max_entities = 16_384;
    l.max_relations = 256;
    l.max_actions = 1_024;
    l.max_triggers = 512;
    l.max_views = 64;
    l.max_endings = 128;
    l.max_blocks = 1_024;
    l.max_predicate_evals_step *= 16;
    l.max_effect_steps *= 16;
    l.max_predicate_evals_observe *= 16;
    l.max_snapshot_bytes = 64 * 1024 * 1024;
    l.max_snapshot_nodes = 4 * 1024 * 1024;
    l
}

fn main() {
    let raw = std::fs::read(std::env::args().nth(1).unwrap()).unwrap();
    let t = Instant::now();
    let w = compile_world_bytes_with_limits(&raw, capacity()).expect("compiles");
    let compile_us = t.elapsed().as_micros();
    let (mut step_ns, mut steps, mut obs_ns, mut obs_n, mut snap_max) =
        (0u128, 0u64, 0u128, 0u64, 0usize);
    for seed in 1..=200u64 {
        let mut s = Session::new(w.clone(), seed);
        for i in 0..40u64 {
            let t = Instant::now();
            let o = s.observe();
            obs_ns += t.elapsed().as_nanos();
            obs_n += 1;
            let Ok(o) = o else { break };
            if o.affordances.is_empty() {
                break;
            }
            let f = &o.affordances[((seed + i) as usize * 7) % o.affordances.len()];
            let ev = Event::PlayerAction {
                action_id: f.action_id.clone(),
                bindings: f.bindings.clone(),
            };
            let t = Instant::now();
            let _ = s.step(ev);
            step_ns += t.elapsed().as_nanos();
            steps += 1;
        }
        snap_max = snap_max.max(s.export_snapshot_json().unwrap().len());
    }
    println!(
        "compile_us={compile_us} steps={steps} mean_step_us={:.1} mean_observe_us={:.1} max_snapshot_bytes={snap_max}",
        step_ns as f64 / steps as f64 / 1000.0,
        obs_ns as f64 / obs_n as f64 / 1000.0
    );
}
