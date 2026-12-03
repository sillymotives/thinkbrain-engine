use std::collections::BTreeMap;
use std::path::PathBuf;
use thinkbrain_core::{
    DecimalU64, Event, ObservedSection, Session, StepOutcome, Value, compile_world_bytes,
};

fn scenario_bytes(name: &str) -> Vec<u8> {
    let mut p = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    p.push("../../fixtures/scenarios");
    p.push(name);
    std::fs::read(&p).unwrap_or_else(|e| panic!("failed reading {}: {e}", p.display()))
}

fn act(action_id: &str, pairs: &[(&str, &str)]) -> Event {
    let mut bindings = BTreeMap::new();
    for (k, v) in pairs {
        bindings.insert((*k).to_owned(), (*v).to_owned());
    }
    Event::PlayerAction {
        action_id: action_id.to_owned(),
        bindings,
    }
}

#[test]
fn scenario_a_locked_door_containment_discovery_and_experimentation() {
    let world = compile_world_bytes(&scenario_bytes("locked_door.json")).expect("compile");
    let mut session = Session::new(world.clone(), 42);

    // Step 0 observation: renders 1-hop current area text, hides secret_hatch.
    let obs0 = session.observe().expect("observe 0");
    assert_eq!(obs0.step, DecimalU64(0));
    match &obs0.views[0].sections[0] {
        ObservedSection::Text { text, .. } => {
            assert_eq!(text, "Anteroom: Cold stone floor and a bolted iron door.");
        }
        other => panic!("expected text section, got {other:?}"),
    }
    let aff_ids0: Vec<(&str, &BTreeMap<String, String>)> = obs0
        .affordances
        .iter()
        .map(|a| (a.action_id.as_str(), &a.bindings))
        .collect();
    assert_eq!(aff_ids0.len(), 2);
    assert_eq!(aff_ids0[0].0, "take_item");
    assert_eq!(aff_ids0[0].1["item"], "brass_key");
    assert_eq!(aff_ids0[1].0, "pass_door");
    assert_eq!(aff_ids0[1].1["door"], "iron_door");
    assert!(
        !obs0
            .affordances
            .iter()
            .any(|a| a.bindings.values().any(|v| v == "secret_hatch")),
        "hidden secret_hatch must never be advertised"
    );

    // Attempt locked door: advertised invitation to attempt, cleanly refused with full rollback.
    let r1 = session.step(act("pass_door", &[("door", "iron_door")]));
    assert!(
        matches!(r1, StepOutcome::Refused(ref r) if r.code == "door_locked"),
        "expected door_locked refusal, got {r1:?}"
    );
    assert_eq!(session.step_count(), 0);

    // Take brass_key: authoritative many_to_one containment move (anteroom -> player).
    let r2 = session.step(act("take_item", &[("item", "brass_key")]));
    assert!(matches!(
        r2,
        StepOutcome::Committed {
            step: DecimalU64(1),
            ended: None,
            ..
        }
    ));
    let dbg = session.inspect_debug();
    let contained = &dbg.mutable_rels["contained_in"];
    let key_edges: Vec<_> = contained.iter().filter(|(f, _)| f == "brass_key").collect();
    assert_eq!(
        key_edges,
        vec![&("brass_key".to_owned(), "player".to_owned())]
    );

    // Unlock iron_door with brass_key.
    let r3 = session.step(act(
        "unlock_door",
        &[("door", "iron_door"), ("key", "brass_key")],
    ));
    assert!(matches!(
        r3,
        StepOutcome::Committed {
            step: DecimalU64(2),
            ended: None,
            ..
        }
    ));
    assert_eq!(
        session.inspect_debug().props["iron_door"]["locked"],
        Value::Bool(false)
    );

    // Pass through iron_door -> reaches vault & triggers ending.
    let r4 = session.step(act("pass_door", &[("door", "iron_door")]));
    assert!(matches!(
        r4,
        StepOutcome::Committed {
            step: DecimalU64(3),
            ended: Some(ref e),
            ..
        } if e == "entered_vault"
    ));
    let obs_end = session.observe().expect("observe end");
    assert!(obs_end.affordances.is_empty());
    match &obs_end.views[0].sections[0] {
        ObservedSection::Text { text, .. } => {
            assert_eq!(text, "Vault: Lantern-lit shelves of sealed ledgers.");
        }
        other => panic!("expected vault text section, got {other:?}"),
    }

    // Post-ending action is cleanly refused.
    let r_after = session.step(act("pass_door", &[("door", "iron_door")]));
    assert!(matches!(r_after, StepOutcome::Refused(ref r) if r.code == "already_ended"));

    // Alternate branch from step 0: hidden secret_hatch is undiscovered yet executable!
    let mut alt = Session::new(world, 42);
    let r_alt = alt.step(act("pass_door", &[("door", "secret_hatch")]));
    assert!(matches!(
        r_alt,
        StepOutcome::Committed {
            step: DecimalU64(1),
            ended: Some(ref e),
            ..
        } if e == "entered_vault"
    ));
}

