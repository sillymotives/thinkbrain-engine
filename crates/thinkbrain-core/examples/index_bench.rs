// Athenaeum stage 2: observe cost with the relation index (feature athenaeum-instrument).
// Usage: index_bench <world.json> [min_search=1|0]
// Reports, for the default as-if-scanned budget charge and for the experimental work-based charge:
// whether observe succeeds at the default observe budget, its median time, and (optionally) the
// smallest max_predicate_evals_observe under which it succeeds. Analysis only: raises max_entities
// and max_snapshot_bytes in the harness, as every Athenaeum stage 2 example does.
use std::time::Instant;
use thinkbrain_core::{CompiledWorld, Limits, Session, compile_world_bytes_with_limits};

fn fnv(s: &str) -> u64 {
    s.bytes().fold(0xcbf29ce484222325u64, |h, b| {
        (h ^ b as u64).wrapping_mul(0x100000001b3)
    })
}

fn session(w: &CompiledWorld, work: bool) -> Session {
    let mut s = Session::new(w.clone(), 42);
    s.experimental_set_work_based_observe_charge(work);
    s
}

fn median(mut v: Vec<f64>) -> f64 {
    v.sort_by(|a, b| a.partial_cmp(b).unwrap());
    v[v.len() / 2]
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let raw = std::fs::read(&a[1]).unwrap();
    let search = a.get(2).map(|x| x == "1").unwrap_or(true);
    let mut l = Limits::workshop_experimental();
    l.max_entities = 200_000;
    l.max_snapshot_bytes = 64 * 1024 * 1024;
    let w = compile_world_bytes_with_limits(&raw, l.clone()).expect("compile");
    let name = std::path::Path::new(&a[1])
        .file_stem()
        .unwrap()
        .to_string_lossy()
        .to_string();
    let mut cols = vec![name];
    let mut hashes = Vec::new();
    for work in [false, true] {
        let s = session(&w, work);
        let r = s.observe();
        let (ok, h) = match &r {
            Ok(o) => (true, fnv(&serde_json::to_string(o).unwrap())),
            Err(_) => (false, 0),
        };
        hashes.push(h);
        let us = if ok {
            let mut t = Vec::new();
            for _ in 0..100 {
                let i = Instant::now();
                let _ = s.observe();
                t.push(i.elapsed().as_secs_f64() * 1e6);
            }
            format!("{:.1}", median(t))
        } else {
            "-".into()
        };
        let minev = if search {
            let try_at = |v: usize| {
                let mut lim = l.clone();
                lim.max_predicate_evals_observe = v;
                compile_world_bytes_with_limits(&raw, lim)
                    .map(|w| session(&w, work).observe().is_ok())
                    .unwrap_or(false)
            };
            if try_at(8_000_000) {
                let (mut lo, mut hi) = (0usize, 8_000_000usize);
                while lo + 1 < hi {
                    let mid = (lo + hi) / 2;
                    if try_at(mid) { hi = mid } else { lo = mid }
                }
                hi.to_string()
            } else {
                "none".into()
            }
        } else {
            "-".into()
        };
        cols.extend([ok.to_string(), us, minev]);
    }
    cols.push((hashes[0] == hashes[1] || hashes[0] == 0 || hashes[1] == 0).to_string());
    println!("{}", cols.join("\t"));
}
