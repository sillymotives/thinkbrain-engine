// Scratch N-tier harness (NOT part of Core). Usage: secret_n <core-world.json>
// Heap via counting allocator (heap only; not RSS/PSS/WASM). Budget minima via transcript equality over seeded random walks.
use std::alloc::{GlobalAlloc, Layout, System};
use std::collections::BTreeSet;
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use std::time::Instant;
use thinkbrain_core::{Event, Limits, Session, StepOutcome, compile_world_bytes_with_limits};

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
fn measure<T>(f: impl FnOnce() -> T) -> (T, usize, isize, f64) {
    let base = CUR.load(Relaxed);
    PEAK.store(base, Relaxed);
    let t = Instant::now();
    let r = f();
    (
        r,
        PEAK.load(Relaxed).saturating_sub(base),
        CUR.load(Relaxed) as isize - base as isize,
        t.elapsed().as_secs_f64() * 1000.0,
    )
}
fn fnv(h: &mut u64, s: &str) {
    for b in s.bytes() {
        *h ^= b as u64;
        *h = h.wrapping_mul(0x100000001b3);
    }
}
struct Stats {
    over_by: std::collections::BTreeMap<String, u32>,
    steps: u64,
    committed: u64,
    refused: u64,
    over: u64,
    obs_err: u64,
    max_aff: usize,
    max_obs_json: usize,
    max_narr: usize,
    max_snap: usize,
    max_snap_seed: u64,
    actions: BTreeSet<String>,
    endings: BTreeSet<String>,
    hash: u64,
}
type Univ = Vec<(String, std::collections::BTreeMap<String, String>)>;
fn walks(w: &thinkbrain_core::CompiledWorld, univ: &Univ, seeds: u64, len: u64) -> Stats {
    let mut used: std::collections::BTreeMap<String, u32> = Default::default();
    let mut st = Stats {
        over_by: Default::default(),
        steps: 0,
        committed: 0,
        refused: 0,
        over: 0,
        obs_err: 0,
        max_aff: 0,
        max_obs_json: 0,
        max_narr: 0,
        max_snap: 0,
        max_snap_seed: 0,
        actions: BTreeSet::new(),
        endings: BTreeSet::new(),
        hash: 0xcbf29ce484222325,
    };
    for seed in 1..=seeds {
        let mut s = Session::new(w.clone(), seed);
        let mut rng = seed.wrapping_mul(0x9E3779B97F4A7C15) | 1;
        for _ in 0..len {
            let o = match s.observe() {
                Ok(o) => o,
                Err(e) => {
                    st.obs_err += 1;
                    fnv(&mut st.hash, &format!("OBSERR{e:?}"));
                    break;
                }
            };
            fnv(
                &mut st.hash,
                &format!(
                    "{:?}",
                    o.affordances
                        .iter()
                        .map(|a| (&a.action_id, &a.bindings))
                        .collect::<Vec<_>>()
                ),
            );
            st.max_aff = st.max_aff.max(o.affordances.len());
            st.max_obs_json = st
                .max_obs_json
                .max(serde_json::to_string(&o).map(|x| x.len()).unwrap_or(0));
            if o.ended.is_some() {
                st.endings.insert(o.ended.clone().unwrap());
                break;
            }
            if o.affordances.is_empty() {
                break;
            }
            rng ^= rng << 13;
            rng ^= rng >> 7;
            rng ^= rng << 17;
            let key =
                |id: &str, b: &std::collections::BTreeMap<String, String>| format!("{id}{b:?}");
            let use_univ = !univ.is_empty() && (rng >> 33) % 2 == 0;
            let pool: Vec<(String, std::collections::BTreeMap<String, String>)> = if use_univ {
                univ.clone()
            } else {
                o.affordances
                    .iter()
                    .map(|a| (a.action_id.clone(), a.bindings.clone()))
                    .collect()
            };
            let minc = pool
                .iter()
                .map(|(i, b)| *used.get(&key(i, b)).unwrap_or(&0))
                .min()
                .unwrap();
            let cands: Vec<_> = pool
                .iter()
                .filter(|(i, b)| *used.get(&key(i, b)).unwrap_or(&0) == minc)
                .collect();
            let (aid, abind) = cands[(rng as usize) % cands.len()].clone();
            *used.entry(key(&aid, &abind)).or_insert(0) += 1;
            st.actions.insert(aid.clone());
            let out = s.step(Event::PlayerAction {
                action_id: aid.clone(),
                bindings: abind.clone(),
            });
            st.steps += 1;
            fnv(&mut st.hash, &format!("{out:?}"));
            match &out {
                StepOutcome::Committed { narrative, .. } => {
                    st.committed += 1;
                    st.max_narr = st.max_narr.max(narrative.iter().map(|n| n.len()).sum());
                }
                StepOutcome::Refused(_) => st.refused += 1,
                StepOutcome::BudgetExceeded { .. } => {
                    st.over += 1;
                    *st.over_by.entry(aid.clone()).or_insert(0) += 1;
                    break;
                }
            }
        }
        let n = s.export_snapshot_json().map(|x| x.len()).unwrap_or(0);
        if n > st.max_snap {
            st.max_snap = n;
            st.max_snap_seed = seed;
        }
    }
    st
}
macro_rules! rt { ($($f:ident),*) => { &[$((stringify!($f), (|l: &mut Limits, v: usize| l.$f = v) as fn(&mut Limits, usize), (|l: &Limits| l.$f) as fn(&Limits) -> usize)),*] } }
fn main() {
    let raw = std::fs::read(std::env::args().nth(1).unwrap()).unwrap();
    let (seeds, len) = (
        std::env::var("SEEDS")
            .ok()
            .and_then(|x| x.parse().ok())
            .unwrap_or(150u64),
        std::env::var("LEN")
            .ok()
            .and_then(|x| x.parse().ok())
            .unwrap_or(300u64),
    );
    println!("raw_bytes={} seeds={seeds} len={len}", raw.len());
    let (w, p, k, ms) =
        measure(|| compile_world_bytes_with_limits(&raw, Limits::default()).expect("compiles"));
    println!(
        "compile\tpeak={p}\tretained={k}\tms={ms:.1}\tpeak_x_raw={:.1}\tretained_x_raw={:.1}",
        p as f64 / raw.len() as f64,
        k as f64 / raw.len() as f64
    );
    let (_s, p, k, ms) = measure(|| Session::new(w.clone(), 1));
    println!("session_new(+clone)\tpeak={p}\tretained={k}\tms={ms:.2}");
    let univ: Univ = match std::env::args().nth(2) {
        Some(p) => {
            let j: serde_json::Value = serde_json::from_slice(&std::fs::read(p).unwrap()).unwrap();
            let mut u: Univ = Vec::new();
            for r in j["routes"].as_array().unwrap() {
                let e = (
                    r["action_id"].as_str().unwrap().to_string(),
                    r["bindings"]
                        .as_object()
                        .map(|m| {
                            m.iter()
                                .map(|(k, v)| (k.clone(), v.as_str().unwrap().to_string()))
                                .collect()
                        })
                        .unwrap_or_default(),
                );
                if !u.contains(&e) {
                    u.push(e)
                }
            }
            u
        }
        None => Vec::new(),
    };
    println!("command_universe={}", univ.len());
    if let Ok(v) = std::env::var("ATTR") {
        let mut l = Limits::default();
        l.max_predicate_evals_step = v.parse().unwrap();
        let w2 = compile_world_bytes_with_limits(&raw, l).unwrap();
        let st = walks(&w2, &univ, seeds, len);
        println!(
            "ATTR step_pred_budget={v}: over={} by_action={:?}",
            st.over, st.over_by
        );
        return;
    }
    let st = walks(&w, &univ, seeds, len);
    println!(
        "walks\tsteps={} committed={} refused={} budget_exceeded={} observe_errors={} distinct_actions={}/{} endings_reached={:?}",
        st.steps,
        st.committed,
        st.refused,
        st.over,
        st.obs_err,
        st.actions.len(),
        w.action_count(),
        st.endings
    );
    println!(
        "walk_maxima\taffordances={} observe_json_bytes={} step_narrative_bytes={} snapshot_bytes={} (seed {})",
        st.max_aff, st.max_obs_json, st.max_narr, st.max_snap, st.max_snap_seed
    );
    // restore the largest snapshot
    let mut s = Session::new(w.clone(), st.max_snap_seed);
    let mut rng = st.max_snap_seed.wrapping_mul(0x9E3779B97F4A7C15) | 1;
    for _ in 0..len {
        let Ok(o) = s.observe() else { break };
        if o.ended.is_some() || o.affordances.is_empty() {
            break;
        }
        rng ^= rng << 13;
        rng ^= rng >> 7;
        rng ^= rng << 17;
        let a = &o.affordances[(rng as usize) % o.affordances.len()];
        if let StepOutcome::BudgetExceeded { .. } = s.step(Event::PlayerAction {
            action_id: a.action_id.clone(),
            bindings: a.bindings.clone(),
        }) {
            break;
        }
    }
    let snap = s.export_snapshot_json().unwrap();
    let mut t = Session::new(w.clone(), 99);
    let (r, p, k, ms) = measure(|| t.restore_snapshot_bytes(snap.as_bytes()));
    println!(
        "restore_largest_walk_snapshot\tbytes={}\tok={}\tpeak={p}\tretained={k}\tms={ms:.2}",
        snap.len(),
        r.is_ok()
    );
    // minimal runtime budgets that leave the transcript unchanged
    let base = Limits::default();
    let base_hash = st.hash;
    let table: &[(&str, fn(&mut Limits, usize), fn(&Limits) -> usize)] = rt!(
        max_predicate_evals_step,
        max_effect_steps,
        max_rng_samples_step,
        max_media_cues_step,
        max_narrative_bytes,
        max_predicate_evals_observe,
        max_candidates_per_action,
        max_affordances_total,
        max_observe_bytes
    );
    println!("budget\tcurrent\tmin_unchanged_transcript\tutilisation");
    for (name, set, get) in table {
        let cur = get(&base);
        let same = |v: usize| {
            let mut l = base.clone();
            set(&mut l, v);
            let w2 = compile_world_bytes_with_limits(&raw, l).unwrap();
            walks(&w2, &univ, seeds, len).hash == base_hash
        };
        if same(0) {
            println!("{name}\t{cur}\t0 (never used)\t-");
            continue;
        }
        let (mut lo, mut hi) = (0usize, cur);
        while hi - lo > 1 {
            let mid = lo + (hi - lo) / 2;
            if same(mid) { hi = mid } else { lo = mid }
        }
        println!(
            "{name}\t{cur}\t{hi}\t{:.1}%",
            hi as f64 * 100.0 / cur as f64
        );
    }
}
