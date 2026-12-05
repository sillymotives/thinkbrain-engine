// Athenaeum stage 2: deterministic differential trace (evidence harness; NOT part of Core).
// Usage: trace <world.json> <seed> <steps> [name=value ...]  (observe/entity limits only)
// Two builds are equivalent on a world iff the sha256 of this output matches.
#[path = "../tests/support/trace_driver.rs"]
mod driver;

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let raw = std::fs::read(&a[1]).unwrap();
    let seed: u64 = a[2].parse().unwrap();
    let steps: usize = a[3].parse().unwrap();
    let ov: Vec<(String, usize)> = a
        .iter()
        .skip(4)
        .map(|kv| {
            let (k, v) = kv.split_once('=').expect("override must be name=value");
            (k.to_string(), v.parse().unwrap())
        })
        .collect();
    print!("{}", driver::run_trace(&raw, seed, steps, &ov));
}