#[test]
fn scenario_b_errant_record_triggers_rng_advancement_and_rollback() {
    let world = compile_world_bytes(&scenario_bytes("errant_record.json")).expect("compile");
    let seed: u64 = 18_446_744_073_709_551_615; // u64::MAX
    let mut session = Session::new(world.clone(), seed);
    let initial_dbg = session.inspect_debug();

    // 1. Reckless probe rolls RNG + emits provisional text, then overflows audit_heat -> FULL ROLLBACK.
    // Player-facing refusal is scrubbed (zero provisional/RNG disclosure); debug diagnostic records int_overflow.
    let r1 = session.step_with_diagnostics(act("reckless_probe", &[]));
    match &r1.outcome {
        StepOutcome::Refused(refusal) => {
            assert_eq!(refusal.code, "action_refused");
            assert!(
                !refusal.message.contains("Provisional roll"),
                "provisional narrative must be discarded on rollback"
            );
        }
        other => panic!("expected scrubbed refusal, got {other:?}"),
    }
    assert_eq!(
        r1.diagnostic.as_ref().map(|d| d.code.as_str()),
        Some("int_overflow")
    );
    // Bit-exact state, step, last_probe, and RNG rollback check!
    assert_eq!(session.inspect_debug(), initial_dbg);

    // 2. Quiet audit check commits deterministic RNG advancement.
    let r2 = session.step(act("quiet_audit_check", &[]));
    let committed_roll_narrative = match r2 {
        StepOutcome::Committed {
            step: DecimalU64(1),
            ended: None,
            narrative,
            ..
        } => narrative,
        other => panic!("expected committed quiet_audit_check, got {other:?}"),
    };
    let after_rng = session.inspect_debug();
    assert_ne!(
        after_rng.rng_state, initial_dbg.rng_state,
        "committed RNG op must advance rng_state"
    );
    let first_roll = after_rng.props["registry"]["last_probe"]
        .as_i64()
        .expect("int");
    assert!((1..=6).contains(&first_roll));
    assert_eq!(
        committed_roll_narrative,
        vec![format!("Quiet audit index reads {first_roll}.")]
    );

    // Verify deterministic replay with same seed matches bit-for-bit, and snapshot export -> restore continues identically.
    let snap = session.export_snapshot_json().expect("export snapshot");
    let mut restored = Session::new(world.clone(), 0);
    restored
        .restore_snapshot_bytes(snap.as_bytes())
        .expect("restore snapshot");
    assert_eq!(restored.inspect_debug(), session.inspect_debug());

    // Subsequent RNG draw on both live and restored sessions produces identical roll and rng_state.
    let mut live_clone = session.clone();
    let live_next = live_clone.step(act("quiet_audit_check", &[]));
    let restored_next = restored.step(act("quiet_audit_check", &[]));
    assert_eq!(live_next, restored_next);
    assert_eq!(live_clone.inspect_debug(), restored.inspect_debug());

    // 3. Stage transfer (deed_disputed still false -> trigger does NOT fire).
    let r3 = session.step(act("stage_crown_transfer", &[("record", "harbour_deed")]));
    assert!(matches!(
        r3,
        StepOutcome::Committed {
            step: DecimalU64(2),
            ended: None,
            ..
        }
    ));
    assert_eq!(
        session.inspect_debug().props["vane"]["disposition"],
        Value::Text("calm".to_owned())
    );
    assert_eq!(
        session.inspect_debug().props["vane"]["notices"],
        Value::Int(0)
    );

    // 4. Commit record -> audit_heat += 1, official_owner updated, becomes_true trigger fires ONCE.
    let r4 = session.step(act("commit_record", &[("record", "harbour_deed")]));
    match r4 {
        StepOutcome::Committed {
            step: DecimalU64(3),
            ended: None,
            narrative,
            ..
        } => {
            assert_eq!(narrative.len(), 2);
            assert_eq!(
                narrative[0],
                "Harbour Deed now officially lists Crown Trust."
            );
            assert_eq!(
                narrative[1],
                "Across the courtyard, Magistrate Vane notices the altered deed and grows suspicious."
            );
        }
        other => panic!("expected committed commit_record, got {other:?}"),
    }
    assert_eq!(
        session.inspect_debug().props["vane"]["notices"],
        Value::Int(1)
    );

    // 5. Seal ledger -> becomes_true trigger must NOT re-fire (notices stays 1); ending fires.
    let r5 = session.step(act("seal_ledger", &[]));
    match r5 {
        StepOutcome::Committed {
            step: DecimalU64(4),
            ended: Some(ref ending),
            ref narrative,
            ..
        } if ending == "disputed_seal" => {
            assert_eq!(narrative.len(), 2);
            assert_eq!(narrative[0], "You stamp the ledger closed.");
            assert_eq!(
                narrative[1],
                "The ledger closes under Magistrate Vane's scrutiny."
            );
        }
        other => panic!("expected disputed_seal ending, got {other:?}"),
    }
    assert_eq!(
        session.inspect_debug().props["vane"]["notices"],
        Value::Int(1)
    );
}

