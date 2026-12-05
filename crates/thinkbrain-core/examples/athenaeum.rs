// Athenaeum stage-1 measurement harness (evidence only; NOT part of Core behaviour).
// Usage: athenaeum <world.json> <conservative|workshop-experimental> [max_entities=<n>] [max_snapshot_bytes=<n>]
// The optional third argument raises ONLY the max_entities admission cap, inside this harness, to
// let the experiment scale past the conservative 256-entity wall. No execution budget is changed,
// and no Core code is changed. The harness uses an exact counting allocator (unsafe, example only;
// `#![forbid(unsafe_code)]` applies to the core crate). "Work" is measured by the engine's own metering: the smallest value of a
// budget limit under which the interaction still succeeds (binary search), so the numbers are
// exact and platform independent. Timing columns are indicative only.
use std::alloc::{GlobalAlloc, Layout, System};
use std::collections::BTreeMap;
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use std::time::Instant;
use thinkbrain_core::{
    CompiledWorld, Event, Limits, Session, StepOutcome, compile_world_bytes_with_limits,
};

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

fn fnv(s: &str) -> u64 {
    let mut h: u64 = 0xcbf29ce484222325;
    for b in s.bytes() {
        h ^= b as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    h
}

fn select(name: &str) -> Limits {
    match name {
        "conservative" => Limits::conservative(),
        "workshop-experimental" => Limits::workshop_experimental(),
        "capacity-experimental" => Limits::capacity_experimental(),
        other => {
            eprintln!("unsupported profile {other:?}");
            std::process::exit(2)
        }
    }
}

fn search(
    raw: &[u8],
    base: &Limits,
    set: fn(&mut Limits, usize),
    ok: &dyn Fn(&CompiledWorld) -> bool,
    hi: usize,
) -> Option<usize> {
    let try_at = |v: usize| -> bool {
        let mut l = base.clone();
        set(&mut l, v);
        match compile_world_bytes_with_limits(raw, l) {
            Ok(w) => ok(&w),
            Err(_) => false,
        }
    };
    if !try_at(hi) {
        return None;
    }
    let (mut lo, mut hi) = (0usize, hi);
    while lo + 1 < hi {
        let mid = (lo + hi) / 2;
        if try_at(mid) { hi = mid } else { lo = mid }
    }
    Some(hi)
}

fn median(mut v: Vec<f64>) -> f64 {
    v.sort_by(|a, b| a.partial_cmp(b).unwrap());
    v[v.len() / 2]
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    if a.len() < 3 {
        eprintln!("usage: athenaeum <world.json> <conservative|workshop-experimental>");
        std::process::exit(2)
    }
    let raw = std::fs::read(&a[1]).unwrap();
    let mut base = select(&a[2]);
    for v in a.iter().skip(3) {
        if let Some(n) = v
            .strip_prefix("max_entities=")
            .and_then(|x| x.parse::<usize>().ok())
        {
            base.max_entities = n;
        } else if let Some(n) = v
            .strip_prefix("max_snapshot_bytes=")
            .and_then(|x| x.parse::<usize>().ok())
        {
            // ANALYSIS ONLY: a persistence parameter, which is part of the execution-profile identity.
            base.max_snapshot_bytes = n;
        } else {
            eprintln!("unsupported override {v:?}");
            std::process::exit(2)
        }
    }
    let name = std::path::Path::new(&a[1])
        .file_stem()
        .unwrap()
        .to_string_lossy()
        .to_string();
    let heap0 = CUR.load(Relaxed);
    PEAK.store(heap0, Relaxed);
    let w = match compile_world_bytes_with_limits(&raw, base.clone()) {
        Ok(w) => w,
        Err(e) => {
            let d = e.diagnostics.first();
            println!(
                "{name}\t{}\trejected:{:?}:{}\t-\t-\t-\t-\t-\t-\t-\t-\t-\t-\t-\t-\t-\t-\t-",
                raw.len(),
                d.map(|d| d.code),
                d.map(|d| d.message.replace('\t', " ")).unwrap_or_default()
            );
            return;
        }
    };
    let compile_peak = PEAK.load(Relaxed) - heap0;
    let world_heap = CUR.load(Relaxed) - heap0;
    // ---- observation cost ----
    let s = Session::new(w.clone(), 42);
    let (obs_ok, obs_bytes, obs_hash) = match s.observe() {
        Ok(o) => {
            let j = serde_json::to_string(&o).unwrap();
            (true, j.len(), fnv(&j))
        }
        Err(_) => (false, 0, 0),
    };
    let obs_evals = search(
        &raw,
        &base,
        |l, v| l.max_predicate_evals_observe = v,
        &|w| Session::new(w.clone(), 42).observe().is_ok(),
        4_000_000,
    );
    let mut t = Vec::new();
    if obs_ok {
        for _ in 0..200 {
            let i = Instant::now();
            let _ = s.observe().unwrap();
            t.push(i.elapsed().as_secs_f64() * 1e6);
        }
    }
    let obs_us = if obs_ok { median(t) } else { f64::NAN };
    // ---- consult a far concept by stable id ----
    let mut b = BTreeMap::new();
    b.insert("concept".to_string(), "c0007".to_string());
    let ev = || Event::PlayerAction {
        action_id: "consult".into(),
        bindings: b.clone(),
    };
    let mut s2 = Session::new(w.clone(), 42);
    let committed = matches!(s2.step(ev()), StepOutcome::Committed { .. });
    let step_evals = search(
        &raw,
        &base,
        |l, v| l.max_predicate_evals_step = v,
        &|w| {
            matches!(
                Session::new(w.clone(), 42).step(ev()),
                StepOutcome::Committed { .. }
            )
        },
        4_000_000,
    );
    let mut t = Vec::new();
    for _ in 0..200 {
        let mut s3 = Session::new(w.clone(), 42);
        let e = ev();
        let i = Instant::now();
        let _ = s3.step(e);
        t.push(i.elapsed().as_secs_f64() * 1e6);
    }
    let step_us = median(t);
    // ---- snapshot ----
    let i = Instant::now();
    let snap = s2.export_snapshot_json().unwrap();
    let snap_us = i.elapsed().as_secs_f64() * 1e6;
    let mut s4 = Session::new(w.clone(), 42);
    let i = Instant::now();
    let restored = s4.restore_snapshot_bytes(snap.as_bytes()).is_ok();
    let restore_us = i.elapsed().as_secs_f64() * 1e6;
    drop(s4);
    drop(s);
    let before = CUR.load(Relaxed);
    let sess = Session::new(w, 42);
    let session_heap = CUR.load(Relaxed).saturating_sub(before);
    drop(sess);
    println!(
        "{name}\t{}\tok\t{}\t{}\t{}\t{}\t{}\t{:.1}\t{:.1}\t{}\t{:.1}\t{:.1}\t{}\t{}\t{}\t{}\t{}",
        raw.len(),
        obs_ok,
        obs_bytes,
        obs_evals.map(|v| v.to_string()).unwrap_or("none".into()),
        step_evals.map(|v| v.to_string()).unwrap_or("none".into()),
        committed,
        obs_us,
        step_us,
        snap.len(),
        snap_us,
        restore_us,
        restored,
        format_args!("{obs_hash:016x}"),
        compile_peak,
        world_heap,
        session_heap
    );
}
