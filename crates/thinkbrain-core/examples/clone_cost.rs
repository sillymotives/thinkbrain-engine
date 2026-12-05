// Athenaeum stage 2: share of a step spent in the whole-state transaction clone and the old-state drop.
// Build: cargo build --release --features athenaeum-instrument --example clone_cost -p thinkbrain-core
// Usage: clone_cost <world.json> [reps]   (conservative profile with max_entities raised; harness only)
use std::collections::BTreeMap;
use std::time::Instant;
use thinkbrain_core::{
    Event, Limits, Session, StepOutcome, compile_world_bytes_with_limits, instrument,
};

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let raw = std::fs::read(&a[1]).unwrap();
    let reps: usize = a.get(2).and_then(|x| x.parse().ok()).unwrap_or(2000);
    let mut l = Limits::workshop_experimental();
    l.max_entities = 100_000;
    l.max_snapshot_bytes = 256 * 1024 * 1024; // analysis only (cast worlds exceed the 2 MiB closure)
    let w = compile_world_bytes_with_limits(&raw, l).expect("compile");
    let name = std::path::Path::new(&a[1])
        .file_stem()
        .unwrap()
        .to_string_lossy()
        .to_string();
    let mut s = Session::new(w, 42);
    let mut tot_ns = 0u128;
    let _ = instrument::take();
    for i in 0..reps {
        let mut b = BTreeMap::new();
        b.insert("concept".to_string(), format!("c{:04}", (i * 7 + 1) % 200));
        let ev = Event::PlayerAction {
            action_id: "consult".into(),
            bindings: b,
        };
        let t = Instant::now();
        let o = s.step(ev);
        tot_ns += t.elapsed().as_nanos();
        assert!(matches!(o, StepOutcome::Committed { .. }));
    }
    let (clone_ns, drop_ns) = instrument::take();
    let n = reps as f64;
    println!(
        "{name}\t{:.2}\t{:.2}\t{:.2}\t{:.1}%",
        tot_ns as f64 / n / 1e3,
        clone_ns as f64 / n / 1e3,
        drop_ns as f64 / n / 1e3,
        100.0 * (clone_ns + drop_ns) as f64 / tot_ns as f64
    );
}