#[test]
fn scenario_c_the_witness_roomless_non_spoiler_and_symmetric() {
    let world = compile_world_bytes(&scenario_bytes("the_witness.json")).expect("compile");
    let mut session = Session::new(world, 7);

    // Step 0: claim_ferry is hidden from View; observe advertises press_alibi + innocent pair confront.
    let obs0 = session.observe().expect("observe 0");
    let serialized_obs0 = serde_json::to_string(&obs0).unwrap();
    assert!(
        !serialized_obs0.contains("Midnight Ferry") && !serialized_obs0.contains("claim_ferry"),
        "hidden claim must never leak into observation"
    );
    let confronts0: Vec<_> = obs0
        .affordances
        .iter()
        .filter(|a| a.action_id == "confront")
        .collect();
    assert_eq!(confronts0.len(), 1);
    assert_eq!(confronts0[0].bindings["a"], "claim_coat");
    assert_eq!(confronts0[0].bindings["b"], "claim_curfew");

    // 1. Attempting the advertised innocent pair refuses cleanly (invitation, not guarantee).
    let r1 = session.step(act(
        "confront",
        &[
            ("witness", "elena"),
            ("a", "claim_coat"),
            ("b", "claim_curfew"),
        ],
    ));
    assert!(matches!(r1, StepOutcome::Refused(ref r) if r.code == "no_contradiction"));
    assert_eq!(session.step_count(), 0);

    // 2. Attempting unknown claim_ferry fails allow_when (uniform player refusal; diagnostic = not_eligible).
    let r2 = session.step_with_diagnostics(act(
        "confront",
        &[
            ("witness", "elena"),
            ("a", "claim_curfew"),
            ("b", "claim_ferry"),
        ],
    ));
    assert!(matches!(r2.outcome, StepOutcome::Refused(ref r) if r.code == "action_unavailable"));
    assert_eq!(
        r2.diagnostic.as_ref().map(|d| d.code.as_str()),
        Some("not_eligible")
    );
    assert_eq!(session.step_count(), 0);

    // 3. Press Elena -> reveals claim_ferry; observe now advertises ALL THREE unordered known pairs!
    let r3 = session.step(act("press_alibi", &[("witness", "elena")]));
    assert!(matches!(
        r3,
        StepOutcome::Committed {
            step: DecimalU64(1),
            ended: None,
            ..
        }
    ));
    let obs1 = session.observe().expect("observe 1");
    let confronts1: Vec<(&str, &str)> = obs1
        .affordances
        .iter()
        .filter(|a| a.action_id == "confront")
        .map(|a| (a.bindings["a"].as_str(), a.bindings["b"].as_str()))
        .collect();
    assert_eq!(
        confronts1,
        vec![
            ("claim_coat", "claim_curfew"),
            ("claim_coat", "claim_ferry"),
            ("claim_curfew", "claim_ferry"),
        ],
        "observation must advertise all known pairs without highlighting the answer"
    );

    // 4. Confront in REVERSED order (claim_ferry vs claim_curfew) proving symmetric: true!
    let r4 = session.step(act(
        "confront",
        &[
            ("witness", "elena"),
            ("a", "claim_ferry"),
            ("b", "claim_curfew"),
        ],
    ));
    match r4 {
        StepOutcome::Committed {
            step: DecimalU64(2),
            ended: Some(ref e),
            ref narrative,
            ..
        } if e == "truth_established" => {
            assert!(narrative[0].contains("Elena falls silent."));
            assert!(narrative[0].contains("midnight ferry"));
            assert!(narrative[0].contains("stayed indoors after ten"));
        }
        other => panic!("expected truth_established ending, got {other:?}"),
    }
}

