// Scratch harness (NOT part of Core): minimal value of each Limits field at which a world still compiles.
use thinkbrain_core::{Limits, compile_world_bytes_with_limits};
macro_rules! fields { ($($f:ident),*) => { &[$((stringify!($f), |l: &mut Limits, v: usize| l.$f = v, |l: &Limits| l.$f)),*] } }
fn main() {
    let raw = std::fs::read(std::env::args().nth(1).unwrap()).unwrap();
    let base = Limits::default();
    assert!(
        compile_world_bytes_with_limits(&raw, base.clone()).is_ok(),
        "does not compile at conservative"
    );
    let table: &[(&str, fn(&mut Limits, usize), fn(&Limits) -> usize)] = fields!(
        max_source_bytes,
        max_json_depth,
        max_json_nodes,
        max_kinds,
        max_props_per_kind,
        max_entities,
        max_relations,
        max_mutable_edges,
        max_actions,
        max_triggers,
        max_views,
        max_endings,
        max_blocks,
        max_effect_depth,
        max_predicate_depth,
        max_predicate_evals_step,
        max_effect_steps,
        max_rng_samples_step,
        max_media_cues_step,
        max_narrative_bytes,
        max_predicate_evals_observe,
        max_candidates_per_action,
        max_affordances_total,
        max_observe_bytes,
        max_snapshot_bytes,
        max_snapshot_nodes
    );
    println!("field\tcurrent\tmin_to_compile\tutilisation");
    for (name, set, get) in table {
        let cur = get(&base);
        let ok = |v: usize| {
            let mut l = base.clone();
            set(&mut l, v);
            compile_world_bytes_with_limits(&raw, l).is_ok()
        };
        if ok(0) {
            println!("{name}\t{cur}\t0 (not bound at compile)\t-");
            continue;
        }
        let (mut lo, mut hi) = (0usize, cur); // lo fails, hi passes
        while hi - lo > 1 {
            let mid = lo + (hi - lo) / 2;
            if ok(mid) { hi = mid } else { lo = mid }
        }
        println!(
            "{name}\t{cur}\t{hi}\t{:.1}%",
            hi as f64 * 100.0 / cur as f64
        );
    }
}
