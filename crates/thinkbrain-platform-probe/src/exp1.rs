//! Test-only exp-1 platform proof overlay. Not a Reader ABI and not a format.
//!
//! The existing `run_report` probe replays six exp-0 worlds and never executes exp-1 effects.
//! This module replays one purpose-built exp-1 world (named blocks + `call` through the maximum
//! chain depth, `first_match`, `emit.select`, i64 edge arithmetic, `choose_weighted` RNG) with
//! rollback and restore parity at every step, so the same bytes can be compared across native,
//! WASI, browser WASM and Android arm64.

use serde_json::{Value, json};
use thinkbrain_core::{DecimalU64, Event, Session, StepOutcome, compile_world_bytes};

const WORLD: &[u8] = include_bytes!("../../../fixtures/m3_exp1_probe/world.json");
const EVENTS: &[u8] = include_bytes!("../../../fixtures/m3_exp1_probe/events.json");
/// One letter per event: C = must commit, R = must be a scrubbed, fully rolled-back refusal.
const EXPECT: &str = include_str!("../../../fixtures/m3_exp1_probe/expect.txt");
/// Pinned conservative exp-1 execution profile identity (see docs/GRAND-CONSOLIDATION-CORE.md).
pub const EXP1_PROFILE_ID: &str =
    "afef11d8c902fd8b8d4e458d5b71bca6f136b99471284ad1a7711d4ed9df6c36";

fn replay(seed: u64) -> Result<Value, String> {
    let world = compile_world_bytes(WORLD).map_err(|e| e.to_string())?;
    let events: Vec<Event> = serde_json::from_slice(EVENTS).map_err(|e| e.to_string())?;
    let expect: Vec<char> = EXPECT
        .trim()
        .lines()
        .filter_map(|l| l.chars().next())
        .collect();
    if expect.len() != events.len() {
        return Err("expectation script length mismatch".into());
    }
    let mut session = Session::new(world.clone(), seed);
    let initial = session.export_snapshot_json().map_err(|e| e.to_string())?;
    let parsed: Value = serde_json::from_str(&initial).map_err(|e| e.to_string())?;
    if parsed["execution_profile_id"] != EXP1_PROFILE_ID {
        return Err(format!(
            "unexpected profile id {}",
            parsed["execution_profile_id"]
        ));
    }
    let mut restored = Session::new(world.clone(), 0);
    restored
        .restore_snapshot_bytes(initial.as_bytes())
        .map_err(|e| e.to_string())?;
    let mut steps = Vec::with_capacity(events.len());
    for (i, event) in events.into_iter().enumerate() {
        let before = session.export_snapshot_json().map_err(|e| e.to_string())?;
        let outcome = session.step(event.clone());
        let after = session.export_snapshot_json().map_err(|e| e.to_string())?;
        let observation = session.observe().map_err(|e| e.to_string())?;
        match (expect[i], &outcome) {
            ('C', StepOutcome::Committed { .. }) => {}
            ('R', StepOutcome::Refused(r)) => {
                if r.message != "That action could not be completed." || before != after {
                    return Err(format!("step {i}: refusal leaked text or changed state"));
                }
            }
            _ => return Err(format!("step {i}: expected {}, got {outcome:?}", expect[i])),
        }
        let restored_outcome = restored.step(event.clone());
        if restored_outcome != outcome
            || restored.export_snapshot_json().map_err(|e| e.to_string())? != after
            || restored.observe().map_err(|e| e.to_string())? != observation
        {
            return Err(format!(
                "step {i}: restored continuation differs from uninterrupted"
            ));
        }
        restored = Session::new(world.clone(), 0);
        restored
            .restore_snapshot_bytes(after.as_bytes())
            .map_err(|e| e.to_string())?;
        if restored.export_snapshot_json().map_err(|e| e.to_string())? != after {
            return Err(format!("step {i}: snapshot round trip changed state"));
        }
        steps.push(json!({
            "event": event, "expect": expect[i].to_string(),
            "ordered_outputs": outcome.ordered_outputs(),
            "outcome": outcome, "observation": observation, "snapshot": after,
        }));
    }
    Ok(json!({ "seed": DecimalU64(seed), "initial_snapshot": initial, "steps": steps }))
}