#[test]
fn scenario_d_old_mill_lock_regression_qualification() {
    let mut p = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    p.push("../../fixtures/authoring_trial/trial_world.json");
    let raw = std::fs::read(&p).expect("read trial_world.json");
    let world = compile_world_bytes(&raw).expect("compile old_mill_lock");
    assert_eq!(world.world_id(), "old_mill_lock");

    let mut session = Session::new(world.clone(), 42);

    // 1. Open sluice while lower gate is still open -> upfront authored refusal (un-tainted!).
    let r1 = session.step_with_diagnostics(act("open_sluice", &[]));
    assert!(matches!(
        r1.outcome,
        StepOutcome::Refused(ref rf) if rf.code == "lower_gate_open"
    ));
    assert_eq!(session.step_count(), 0);

    // 2. Board lock with barge_kestrel -> atomic many_to_one move to lock_basin.
    let r2 = session.step(act("board_lock", &[("vessel", "barge_kestrel")]));
    assert!(matches!(
        r2,
        StepOutcome::Committed {
            step: DecimalU64(1),
            ended: None,
            ..
        }
    ));
    assert!(
        session.inspect_debug().mutable_rels["moored_at"]
            .contains(&("barge_kestrel".to_owned(), "lock_basin".to_owned()))
    );

    // 3. Close lower gate.
    let r3 = session.step(act("close_lower_gate", &[]));
    assert!(matches!(
        r3,
        StepOutcome::Committed {
            step: DecimalU64(2),
            ended: None,
            ..
        }
    ));

    // 4. Drain sluice at water_level = 0 -> int_underflow refusal (scrubbed player refusal, exact debug code).
    let before_underflow = session.inspect_debug();
    let r4 = session.step_with_diagnostics(act("drain_sluice", &[]));
    assert!(matches!(
        r4.outcome,
        StepOutcome::Refused(ref rf) if rf.code == "action_refused"
    ));
    assert_eq!(
        r4.diagnostic.as_ref().map(|d| d.code.as_str()),
        Some("int_underflow")
    );
    assert_eq!(session.inspect_debug(), before_underflow);

    // 5-7. Fill sluice 3 times (0 -> 1 -> 2 -> 3); step 5 fires becomes_true trigger `chamber_equalized`.
    for expected_step in [3u64, 4, 5] {
        let r = session.step(act("open_sluice", &[]));
        match r {
            StepOutcome::Committed {
                step,
                ended: None,
                narrative,
                ..
            } => {
                assert_eq!(step, DecimalU64(expected_step));
                if expected_step == 5 {
                    assert!(
                        narrative.len() >= 2,
                        "step 5 must include chamber_equalized trigger narrative"
                    );
                }
            }
            other => {
                panic!("expected committed open_sluice at step {expected_step}, got {other:?}")
            }
        }
    }
    assert_eq!(
        session.inspect_debug().props["mill_lock"]["equalized"],
        Value::Bool(true)
    );

    // Verify View updates reflect equalized chamber and 1-hop moored_at reach.
    let obs_full = session.observe().expect("observe full");
    let obs_json = serde_json::to_string(&obs_full).unwrap();
    assert!(obs_json.contains("Lock Chamber"));

    // Snapshot round-trip mid-scenario preserves state and identical subsequent ending.
    let snap = session.export_snapshot_json().expect("export");
    let mut restored = Session::new(world, 0);
    restored
        .restore_snapshot_bytes(snap.as_bytes())
        .expect("restore");
    assert_eq!(restored.inspect_debug(), session.inspect_debug());

    // 8. Open sluice at max mark 3 -> int_overflow refusal with full rollback.
    let before_overflow = session.inspect_debug();
    let r8 = session.step_with_diagnostics(act("open_sluice", &[]));
    assert!(matches!(
        r8.outcome,
        StepOutcome::Refused(ref rf) if rf.code == "action_refused"
    ));
    assert_eq!(
        r8.diagnostic.as_ref().map(|d| d.code.as_str()),
        Some("int_overflow")
    );
    assert_eq!(session.inspect_debug(), before_overflow);

    // 9. Open upper gate.
    let r9 = session.step(act("open_upper_gate", &[]));
    assert!(matches!(
        r9,
        StepOutcome::Committed {
            step: DecimalU64(6),
            ended: None,
            ..
        }
    ));

    // 10. Release barge_kestrel to upper_basin -> ending `kestrel_cleared`.
    let r10 = session.step(act("release_to_upper", &[("vessel", "barge_kestrel")]));
    assert!(matches!(
        r10,
        StepOutcome::Committed {
            step: DecimalU64(7),
            ended: Some(ref e),
            ..
        } if e == "kestrel_cleared"
    ));
    assert!(
        session
            .observe()
            .expect("observe end")
            .affordances
            .is_empty()
    );
}
