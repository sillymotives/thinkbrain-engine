//! PALIMPSEST-002 T1: Errata's revision history against the frozen Python oracle.
//!
//! Replays every corpus walkthrough, plus one long reachable session that exceeds the 64-entry
//! cap, through the real text resolver and the preset-lowered Errata world. After every command
//! the journal must equal the oracle's bounded history, with turns mapped host-side.
use super::journal::inspect::{TurnMap, journal_entries, journal_sequence};
use super::{Limits, emit_core};
use crate::text::{Adapter, Resolution};
use serde_json::Value;
use thinkbrain_core::{Session, compile_world_bytes};

const AUTHOR: &[u8] = include_bytes!("../../../../fixtures/errata/author.json");
const GRAMMAR: &[u8] = include_bytes!("../../../../fixtures/errata/grammar.json");
const ORACLE: &[u8] = include_bytes!("../../../../fixtures/errata/history_oracle.json");
const JOURNAL: &str = "ledger";

/// "rec101" -> "REC-101"; value ids are the oracle's values in lower case.
fn python_record(id: &str) -> String {
    format!("REC-{}", id.strip_prefix("rec").unwrap())
}

#[test]
fn errata_history_matches_the_oracle_after_every_command() {
    let world = emit_core(AUTHOR, &Limits::default()).unwrap();
    let adapter = Adapter::compile(&world, GRAMMAR).unwrap();
    let compiled = compile_world_bytes(&world).unwrap();
    let oracle: Value = serde_json::from_slice(ORACLE).unwrap();
    assert_eq!(
        oracle["oracle"],
        "sillymotives/think-brain-engine@2a3581306b2c4bad1125395189d96da60248e233"
    );
    let mut wrapped = false;
    for walk in oracle["walkthroughs"].as_array().unwrap() {
        let name = walk["name"].as_str().unwrap();
        let log = walk["commits"].as_array().unwrap();
        let mut s = Session::new(compiled.clone(), walk["seed"].as_u64().unwrap());
        let mut turns = TurnMap::default();
        for step in walk["steps"].as_array().unwrap() {
            let command = step["command"].as_str().unwrap();
            let observation = s.observe().unwrap();
            if let Resolution::Event(event) = adapter.resolve(command, &observation) {
                let _ = s.step(event);
            }
            turns.record(&s, JOURNAL, step["turn"].as_u64().unwrap());
            let total = usize::try_from(step["total_commits"].as_u64().unwrap()).unwrap();
            assert_eq!(
                journal_sequence(&s, JOURNAL),
                i64::try_from(total).unwrap(),
                "{name}: {command}: journal sequence vs oracle total commits"
            );
            let expected: Vec<Value> = log[..total][total.saturating_sub(64)..].to_vec();
            let actual: Vec<Value> = journal_entries(&s, JOURNAL)
                .iter()
                .map(|e| {
                    serde_json::json!({
                        "turn": turns.turn(e.sequence).unwrap(),
                        "record": python_record(&e.record),
                        "from": e.from.to_uppercase(),
                        "to": e.to.to_uppercase(),
                        "revision": e.revision,
                    })
                })
                .collect();
            assert_eq!(actual, expected, "{name}: {command}");
            wrapped |= total > 64;
        }
    }
    assert!(wrapped, "the long session must exceed the 64-entry cap");
}
