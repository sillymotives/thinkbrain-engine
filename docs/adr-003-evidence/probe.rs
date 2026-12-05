// ADR-003 measurement probe v2 (evidence harness; NOT part of Core).
// Usage: probe <parse|compile|observe> <world.json> <conservative|workshop-experimental>
// The profile is a REQUIRED argument: this harness never relies on Limits::default().
// Emits one TSV line. Heap figures come from an exact counting allocator (live bytes);
// rss_hwm_kib is the OS high-water mark for the whole process (includes allocator slack).
// The counting allocator needs `unsafe`; `#![forbid(unsafe_code)]` applies to the core crate only.
use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use std::time::Instant;
use thinkbrain_core::{compile_world_bytes_with_limits, parse_strict_json, Limits, Session};

struct Counting;
static CUR: AtomicUsize = AtomicUsize::new(0);
static PEAK: AtomicUsize = AtomicUsize::new(0);
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        let p = unsafe { System.alloc(l) };
        if !p.is_null() { let c = CUR.fetch_add(l.size(), Relaxed) + l.size(); PEAK.fetch_max(c, Relaxed); }
        p
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) { unsafe { System.dealloc(p, l) }; CUR.fetch_sub(l.size(), Relaxed); }
    unsafe fn realloc(&self, p: *mut u8, l: Layout, n: usize) -> *mut u8 {
        let q = unsafe { System.realloc(p, l, n) };
        if !q.is_null() {
            if n >= l.size() { let c = CUR.fetch_add(n - l.size(), Relaxed) + (n - l.size()); PEAK.fetch_max(c, Relaxed); }
            else { CUR.fetch_sub(l.size() - n, Relaxed); }
        }
        q
    }
}
#[global_allocator]
static A: Counting = Counting;

fn status_kib(key: &str) -> u64 {
    std::fs::read_to_string("/proc/self/status").unwrap().lines().find(|l| l.starts_with(key))
        .and_then(|l| l.split_whitespace().nth(1)?.parse().ok()).unwrap_or(0)
}

fn select(name: &str) -> Limits {
    match name {
        "conservative" => Limits::conservative(),
        "workshop-experimental" => Limits::workshop_experimental(),
        other => { eprintln!("unsupported profile {other:?} (refused, not substituted)"); std::process::exit(2) }
    }
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    if a.len() != 4 { eprintln!("usage: probe <parse|compile|observe> <world.json> <conservative|workshop-experimental>"); std::process::exit(2) }
    let raw = std::fs::read(&a[2]).unwrap();
    let l = select(&a[3]);
    let base = CUR.load(Relaxed);               // raw bytes are live and counted in the baseline
    PEAK.store(base, Relaxed);
    let t = Instant::now();
    let (result, retained_after_op, digest): (String, usize, String);
    match a[1].as_str() {
        "parse" => {
            match parse_strict_json(&raw, l.max_source_bytes, l.max_json_depth, l.max_json_nodes) {
                Ok(tree) => { result = "ok".into(); retained_after_op = CUR.load(Relaxed) - base; digest = "-".into(); drop(tree); }
                Err(e) => { result = format!("rejected:{}", e.to_string().replace('\t', " ")); retained_after_op = CUR.load(Relaxed) - base; digest = "-".into(); }
            }
        }
        _ => match compile_world_bytes_with_limits(&raw, l.clone()) {
            Ok(w) => {
                let mut r = "ok".to_string();
                digest = w.world_digest().to_string();
                retained_after_op = CUR.load(Relaxed) - base;      // CompiledWorld alive, parse tree dropped
                if a[1] == "observe" { r += &match Session::new(w.clone(), 42).observe() { Ok(_) => ";observe=ok".into(), Err(e) => format!(";observe={}", format!("{e:?}").replace('\t', " ")) }; }
                result = r;
                drop(w);
            }
            Err(e) => { result = format!("rejected:{:?}:{}", e.diagnostics.first().map(|d| d.code), e.diagnostics.first().map(|d| d.message.replace('\t', " ")).unwrap_or_default()); retained_after_op = CUR.load(Relaxed) - base; digest = "-".into(); }
        },
    }
    let ms = t.elapsed().as_secs_f64() * 1000.0;
    let peak_delta = PEAK.load(Relaxed) - base;
    println!("{}\t{}\t{}\t{}\t{}\t{}\t{:.1}\t{}\t{}",
        a[1], raw.len(), result, digest, peak_delta, retained_after_op, ms, status_kib("VmHWM:"), status_kib("VmRSS:"));
}
