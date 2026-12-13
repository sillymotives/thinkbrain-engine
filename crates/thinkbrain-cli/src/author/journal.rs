//! Optional creator-side bounded revision journal (M3a.2b).
//!
//! A journal is a fixed ring of ordinary Core entities. Records opt in with
//! `"journal": "<id>"`; each successful commit of such a record appends one
//! entry inside the same Core transaction. No runtime subsystem, no Core change,
//! and nothing player-visible unless the author writes a view for it.
//!
//! Python's `turn` is a host command counter, so it is mapped host-side by
//! [`TurnMap`] rather than stored in Core state.

use super::{Composer, LowerResult};
use serde::Deserialize;
use serde_json::{Value, json};

/// Largest ring the preset accepts. The entity limit of the active admission
/// tier still applies, and is usually the tighter bound.
pub(super) const MAX_CAPACITY: usize = 999;
/// Record IDs and value IDs are authoring identifiers of at most 64 bytes.
const TEXT_BYTES: u64 = 64;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Journal {
    pub(super) id: String,
    capacity: usize,
    max_sequence: i64,
}

pub(super) fn control(journal: &str) -> String {
    format!("{journal}_journal")
}

pub(super) fn slot_kind(journal: &str) -> String {
    format!("{journal}_journal_slot_kind")
}

pub(super) fn cursor(journal: &str) -> String {
    format!("{journal}_journal_cursor")
}

fn next(journal: &str) -> String {
    format!("{journal}_journal_next")
}

fn slot(journal: &str, index: usize) -> String {
    format!("{journal}_journal_slot_{index:03}")
}

fn bounded(max: i64) -> Value {
    json!({"type": "int", "default": 0, "min": 0, "max": max,
        "overflow_policy": "reject", "underflow_policy": "reject"})
}

fn text_prop() -> Value {
    json!({"type": "text", "default": "", "max_bytes": TEXT_BYTES})
}

pub(super) fn lower_journal(c: &mut Composer, spec: Journal) -> LowerResult<()> {
    if !(1..=MAX_CAPACITY).contains(&spec.capacity) {
        return Err(format!("journal capacity must be 1..={MAX_CAPACITY}"));
    }
    if spec.max_sequence <= 0 {
        return Err("journal max_sequence must be positive".to_owned());
    }
    let added = spec
        .capacity
        .checked_add(1)
        .ok_or("journal entity count overflow")?;
    super::records::preflight(c, "entities", added)?;
    super::records::preflight(c, "kinds", 2)?;
    super::records::preflight(c, "relations", 2)?;

    let id = spec.id.as_str();
    let control_kind = format!("{id}_journal_kind");
    let slot_kind = slot_kind(id);
    c.add(
        id,
        "kinds",
        &control_kind,
        json!({"properties": {"sequence": bounded(spec.max_sequence)}}),
    )?;
    // A journalled record's revision never exceeds the global sequence, so the
    // same bound is sound for both.
    c.add(
        id,
        "kinds",
        &slot_kind,
        json!({"properties": {
            "sequence": bounded(spec.max_sequence),
            "revision": bounded(spec.max_sequence),
            "record": text_prop(), "from_value": text_prop(), "to_value": text_prop()
        }}),
    )?;
    c.add(
        id,
        "relations",
        &cursor(id),
        json!({"from_kinds": [control_kind], "to_kinds": [slot_kind],
            "cardinality": "many_to_one", "mutable": true}),
    )?;
    c.add(
        id,
        "relations",
        &next(id),
        json!({"from_kinds": [slot_kind], "to_kinds": [slot_kind],
            "cardinality": "many_to_one", "mutable": false}),
    )?;
    let control = control(id);
    c.add(
        id,
        "entities",
        &control,
        json!({"id": control, "kind": control_kind}),
    )?;
    for i in 0..spec.capacity {
        let s = slot(id, i);
        c.add(id, "entities", &s, json!({"id": s, "kind": slot_kind}))?;
    }
    c.edge(&cursor(id), &control, &slot(id, 0))?;
    for i in 0..spec.capacity {
        c.edge(&next(id), &slot(id, i), &slot(id, (i + 1) % spec.capacity))?;
    }
    Ok(())
}

/// Effects of the per-record append block. `state` is the record's state
/// entity; `values` are its declared value IDs. Runs before the commit writes
/// `official`, so it captures the old official value and the pending value.
pub(super) fn append_effects(journal: &str, record: &str, state: &str, values: &[&str]) -> Value {
    let capture = |field: &str, dest: &str| {
        let arms: Vec<Value> = values
            .iter()
            .map(|v| {
                json!({
                    "when": {"op": "prop_eq", "entity": state, "prop": field, "value": v},
                    "effects": [{"op": "set_prop", "entity": "$slot", "prop": dest, "value": v}]
                })
            })
            .collect();
        // Unreachable for a well-typed state; kept so an impossible value
        // refuses the whole commit rather than writing a partial entry.
        json!({"op": "first_match", "arms": arms, "else": [
            {"op": "reject", "code": "journal_value", "text": "The journal entry could not be written."}
        ]})
    };
    let control = control(journal);
    json!([
        {"op": "set_prop", "entity": "$slot", "prop": "record", "value": record},
        capture("official", "from_value"),
        capture("pending", "to_value"),
        {"op": "copy_prop", "from_entity": state, "from_prop": "revisions",
            "to_entity": "$slot", "to_prop": "revision"},
        {"op": "adjust_int", "entity": "$slot", "prop": "revision", "delta": 1},
        {"op": "adjust_int", "entity": control, "prop": "sequence", "delta": 1},
        {"op": "copy_prop", "from_entity": control, "from_prop": "sequence",
            "to_entity": "$slot", "to_prop": "sequence"},
        {"op": "set_rel", "rel": cursor(journal), "from": control,
            "to": {"rel_target": next(journal), "of": "$slot"}}
    ])
}

