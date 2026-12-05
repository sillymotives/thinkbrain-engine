//! Internal M2a platform qualification probe. Not a Reader ABI.
#![deny(unsafe_code)]

pub mod exp1;

use serde_json::{Value, json};
use thinkbrain_core::{DecimalI64, DecimalU64, Event, Session, StepOutcome, compile_world_bytes};

const FIXTURES: [(&str, &[u8], &[u8]); 6] = [
    (
        "locked_door",
        include_bytes!("../../../fixtures/scenarios/locked_door.json"),
        include_bytes!("../../../fixtures/scenarios/locked_door_events.json"),
    ),
    (
        "errant_record",
        include_bytes!("../../../fixtures/scenarios/errant_record.json"),
        include_bytes!("../../../fixtures/scenarios/errant_record_events.json"),
    ),
    (
        "the_witness",
        include_bytes!("../../../fixtures/scenarios/the_witness.json"),
        include_bytes!("../../../fixtures/scenarios/the_witness_events.json"),
    ),
    (
        "old_mill_lock",
        include_bytes!("../../../fixtures/authoring_trial/trial_world.json"),
        include_bytes!("../../../fixtures/authoring_trial/trial_events.json"),
    ),
    (
        "merchants_stall",
        include_bytes!("../../../fixtures/scenarios/merchants_stall.json"),
        include_bytes!("../../../fixtures/scenarios/merchants_stall_events.json"),
    ),
    (
        "the_relay_tape",
        include_bytes!("../../../fixtures/scenarios/the_relay_tape.json"),
        include_bytes!("../../../fixtures/scenarios/the_relay_tape_events.json"),
    ),
];

fn snapshot(session: &Session) -> Result<String, String> {
    session.export_snapshot_json().map_err(|e| e.to_string())
}

fn replay(name: &str, raw: &[u8], script: &[u8], seed: u64) -> Result<Value, String> {
    let world = compile_world_bytes(raw).map_err(|e| e.to_string())?;
    let events: Vec<Event> = serde_json::from_slice(script).map_err(|e| e.to_string())?;
    let mut session = Session::new(world.clone(), seed);
    let initial = session.observe().map_err(|e| e.to_string())?;
    let initial_snapshot = snapshot(&session)?;
    let mut steps = Vec::with_capacity(events.len());
    let mut restored = Session::new(world.clone(), 0);
    restored
        .restore_snapshot_bytes(initial_snapshot.as_bytes())
        .map_err(|e| e.to_string())?;

    for event in events {
        let before = snapshot(&session)?;
        let outcome = session.step(event.clone());
        let after = snapshot(&session)?;
        let observation = session.observe().map_err(|e| e.to_string())?;
        let restored_outcome = restored.step(event.clone());
        if restored_outcome != outcome
            || snapshot(&restored)? != after
            || restored.observe().map_err(|e| e.to_string())? != observation
        {
            return Err(format!(
                "{name}: restored continuation differs from uninterrupted replay"
            ));
        }
        if !matches!(&outcome, StepOutcome::Committed { .. }) && before != after {
            return Err(format!("{name}: rejected event modified state"));
        }

        // Refresh the second session from a checkpoint; leave the original uninterrupted.
        restored = Session::new(world.clone(), 0);
        restored
            .restore_snapshot_bytes(after.as_bytes())
            .map_err(|e| e.to_string())?;
        if snapshot(&restored)? != after
            || restored.observe().map_err(|e| e.to_string())? != observation
        {
            return Err(format!("{name}: snapshot round-trip changed state"));
        }
        steps.push(json!({
            "event": event,
            "ordered_outputs": outcome.ordered_outputs(),
            "outcome": outcome,
            "observation": observation,
            "snapshot": after,
        }));
    }
    Ok(json!({
        "fixture": name,
        "seed": DecimalU64(seed),
        "initial": initial,
        "initial_snapshot": initial_snapshot,
        "steps": steps,
    }))
}

/// Replay the same trusted, embedded corpus on each target and return lossless JSON.
/// Snapshots in this internal test report are not player-facing DTOs.
pub fn run_report() -> Result<String, String> {
    let mut traces = Vec::new();
    for (name, world, events) in FIXTURES {
        for seed in [42, u64::MAX] {
            traces.push(replay(name, world, events, seed)?);
        }
    }
    let unsigned = [0, (1u64 << 53) + 1, u64::MAX].map(DecimalU64);
    let signed = [i64::MIN, -(1i64 << 53) - 1, 0, (1i64 << 53) + 1, i64::MAX].map(DecimalI64);
    let unsigned_json = serde_json::to_string(&unsigned).map_err(|e| e.to_string())?;
    let signed_json = serde_json::to_string(&signed).map_err(|e| e.to_string())?;
    if serde_json::from_str::<[DecimalU64; 3]>(&unsigned_json).map_err(|e| e.to_string())?
        != unsigned
        || serde_json::from_str::<[DecimalI64; 5]>(&signed_json).map_err(|e| e.to_string())?
            != signed
    {
        return Err("decimal round-trip failed".into());
    }

    serde_json::to_string(&json!({
        "probe": "m2a-exp-0",
        "unsigned": unsigned,
        "signed": signed,
        "traces": traces,
    }))
    .map_err(|e| e.to_string())
}

// The experimental probe deliberately exposes no pointers, arbitrary world inputs,
// session handles or production ABI. Export-name attributes are the only exception
// to deny(unsafe_code); the actual implementation uses safe Rust throughout.
#[cfg(any(target_arch = "wasm32", target_os = "android"))]
mod transport {
    use std::cell::RefCell;

    thread_local! {
        static REPORT: RefCell<Vec<u8>> = const { RefCell::new(Vec::new()) };
    }

    // SAFETY: These uniquely prefixed symbols belong only to this probe cdylib.
    #[allow(unsafe_code)]
    #[unsafe(no_mangle)]
    pub extern "C" fn tb_m2a_probe_run() -> u32 {
        REPORT.with(|cell| {
            let mut report = cell.borrow_mut();
            report.clear();
            match super::run_report() {
                Ok(value) => {
                    *report = value.into_bytes();
                    u32::try_from(report.len()).unwrap_or(0)
                }
                Err(_) => 0,
            }
        })
    }

    // SAFETY: The uniquely prefixed symbol uses checked indexing, not raw pointers.
    #[allow(unsafe_code)]
    #[unsafe(no_mangle)]
    pub extern "C" fn tb_m2a_probe_byte(index: u32) -> i32 {
        REPORT.with(|cell| {
            cell.borrow()
                .get(index as usize)
                .map_or(-1, |byte| i32::from(*byte))
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_six_fixtures_and_lossless_extremes() {
        let report = run_report().expect("replay all fixtures");
        let value: Value = serde_json::from_str(&report).expect("parse report");
        assert_eq!(value["traces"].as_array().unwrap().len(), 12);
        assert_eq!(value["unsigned"][2], "18446744073709551615");
        assert_eq!(value["signed"][0], "-9223372036854775808");
        assert_eq!(value["signed"][4], "9223372036854775807");
        assert_eq!(report, run_report().expect("deterministic replay"));
    }
}
