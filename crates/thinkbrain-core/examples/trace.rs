// Athenaeum stage 2: deterministic differential trace (evidence harness; NOT part of Core).
// Usage: trace <world.json> <seed> <steps> [name=value ...]  (observe/entity limits only)
// Drives a world with a seeded pseudo-random mix of advertised, valid-but-unadvertised and invalid
// events, and prints every observation, step report (player outcome AND author diagnostic), periodic
// snapshot (with restore round-trip) and the final debug inspection. Two builds are equivalent on a
// world iff the sha256 of this output matches. Uses only the public API that exists on both builds.
use std::collections::BTreeMap;
use thinkbrain_core::{Event, Limits, Session, compile_world_bytes_with_limits};

struct Xs(u64);
impl Xs {
    fn next(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.0 = x;
        x
    }
    fn below(&mut self, n: usize) -> usize {
        (self.next() % n.max(1) as u64) as usize
    }
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let raw = std::fs::read(&a[1]).unwrap();
    let seed: u64 = a[2].parse().unwrap();
    let steps: usize = a[3].parse().unwrap();
    let mut l = Limits::workshop_experimental();
    for kv in a.iter().skip(4) {
        let (k, v) = kv.split_once('=').expect("override must be name=value");
        let v: usize = v.parse().unwrap();
        match k {
            "max_entities" => l.max_entities = v,
            "max_predicate_evals_observe" => l.max_predicate_evals_observe = v,
            "max_observe_bytes" => l.max_observe_bytes = v,
            "max_affordances_total" => l.max_affordances_total = v,
            "max_candidates_per_action" => l.max_candidates_per_action = v,
            "max_predicate_depth" => l.max_predicate_depth = v,
            other => panic!("unsupported override {other}"),
        }
    }
    let w = match compile_world_bytes_with_limits(&raw, l) {
        Ok(w) => w,
        Err(e) => {
            println!(
                "COMPILE_ERR {:?}",
                e.diagnostics.first().map(|d| d.message.clone())
            );
            return;
        }
    };
    let ids_by_kind: BTreeMap<String, Vec<String>> = {
        let dbg = Session::new(w.clone(), seed).inspect_debug();
        let mut m: BTreeMap<String, Vec<String>> = BTreeMap::new();
        for eid in dbg.props.keys() {
            m.entry(String::new()).or_default().push(eid.clone());
        }
        m
    };
    let all_ids = ids_by_kind.get("").cloned().unwrap_or_default();
    let mut s = Session::new(w.clone(), seed);
    let mut rng = Xs(seed ^ 0x9E3779B97F4A7C15 | 1);
    // action ids and their param names come from observing the world's JSON via the debug schema:
    // we read them from the raw JSON to also be able to attempt unadvertised actions.
    let doc: serde_json::Value = serde_json::from_slice(&raw).unwrap();
    let actions: Vec<(String, Vec<String>)> = doc["actions"]
        .as_array()
        .map(|v| {
            v.iter()
                .map(|a| {
                    let params: Vec<String> = a["params"]
                        .as_object()
                        .map(|o| o.keys().cloned().collect())
                        .unwrap_or_default();
                    (a["id"].as_str().unwrap_or("").to_string(), params)
                })
                .collect()
        })
        .unwrap_or_default();
    println!("world {} seed {} steps {}", w.world_digest(), seed, steps);
    for i in 0..steps {
        let obs = s.observe();
        match &obs {
            Ok(o) => println!("OBS {}", serde_json::to_string(o).unwrap()),
            Err(e) => println!("OBS_ERR {e:?}"),
        }
        let pick = rng.below(10);
        let ev = match (&obs, pick) {
            (Ok(o), 0..=5) if !o.affordances.is_empty() => {
                let f = &o.affordances[rng.below(o.affordances.len())];
                Event::PlayerAction {
                    action_id: f.action_id.clone(),
                    bindings: f.bindings.clone(),
                }
            }
            _ if !actions.is_empty() && pick != 9 => {
                let (aid, params) = &actions[rng.below(actions.len())];
                let mut b = BTreeMap::new();
                for p in params {
                    b.insert(p.clone(), all_ids[rng.below(all_ids.len())].clone());
                }
                Event::PlayerAction {
                    action_id: aid.clone(),
                    bindings: b,
                }
            }
            _ => Event::PlayerAction {
                action_id: "no_such_action".into(),
                bindings: BTreeMap::new(),
            },
        };
        println!("EV {}", serde_json::to_string(&ev).unwrap());
        let r = s.step_with_diagnostics(ev);
        println!("STEP {}", serde_json::to_string(&r).unwrap());
        if i % 5 == 4 {
            let snap = s.export_snapshot_json().unwrap();
            println!("SNAP {snap}");
            let mut t = Session::new(w.clone(), 999);
            let ok = t.restore_snapshot_bytes(snap.as_bytes()).is_ok();
            let again = t.export_snapshot_json().unwrap();
            println!("RESTORE ok={ok} roundtrip_equal={}", again == snap);
            // restored session must behave like the original from here on
            let o2 = t
                .observe()
                .map(|o| serde_json::to_string(&o).unwrap())
                .map_err(|e| format!("{e:?}"));
            let o1 = s
                .observe()
                .map(|o| serde_json::to_string(&o).unwrap())
                .map_err(|e| format!("{e:?}"));
            println!("RESTORED_OBS_EQUAL {}", o1 == o2);
        }
    }
    println!(
        "DEBUG {}",
        serde_json::to_string(&s.inspect_debug()).unwrap()
    );
    println!("SNAP_FINAL {}", s.export_snapshot_json().unwrap());
}