/// Creator/test helpers that read a journal back through the author/debug
/// view, and the host-side turn map. Test-only until a host (the M4 Reader or
/// a CLI command) needs them; the lowering above is the production part.
#[cfg(test)]
pub(super) mod inspect {
    use super::control;
    use std::collections::BTreeMap;
    use thinkbrain_core::Session;

    /// One reconstructed journal entry.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub(in crate::author) struct JournalEntry {
        /// Global commit ordinal across every record in this journal (1-based).
        pub(in crate::author) sequence: i64,
        pub(in crate::author) record: String,
        pub(in crate::author) from: String,
        pub(in crate::author) to: String,
        pub(in crate::author) revision: i64,
    }

    /// Retained entries of `journal`, oldest first, read through the author/debug
    /// view. Empty slots (sequence 0) are skipped. This is a creator/host helper,
    /// not player-facing observation.
    pub(in crate::author) fn journal_entries(
        session: &Session,
        journal: &str,
    ) -> Vec<JournalEntry> {
        let prefix = format!("{journal}_journal_slot_");
        let mut out: Vec<JournalEntry> = session
            .inspect_debug()
            .props
            .iter()
            // Exact slot IDs only (prefix + three digits), so a second journal or a raw
            // entity whose ID merely starts with this prefix is never mixed in (GEM-030).
            .filter(|(entity, _)| {
                entity
                    .strip_prefix(&prefix)
                    .is_some_and(|n| n.len() == 3 && n.bytes().all(|b| b.is_ascii_digit()))
            })
            .filter_map(|(_, p)| {
                let sequence = int(p.get("sequence")?);
                if sequence == 0 {
                    return None;
                }
                Some(JournalEntry {
                    sequence,
                    record: text(p.get("record")?),
                    from: text(p.get("from_value")?),
                    to: text(p.get("to_value")?),
                    revision: int(p.get("revision")?),
                })
            })
            .collect();
        out.sort_by_key(|e| e.sequence);
        out
    }

    /// Current global sequence of `journal` (number of journalled commits so far).
    pub(in crate::author) fn journal_sequence(session: &Session, journal: &str) -> i64 {
        session
            .inspect_debug()
            .props
            .get(&control(journal))
            .and_then(|p| p.get("sequence"))
            .map_or(0, int)
    }

    fn int(v: &thinkbrain_core::Value) -> i64 {
        match v {
            thinkbrain_core::Value::Int(n) => *n,
            _ => 0,
        }
    }

    fn text(v: &thinkbrain_core::Value) -> String {
        match v {
            thinkbrain_core::Value::Text(s) => s.clone(),
            _ => String::new(),
        }
    }

    /// Host-side map from journal sequence to the host's command turn.
    ///
    /// Python's history stores `turn`, which counts every player command,
    /// including refusals and unknown verbs. Core's `step` advances only on
    /// committed events, and Core has no expression for it, so the turn cannot
    /// live in Core state without a Core change. A host that wants Python's turn
    /// numbers counts commands the same way and calls [`TurnMap::record`] after
    /// each command. The map is host state: it is not saved in a snapshot, so turn numbers do
    /// not survive a restore on another host; after an in-host restore to an earlier save the
    /// map forgets sequences that no longer exist.
    #[derive(Debug, Default, Clone)]
    pub(in crate::author) struct TurnMap {
        seen: i64,
        turns: BTreeMap<i64, u64>,
    }

    impl TurnMap {
        /// Attribute any sequence numbers created since the last call to `turn`.
        pub(in crate::author) fn record(&mut self, session: &Session, journal: &str, turn: u64) {
            let now = journal_sequence(session, journal);
            if now < self.seen {
                // The host restored an earlier save: forget turns for sequences that no longer
                // exist, so new commits reusing those numbers get fresh turns (GEM-030).
                self.turns.retain(|seq, _| *seq <= now);
                self.seen = now;
            }
            for seq in self.seen + 1..=now {
                self.turns.insert(seq, turn);
            }
            self.seen = self.seen.max(now);
        }

        /// Host turn on which `sequence` was committed, if this host saw it.
        pub(in crate::author) fn turn(&self, sequence: i64) -> Option<u64> {
            self.turns.get(&sequence).copied()
        }
    }
}
