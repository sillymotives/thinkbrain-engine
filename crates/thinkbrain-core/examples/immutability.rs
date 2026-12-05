// Athenaeum stage 2: how much of a world is never written? (analysis only; feature athenaeum-instrument)
// Usage: immutability <world.json> [consults]
use std::collections::BTreeMap;
use thinkbrain_core::{Event, Limits, Session, compile_world_bytes_with_limits};

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let raw = std::fs::read(&a[1]).unwrap();
    let consults: usize = a.get(2).and_then(|x| x.parse().ok()).unwrap_or(20);
    let mut l = Limits::workshop_experimental();
    l.max_entities = 100_000;
    l.max_snapshot_bytes = 64 * 1024 * 1024; // analysis only: lets the worst-case closure pass at scale
    let w = compile_world_bytes_with_limits(&raw, l).expect("compile");
    let name = std::path::Path::new(&a[1])
        .file_stem()
        .unwrap()
        .to_string_lossy()
        .to_string();
    let mut s = Session::new(w, 42);
    for i in 0..consults {
        let mut b = BTreeMap::new();
        b.insert("concept".to_string(), format!("c{:04}", (i * 7 + 1) % 200));
        let _ = s.step(Event::PlayerAction {
            action_id: "consult".into(),
            bindings: b,
        });
    }
    let dense = s.export_snapshot_json().unwrap().len();
    println!(
        "{name}\t{}\t{}\t{}\t{}\t{}\t{}\t{}",
        s.experimental_dense_slots(),
        s.experimental_possible_deviations(),
        s.experimental_current_deviations(),
        s.experimental_writable_prop_names()
            .into_iter()
            .collect::<Vec<_>>()
            .join(","),
        consults,
        dense,
        s.experimental_sparse_snapshot_bytes()
    );
}
