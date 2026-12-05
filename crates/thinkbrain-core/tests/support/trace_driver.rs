// Shared deterministic trace driver (evidence harness; NOT part of Core).
// Used by examples/trace.rs and by tests/baseline_equivalence.rs. Output format is part of the
// contract: the pinned hashes in the test were produced by the pre-overlay build running this logic.
#![allow(dead_code)]
use std::collections::BTreeMap;
use std::fmt::Write as _;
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

pub fn run_trace(raw: &[u8], seed: u64, steps: usize, overrides: &[(String, usize)]) -> String {
    run_trace_with(raw, seed, steps, overrides, Limits::workshop_experimental())
}

/// Same trace under caller-chosen base limits (evidence harness for the shared-rules prototype).
pub fn run_trace_with(
    raw: &[u8],
    seed: u64,
    steps: usize,
    overrides: &[(String, usize)],
    base: Limits,
) -> String {
    let mut out = String::new();
    let mut l = base;
    for (k, v) in overrides {
        let v = *v;
        match k.as_str() {
            "max_entities" => l.max_entities = v,
            "max_predicate_evals_observe" => l.max_predicate_evals_observe = v,
            "max_observe_bytes" => l.max_observe_bytes = v,
            "max_affordances_total" => l.max_affordances_total = v,
            "max_candidates_per_action" => l.max_candidates_per_action = v,
            "max_predicate_depth" => l.max_predicate_depth = v,
            other => panic!("unsupported override {other}"),
        }
    }
    let w = match compile_world_bytes_with_limits(raw, l) {
        Ok(w) => w,
        Err(e) => {
            writeln!(
                out,
                "COMPILE_ERR {:?}",
                e.diagnostics.first().map(|d| d.message.clone())
            )
            .unwrap();
            return out;
        }
    };
    let all_ids: Vec<String> = Session::new(w.clone(), seed)
        .inspect_debug()
        .props
        .keys()
        .cloned()
        .collect();
    let mut s = Session::new(w.clone(), seed);
    let mut rng = Xs(seed ^ 0x9E3779B97F4A7C15 | 1);
    let doc: serde_json::Value = serde_json::from_slice(raw).unwrap();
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
    writeln!(
        out,
        "world {} seed {} steps {}",
        w.world_digest(),
        seed,
        steps
    )
    .unwrap();
    for i in 0..steps {
        let obs = s.observe();
        match &obs {
            Ok(o) => writeln!(out, "OBS {}", serde_json::to_string(o).unwrap()).unwrap(),
            Err(e) => writeln!(out, "OBS_ERR {e:?}").unwrap(),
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
        writeln!(out, "EV {}", serde_json::to_string(&ev).unwrap()).unwrap();
        let r = s.step_with_diagnostics(ev);
        writeln!(out, "STEP {}", serde_json::to_string(&r).unwrap()).unwrap();
        if i % 5 == 4 {
            let snap = s.export_snapshot_json().unwrap();
            writeln!(out, "SNAP {snap}").unwrap();
            let mut t = Session::new(w.clone(), 999);
            let ok = t.restore_snapshot_bytes(snap.as_bytes()).is_ok();
            let again = t.export_snapshot_json().unwrap();
            writeln!(out, "RESTORE ok={ok} roundtrip_equal={}", again == snap).unwrap();
            let o2 = t
                .observe()
                .map(|o| serde_json::to_string(&o).unwrap())
                .map_err(|e| format!("{e:?}"));
            let o1 = s
                .observe()
                .map(|o| serde_json::to_string(&o).unwrap())
                .map_err(|e| format!("{e:?}"));
            writeln!(out, "RESTORED_OBS_EQUAL {}", o1 == o2).unwrap();
        }
    }
    writeln!(
        out,
        "DEBUG {}",
        serde_json::to_string(&s.inspect_debug()).unwrap()
    )
    .unwrap();
    writeln!(out, "SNAP_FINAL {}", s.export_snapshot_json().unwrap()).unwrap();
    out
}
