// Shared-rules prototype evidence harness (NOT part of Core).
// Usage: rules_trace <world.json> <seed> <steps>
// Runs the deterministic differential trace under explicit capacity-class limits so that the
// exp-0 original and its exp-1 shared-block transform execute under identical execution budgets.
#[path = "../tests/support/trace_driver.rs"]
mod driver;
use thinkbrain_core::Limits;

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
    let a: Vec<String> = std::env::args().collect();
    let raw = std::fs::read(&a[1]).unwrap();
    let seed: u64 = a[2].parse().unwrap();
    let steps: usize = a[3].parse().unwrap();
    print!(
        "{}",
        driver::run_trace_with(&raw, seed, steps, &[], capacity())
    );
}
