//! Measurement-only harness (not Core machinery): drive corpus queries through a generated world.
use serde_json::{Value, json};
use std::time::Instant;
use thinkbrain_core::{Event, Limits, Session, StepOutcome, compile_world_bytes_with_limits};

fn limits(profile: &str) -> Limits {
    match profile {
        "conservative" => Limits::default(),
        p if p.starts_with("bisect:") => {
            let v: Vec<usize> = p[7..].split(':').map(|x| x.parse().unwrap()).collect();
            let mut l = Limits::workshop_experimental();
            l.max_predicate_evals_step = v[0];
            l.max_effect_steps = v[1];
            l
        }
        _ => Limits::workshop_experimental(),
    }
}

fn prepared(world: &thinkbrain_core::CompiledWorld, q: &Value) -> Session {
    let mut s = Session::new(world.clone(), 1);
    let mut snap: Value = serde_json::from_str(&s.export_snapshot_json().unwrap()).unwrap();
    // location
    let room = q.get("room").and_then(|r| r.as_str()).unwrap_or_else(|| q["target"].as_str().unwrap().split("__").next().unwrap()).to_string();
    snap["rels"]["located_in"] = json!([["player", room]]);
    if let Some(flags) = q["flags"].as_array() {
        for f in flags {
            snap["props"]["player"][f.as_str().unwrap()] = json!(true);
        }
    }
    s.restore_snapshot_bytes(snap.to_string().as_bytes()).expect("restore");
    s
}

fn event(q: &Value) -> Event {
    let mut b = serde_json::Map::new();
    b.insert("target".into(), q["target"].clone());
    if !q["item"].is_null() {
        b.insert("item".into(), q["item"].clone());
    }
    serde_json::from_value(json!({"kind":"player_action","action_id":q["verb"],"bindings":b})).unwrap()
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let (world_path, queries_path, profile) = (&a[1], &a[2], a.get(3).map_or("workshop", |s| s));
    if a.get(4).is_some_and(|m| m == "dump") {
        let bytes = std::fs::read(world_path).unwrap();
        let w = compile_world_bytes_with_limits(&bytes, limits(profile)).unwrap();
        println!("{}", Session::new(w, 1).export_snapshot_json().unwrap());
        return;
    }
    let bytes = std::fs::read(world_path).unwrap();
    let queries: Vec<Value> = serde_json::from_slice(&std::fs::read(queries_path).unwrap()).unwrap();
    let rss0 = rss_kb();
    let hwm0 = hwm_kb();
    if a.get(4).is_some_and(|m| m == "compile") {
        let t = Instant::now();
        let r = compile_world_bytes_with_limits(&bytes, limits(profile));
        println!("{}", json!({"bytes": bytes.len(), "ok": r.is_ok(), "compile_ms": t.elapsed().as_millis(), "peak_extra_mib": (hwm_kb().saturating_sub(hwm0)) as f64 / 1024.0, "retained_mib": (rss_kb().saturating_sub(rss0)) as f64 / 1024.0}));
        return;
    }
    let t0 = Instant::now();
    let world = match compile_world_bytes_with_limits(&bytes, limits(profile)) {
        Ok(w) => w,
        Err(e) => {
            println!("{}", json!({"compile": "FAILED", "profile": profile, "diagnostics":
                e.diagnostics.iter().take(3).map(|d| format!("{:?} {} {}", d.code, d.path, d.message)).collect::<Vec<_>>()}));
            return;
        }
    };
    let compile_us = t0.elapsed().as_micros();
    let rss1 = rss_kb();
    let obs_probe = {
        let mut s0 = Session::new(world.clone(), 1);
        let t = Instant::now();
        let o = s0.observe();
        let us = t.elapsed().as_micros();
        match o { Ok(o) => json!({"ok": true, "us": us, "affordances": serde_json::to_value(&o).unwrap()["affordances"].as_array().map_or(0, |a| a.len())}),
                  Err(e) => json!({"ok": false, "err": format!("{e:?}")}) }
    };
    println!("observe {}", obs_probe);
    let (mut ok, mut bad, mut refused) = (0usize, 0usize, 0usize);
    let mut first_bad = Vec::new();
    let mut times = Vec::new();
    for q in &queries {
        let mut s = prepared(&world, q);
        let before = s.export_snapshot_json().unwrap();
        let t = Instant::now();
        let out = s.step(event(q));
        times.push(t.elapsed().as_nanos() as u64);
        match out {
            StepOutcome::Committed { .. } => {
                let got: Vec<String> = serde_json::to_value(&out).unwrap()["narrative"]
                    .as_array().unwrap().iter().map(|v| v.as_str().unwrap().to_string()).collect();
                let want: Vec<String> = q["expect"].as_array().unwrap().iter().map(|v| v.as_str().unwrap().to_string()).collect();
                if got == want { ok += 1 } else { bad += 1; if first_bad.len() < 3 { first_bad.push(json!({"q": q["id"], "got": got, "want": want})) } }
                let (b, a): (Value, Value) = (serde_json::from_str(&before).unwrap(), serde_json::from_str(&s.export_snapshot_json().unwrap()).unwrap());
                assert!(b["props"] == a["props"] && b["rels"] == a["rels"] && b["rng_state"] == a["rng_state"], "response must not mutate world state or RNG");
            }
            other => { refused += 1; if first_bad.len() < 3 { first_bad.push(json!({"q": q["id"], "outcome": format!("{other:?}")})) } }
        }
    }
    times.sort_unstable();
    let pick = |p: f64| times[((times.len() as f64 - 1.0) * p) as usize];
    println!("{}", json!({
        "profile": profile, "world_bytes": bytes.len(), "queries": queries.len(), "match": ok, "mismatch": bad, "not_committed": refused,
        "first_failures": first_bad, "compile_us": compile_us,
        "rss_after_compile_kb": rss1.saturating_sub(rss0),
        "step_ns": { "p50": pick(0.5), "p95": pick(0.95), "max": *times.last().unwrap(), "mean": times.iter().sum::<u64>() / times.len() as u64 },
    }));
}

fn hwm_kb() -> usize {
    std::fs::read_to_string("/proc/self/status").ok().and_then(|s| s.lines().find(|l| l.starts_with("VmHWM")).and_then(|l| l.split_whitespace().nth(1)?.parse().ok())).unwrap_or(0)
}

fn rss_kb() -> usize {
    std::fs::read_to_string("/proc/self/status").ok().and_then(|s| {
        s.lines().find(|l| l.starts_with("VmRSS")).and_then(|l| l.split_whitespace().nth(1)?.parse().ok())
    }).unwrap_or(0)
}