/// Replay the embedded exp-1 world on each target and return lossless JSON.
pub fn run_exp1_report() -> Result<String, String> {
    let traces = [42, u64::MAX]
        .into_iter()
        .map(replay)
        .collect::<Result<Vec<_>, _>>()?;
    serde_json::to_string(&json!({
        "probe": "m3-exp1-overlay", "profile": EXP1_PROFILE_ID, "traces": traces,
    }))
    .map_err(|e| e.to_string())
}

#[cfg(any(target_arch = "wasm32", target_os = "android"))]
mod transport {
    use std::cell::RefCell;
    thread_local! { static REPORT: RefCell<Vec<u8>> = const { RefCell::new(Vec::new()) }; }

    // SAFETY: uniquely prefixed symbol belonging only to this probe cdylib.
    #[allow(unsafe_code)]
    #[unsafe(no_mangle)]
    pub extern "C" fn tb_m3_exp1_probe_run() -> u32 {
        REPORT.with(|cell| {
            let mut report = cell.borrow_mut();
            report.clear();
            match super::run_exp1_report() {
                Ok(value) => {
                    *report = value.into_bytes();
                    u32::try_from(report.len()).unwrap_or(0)
                }
                Err(_) => 0,
            }
        })
    }

    // SAFETY: checked indexing only, no raw pointers.
    #[allow(unsafe_code)]
    #[unsafe(no_mangle)]
    pub extern "C" fn tb_m3_exp1_probe_byte(index: u32) -> i32 {
        REPORT.with(|cell| {
            cell.borrow()
                .get(index as usize)
                .map_or(-1, |b| i32::from(*b))
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exp1_world_replays_with_rollback_and_restore_parity() {
        let report = run_exp1_report().expect("exp-1 replay");
        let v: Value = serde_json::from_str(&report).unwrap();
        assert_eq!(v["traces"].as_array().unwrap().len(), 2);
        assert_eq!(report, run_exp1_report().unwrap(), "deterministic");
        let steps = v["traces"][0]["steps"].as_array().unwrap();
        let text = |i: usize| steps[i]["outcome"]["narrative"].to_string();
        // i64::MIN euclid 3 = 1 and MAX-(MAX-1) = 1 are the edge results every platform must agree on
        assert!(text(4).contains("min mod3 = 1"), "{}", text(4));
        assert!(text(5).contains("max-(max-1) = 1"), "{}", text(5));
        assert!(text(17).contains("large mod6 = 3"), "{}", text(17));
        assert!(text(18).contains("min mod6 = 4"), "{}", text(18));
    }

    #[test]
    fn refusals_have_the_intended_causes_and_the_depth_limit_is_exact() {
        // Each refused step must fail for its own reason (checked through the author diagnostic,
        // which is native-only; the platform report compares the scrubbed outcome and state).
        let world = compile_world_bytes(WORLD).unwrap();
        let mut s = Session::new(world, 1);
        let mut causes = Vec::new();
        for id in [
            "edge_sub_overflow",
            "edge_rem_zero",
            "edge_index_range",
            "edge_index_wide",
        ] {
            let r = s.step_with_diagnostics(Event::PlayerAction {
                action_id: id.to_owned(),
                bindings: Default::default(),
            });
            assert!(matches!(r.outcome, StepOutcome::Refused(_)), "{id}");
            causes.push(format!("{:?}", r.diagnostic));
        }
        assert!(causes[0].contains("expr_overflow"), "{}", causes[0]);
        assert!(causes[1].contains("expr_rem_divisor"), "{}", causes[1]);
        assert!(
            causes[2].contains("select_index_out_of_range"),
            "{}",
            causes[2]
        );
        assert!(
            causes[3].contains("select_index_out_of_range"),
            "{}",
            causes[3]
        );
        // The world sits at the exact limit: one more nested block is refused at compile time.
        let mut w: Value = serde_json::from_slice(WORLD).unwrap();
        w["blocks"]["chain7"]["effects"][0]["block"] = json!("chain8");
        w["blocks"]["chain8"] = json!({ "params": { "x": "Actor" },
            "effects": [ { "op": "call", "block": "leaf", "args": { "x": "$x" } } ] });
        assert!(compile_world_bytes(w.to_string().as_bytes()).is_err());
    }
}
