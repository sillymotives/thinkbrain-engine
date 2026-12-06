//! Mission M1b: The Relay — transactional MediaCue contract, extended Merchant's Stall
//! Secret-style experimentation, and The Relay Tape Energy-style qualification suite.

use serde_json::{Value as JsonValue, json};
use std::collections::BTreeMap;
use thinkbrain_core::{
    DecimalU64, DiagnosticCode, Event, Limits, MAX_CUE_ALT_TEXT_BYTES, MediaChannel, MediaCue,
    ObservedSection, Refusal, Session, StepOutcome, StepOutput, Value, compile_world_bytes,
    compile_world_bytes_with_limits,
};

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

fn compile_json_with_limits(v: &JsonValue, limits: Limits) -> thinkbrain_core::CompiledWorld {
    let raw = serde_json::to_vec(v).expect("serialize world json");
    compile_world_bytes_with_limits(&raw, limits)
        .unwrap_or_else(|e| panic!("compile failed: {:?}", e.diagnostics))
}

fn compile_json_err(v: &JsonValue) -> thinkbrain_core::CompileError {
    let raw = serde_json::to_vec(v).expect("serialize world json");
    compile_world_bytes(&raw).expect_err("expected compilation failure")
}

fn total_coins(session: &Session, actors: &[&str]) -> i64 {
    let dbg = session.inspect_debug();
    actors
        .iter()
        .map(|a| match dbg.props[*a]["coins"] {
            Value::Int(n) => n,
            _ => panic!("expected int coins on {a}"),
        })
        .sum()
}

// ---------------------------------------------------------------------------
// 1. Extended Merchant's Stall (Scenario 5): Secret-Style Playful Experimentation
// ---------------------------------------------------------------------------

#[test]
fn scenario_e_merchants_stall_playful_experimentation_and_cues() {
    let raw = include_bytes!("../../../fixtures/scenarios/merchants_stall.json");
    let world = compile_world_bytes(raw).expect("compile extended merchants_stall");
    let mut session = Session::new(world, 42);

    let actors = ["player", "merchant_ada", "merchant_bram", "merchant_far"];
    let initial_sum = total_coins(&session, &actors);
    assert_eq!(initial_sum, 170);

    // 1. Observation stays compact: hidden experimentation verbs (`haggle_secret`, `tinker_combine`)
    // never appear in affordances (zero affordance explosion!).
    let obs0 = session.observe().expect("observe initial");
    assert!(
        obs0.affordances
            .iter()
            .all(|a| a.action_id != "haggle_secret" && a.action_id != "tinker_combine"),
        "hidden experimentation actions must not appear in observe()"
    );
    assert_eq!(
        obs0.affordances
            .iter()
            .filter(|a| a.action_id == "ring_counter_bell")
            .count(),
        2,
        "only the 2 co-located merchants' counter bells should be advertised"
    );

    // 2. Playful scoped counter bell emits MediaCue before narrative (order=0, narrative=1),
    // then drops from observe() while remaining playable via experimentation.
    let bell1 = session.step(act("ring_counter_bell", &[("seller", "merchant_ada")]));
    assert_eq!(
        bell1.ordered_outputs(),
        vec![
            StepOutput::MediaCue(MediaCue {
                order: 0,
                asset_id: "brass_bell_ding".to_owned(),
                channel: MediaChannel::Sfx,
                alt_text: "A bright single ding rings out from Ada's counter bell.".to_owned(),
            }),
            StepOutput::Narrative {
                text: "Ada blinks at you from three feet away. \"Yes, I am right here.\""
                    .to_owned(),
            },
        ]
    );
    let obs_after_bell = session.observe().expect("observe after bell");
    assert_eq!(
        obs_after_bell
            .affordances
            .iter()
            .filter(|a| a.action_id == "ring_counter_bell")
            .count(),
        1
    );
    let bell2 = session.step(act("ring_counter_bell", &[("seller", "merchant_ada")]));
    assert!(
        matches!(bell2, StepOutcome::Committed { ref media_cues, .. } if media_cues.is_empty())
    );

    // 3. Unadvertised experimentation: haggling over Ada's non-sale ledger refuses AND discards
    // the provisional `counter_thump` MediaCue!
    let snap_before_reject = session.export_snapshot_json().expect("export");
    let bad_haggle = session.step(act(
        "haggle_secret",
        &[("seller", "merchant_ada"), ("item", "ada_ledger")],
    ));
    assert_eq!(
        bad_haggle,
        StepOutcome::Refused(Refusal {
            code: "not_for_sale".to_owned(),
            message:
                "Ada laughs and pulls Ada's Ledger back. \"Not for all the brass in the square.\""
                    .to_owned(),
        })
    );
    assert!(bad_haggle.ordered_outputs().is_empty());
    assert_eq!(
        session.export_snapshot_json().expect("export"),
        snap_before_reject
    );

    // 4. Unadvertised experimentation: haggling over Brass Lantern drops price 15 -> 12 + emits cue!
    let haggle_ok = session.step(act(
        "haggle_secret",
        &[("seller", "merchant_ada"), ("item", "brass_lantern")],
    ));
    assert_eq!(
        haggle_ok.ordered_outputs(),
        vec![
            StepOutput::MediaCue(MediaCue {
                order: 0,
                asset_id: "coin_tap".to_owned(),
                channel: MediaChannel::Sfx,
                alt_text: "Ada taps a coin against the counter with a wry grin.".to_owned(),
            }),
            StepOutput::Narrative {
                text: "Ada chuckles at your cheek and lowers Brass Lantern to 12 coins.".to_owned(),
            },
        ]
    );
    // Repeat haggle refuses cleanly
    assert!(matches!(
        session.step(act(
            "haggle_secret",
            &[("seller", "merchant_ada"), ("item", "brass_lantern")]
        )),
        StepOutcome::Refused(Refusal { ref code, .. }) if code == "already_haggled"
    ));

    // 5. Dynamic purchase now uses discounted price (12 coins), preserves exact coin conservation,
    // and emits `purse_clink` cue AFTER narrative (`order == 1`).
    let buy_lantern = session.step(act(
        "buy_item",
        &[("seller", "merchant_ada"), ("item", "brass_lantern")],
    ));
    assert_eq!(
        buy_lantern.ordered_outputs(),
        vec![
            StepOutput::Narrative {
                text: "You buy Brass Lantern from Ada for 12 coins.".to_owned(),
            },
            StepOutput::MediaCue(MediaCue {
                order: 1,
                asset_id: "purse_clink".to_owned(),
                channel: MediaChannel::Sfx,
                alt_text: "Coins clink onto Ada's brass tray.".to_owned(),
            }),
        ]
    );
    assert_eq!(
        session.inspect_debug().props["player"]["coins"],
        Value::Int(13)
    );
    assert_eq!(
        session.inspect_debug().props["merchant_ada"]["coins"],
        Value::Int(52)
    );
    assert_eq!(total_coins(&session, &actors), initial_sum);

    // 6. Move to Back Alley, buy Alley Trinket (5 coins), then perform unadvertised 2-item
    // experimentation (`tinker_combine` in reversed argument order!) -> aligns lantern + emits cue.
    assert!(matches!(
        session.step(act("move", &[("dest", "back_alley")])),
        StepOutcome::Committed { .. }
    ));
    assert!(matches!(
        session.step(act(
            "buy_item",
            &[("seller", "merchant_far"), ("item", "alley_trinket")]
        )),
        StepOutcome::Committed { .. }
    ));
    assert_eq!(total_coins(&session, &actors), initial_sum);

    let combine = session.step(act(
        "tinker_combine",
        &[("first", "alley_trinket"), ("second", "brass_lantern")],
    ));
    assert_eq!(
        combine.ordered_outputs(),
        vec![
            StepOutput::MediaCue(MediaCue {
                order: 0,
                asset_id: "lens_click".to_owned(),
                channel: MediaChannel::Sfx,
                alt_text:
                    "A crisp metallic snap as the trinket's glass lens locks onto the brass lantern."
                        .to_owned(),
            }),
            StepOutput::Narrative {
                text:
                    "The trinket's etched lens snaps right onto the Brass Lantern, casting a secret amber beam."
                        .to_owned(),
            },
        ]
    );
    let obs_final = session.observe().expect("observe final");
    match &obs_final.views[0].sections[0] {
        ObservedSection::Text { text, .. } => {
            assert!(
                text.contains("amber-lensed lantern"),
                "expected updated view text, got: {text}"
            );
        }
        other => panic!("expected text section, got {other:?}"),
    }
}

// ---------------------------------------------------------------------------
// 2. The Relay Tape (Scenario 6): Energy-Style Qualification & Snapshot Continuation
// ---------------------------------------------------------------------------

#[test]
fn scenario_f_the_relay_tape_full_qualification_and_snapshot_continuation() {
    let raw = include_bytes!("../../../fixtures/scenarios/the_relay_tape.json");
    let world = compile_world_bytes(raw).expect("compile the_relay_tape");
    assert_eq!(world.world_id(), "the_relay_tape");
    let mut session = Session::new(world.clone(), 42);

    // 1. Accessible text-only view reflects initial environmental state & empty deck occupancy.
    let obs0 = session.observe().expect("observe initial");
    match &obs0.views[0].sections[0] {
        ObservedSection::Text { text, .. } => {
            assert_eq!(
                text,
                "Location: Control Booth | Weather: squall | Power: 1/5 | Deck: empty."
            );
        }
        other => panic!("expected text section, got {other:?}"),
    }

    // 2. Contextual dialogue (first briefing) emits narrative then voice cue.
    let talk1 = session.step(act("talk_to_maren", &[]));
    assert_eq!(
        talk1.ordered_outputs(),
        vec![
            StepOutput::Narrative {
                text: "Maren taps the dim console. \"Squall knocked our relay bus down to 1. Play the Storm Log Reel so we know which breaker tripped.\"".to_owned(),
            },
            StepOutput::MediaCue(MediaCue {
                order: 1,
                asset_id: "maren_console_brief".to_owned(),
                channel: MediaChannel::Voice,
                alt_text: "Maren speaks softly above the rain drumming on the booth glass.".to_owned(),
            }),
        ]
    );

    // 3. Complete cue rollback on failed transaction (overdrive_relay emits provisional
    // `arc_surge_warn` before overflowing power_level 1+5 > 5).
    let snap_before_surge = session.export_snapshot_json().expect("export");
    let surge = session.step_with_diagnostics(act("overdrive_relay", &[]));
    assert_eq!(
        surge.outcome,
        StepOutcome::Refused(Refusal {
            code: "int_overflow".to_owned(),
            message: "The relay bus trips its surge limiter.".to_owned(),
        })
    );
    assert!(
        surge.outcome.ordered_outputs().is_empty(),
        "provisional MediaCue must be discarded on overflow rollback"
    );
    assert_eq!(
        session.export_snapshot_json().expect("export"),
        snap_before_surge
    );

    // 4. Load Storm Log Reel -> Deck becomes occupied (`rel_has_any`).
    let load1 = session.step(act("load_tape", &[("tape", "tape_storm_log")]));
    assert!(matches!(
        load1,
        StepOutcome::Committed {
            step: DecimalU64(2),
            ..
        }
    ));
    let obs_loaded = session.observe().expect("observe loaded");
    match &obs_loaded.views[0].sections[0] {
        ObservedSection::Text { text, .. } => {
            assert!(text.contains("Deck: occupied."), "got: {text}");
        }
        other => panic!("expected text section, got {other:?}"),
    }

    // 5. Play Storm Log Reel -> verifies deterministic interleaved output order [N0, C1, N1, C3].
    let play1 = session.step(act("play_tape", &[("tape", "tape_storm_log")]));
    assert_eq!(
        play1.ordered_outputs(),
        vec![
            StepOutput::Narrative {
                text: "You press PLAY on Reel Deck 4.".to_owned(),
            },
            StepOutput::MediaCue(MediaCue {
                order: 1,
                asset_id: "deck_motor_start".to_owned(),
                channel: MediaChannel::Sfx,
                alt_text: "The reel deck motor whirs up over soft tape hiss.".to_owned(),
            }),
            StepOutput::Narrative {
                text: "The storm log crackles: 'Shift 3—breaker four held until squall peak; load the calibration reel once Maren resets the bus.'".to_owned(),
            },
            StepOutput::MediaCue(MediaCue {
                order: 3,
                asset_id: "storm_log_voice".to_owned(),
                channel: MediaChannel::Voice,
                alt_text: "A recorded operator voice calmly cites breaker four over distant thunder.".to_owned(),
            }),
        ]
    );

    // 6. Contextual dialogue recall: Maren reacts to `tape_storm_log.heard == true`, resets breaker four.
    let talk2 = session.step(act("talk_to_maren", &[]));
    assert!(matches!(
        talk2,
        StepOutcome::Committed {
            step: DecimalU64(4),
            ref media_cues,
            ..
        } if media_cues.len() == 1 && media_cues[0].asset_id == "maren_breaker_reset"
    ));
    assert_eq!(
        session.inspect_debug().props["substation"]["power_level"],
        Value::Int(3)
    );

    // 7. Snapshot export -> restore -> deterministic continuation (covering RNG, relation occupancy,
    // cue rollback on occupied deck, trigger cue emission, and ending).
    let midpoint_snap = session.export_snapshot_json().expect("export midpoint");
    let mut restored = Session::new(world, 0);
    restored
        .restore_snapshot_bytes(midpoint_snap.as_bytes())
        .expect("restore midpoint snapshot");
    assert_eq!(restored.inspect_debug(), session.inspect_debug());

    let tail_events = vec![
        act("scan_frequency", &[]),
        act("move", &[("dest", "relay_bay")]),
        act("take_tape", &[("tape", "tape_calibration")]),
        act("move", &[("dest", "control_booth")]),
        // Attempting to load while Storm Log Reel occupies the deck refuses AND discards `deck_jam_click`!
        act("load_tape", &[("tape", "tape_calibration")]),
        act("eject_tape", &[("tape", "tape_storm_log")]),
        act("load_tape", &[("tape", "tape_calibration")]),
        act("play_tape", &[("tape", "tape_calibration")]),
    ];

    let mut live_outcomes = Vec::new();
    let mut restored_outcomes = Vec::new();
    for ev in tail_events {
        live_outcomes.push(session.step(ev.clone()));
        restored_outcomes.push(restored.step(ev));
    }

    // Bit-for-bit identical outcomes, cues, RNG state, and final state!
    assert_eq!(live_outcomes, restored_outcomes);
    assert_eq!(session.inspect_debug(), restored.inspect_debug());

    // Verify occupied-deck refusal discarded its provisional cue cleanly.
    assert_eq!(
        live_outcomes[4],
        StepOutcome::Refused(Refusal {
            code: "deck_occupied".to_owned(),
            message: "Reel Deck 4 already holds a reel. Eject it before loading Calibration Reel."
                .to_owned(),
        })
    );
    assert!(live_outcomes[4].ordered_outputs().is_empty());

    // Verify final step interleaved rule output + becomes_true trigger ambience cue + ending text!
    let final_outcome = live_outcomes.last().expect("final outcome");
    assert!(matches!(
        final_outcome,
        StepOutcome::Committed {
            step: DecimalU64(11),
            ended: Some(e),
            ..
        } if e == "relay_restored"
    ));
    assert_eq!(
        final_outcome.ordered_outputs(),
        vec![
            StepOutput::Narrative {
                text: "Pure calibration tones sweep through the booth as the relay locks phase."
                    .to_owned(),
            },
            StepOutput::MediaCue(MediaCue {
                order: 1,
                asset_id: "calibration_sweep".to_owned(),
                channel: MediaChannel::Sfx,
                alt_text: "A rising harmonic calibration tone settles into lock.".to_owned(),
            }),
            StepOutput::MediaCue(MediaCue {
                order: 2,
                asset_id: "relay_hum_steady".to_owned(),
                channel: MediaChannel::Ambience,
                alt_text:
                    "A warm, steady electrical hum fills Substation 4 as the relay array comes online."
                        .to_owned(),
            }),
            StepOutput::Narrative {
                text: "Green telemetry lamps cascade across the board—Substation 4 is back online."
                    .to_owned(),
            },
            StepOutput::Narrative {
                text: "Outside, the squall breaks. The coastal relay carries a steady signal once more."
                    .to_owned(),
            },
        ]
    );
}

// ---------------------------------------------------------------------------
// 3. Negative Tests: Malformed MediaCues, URLs, Commands, Channels, Alt Text
// ---------------------------------------------------------------------------

#[test]
fn media_cue_compile_time_validation_rejects_malformed_urls_channels_and_alt_text() {
    let make_cue_world = |cue_effect: JsonValue| {
        json!({
            "schema_version": "thinkbrain-core-exp-1",
            "world_id": "cue_validation",
            "kinds": { "Desk": { "properties": { "note": { "type": "text", "max_bytes": 64, "default": "" } } } },
            "entities": [{ "id": "desk", "kind": "Desk" }],
            "actions": [{
                "id": "ping",
                "label": "Ping",
                "allow_when": { "op": "true" },
                "discover_when": { "op": "true" },
                "rules": [{ "effects": [cue_effect] }]
            }]
        })
    };

    // Forbidden asset_ids: URLs, path traversal, commands, uppercase, spaces, empty, >64 bytes
    for bad_id in [
        "https://evil.example/sound.mp3",
        "file:///etc/passwd",
        "javascript:alert(1)",
        "../secret.ogg",
        "audio/beep.wav",
        "BellDing",
        "bell ding",
        "",
        &"a".repeat(65),
    ] {
        let err = compile_json_err(&make_cue_world(json!({
            "op": "emit_cue",
            "asset_id": bad_id,
            "channel": "sfx",
            "alt_text": "A chime."
        })));
        assert!(
            err.diagnostics
                .iter()
                .any(|d| d.code == DiagnosticCode::InvalidIdentifier),
            "expected InvalidIdentifier for asset_id {bad_id:?}, got {:?}",
            err.diagnostics
        );
    }

    // Forbidden channels (no scripts, HTML, URLs, host commands, unknown channels)
    for bad_channel in ["script", "html", "url", "command", "exec", "video", ""] {
        let err = compile_json_err(&make_cue_world(json!({
            "op": "emit_cue",
            "asset_id": "valid_cue",
            "channel": bad_channel,
            "alt_text": "A chime."
        })));
        assert!(
            err.diagnostics
                .iter()
                .any(|d| d.code == DiagnosticCode::InvalidSchema),
            "expected InvalidSchema for channel {bad_channel:?}, got {:?}",
            err.diagnostics
        );
    }

    // Missing, empty, whitespace-only, over-length, and control-character alt_text rejected
    let missing_alt = compile_json_err(&make_cue_world(json!({
        "op": "emit_cue",
        "asset_id": "valid_cue",
        "channel": "sfx"
    })));
    assert!(
        missing_alt
            .diagnostics
            .iter()
            .any(|d| d.code == DiagnosticCode::InvalidSchema)
    );

    for bad_alt in ["", "   ", &"a".repeat(MAX_CUE_ALT_TEXT_BYTES + 1)] {
        let err = compile_json_err(&make_cue_world(json!({
            "op": "emit_cue",
            "asset_id": "valid_cue",
            "channel": "sfx",
            "alt_text": bad_alt
        })));
        assert!(
            err.diagnostics
                .iter()
                .any(|d| d.code == DiagnosticCode::OutOfBounds),
            "expected OutOfBounds for alt_text len={}, got {:?}",
            bad_alt.len(),
            err.diagnostics
        );
    }

    for ctrl_alt in ["bell\x07chime", "line1\nline2", "null\x00byte"] {
        let err = compile_json_err(&make_cue_world(json!({
            "op": "emit_cue",
            "asset_id": "valid_cue",
            "channel": "sfx",
            "alt_text": ctrl_alt
        })));
        assert!(
            err.diagnostics
                .iter()
                .any(|d| d.code == DiagnosticCode::InvalidSchema),
            "expected InvalidSchema for control char alt_text {ctrl_alt:?}, got {:?}",
            err.diagnostics
        );
    }

    // Extra keys (e.g. arbitrary URL or host directive) rejected strictly
    let extra_key = compile_json_err(&make_cue_world(json!({
        "op": "emit_cue",
        "asset_id": "valid_cue",
        "channel": "sfx",
        "alt_text": "A chime.",
        "url": "https://evil.example/sound.mp3"
    })));
    assert!(
        extra_key
            .diagnostics
            .iter()
            .any(|d| d.code == DiagnosticCode::InvalidSchema)
    );
}

// ---------------------------------------------------------------------------
// 4. Negative Tests: Cue Count & Byte Budgets, Tainted Rollback, Blank Template
// ---------------------------------------------------------------------------

#[test]
fn media_cue_runtime_budgets_rollback_and_blank_template_rejection() {
    let world = json!({
        "schema_version": "thinkbrain-core-exp-1",
        "world_id": "cue_budgets",
        "kinds": {
            "Rig": {
                "properties": {
                    "count": {
                        "type": "int",
                        "default": 0,
                        "min": 0,
                        "max": 1,
                        "overflow_policy": "reject",
                        "overflow_text": "Rig saturated."
                    },
                    "label": { "type": "text", "max_bytes": 600, "default": "" }
                }
            }
        },
        "entities": [
            { "id": "rig", "kind": "Rig", "props": { "label": "   " } },
            { "id": "big_rig", "kind": "Rig", "props": { "label": "x".repeat(550) } }
        ],
        "actions": [
            {
                "id": "emit_three_cues",
                "label": "Emit three",
                "allow_when": { "op": "true" },
                "discover_when": { "op": "true" },
                "rules": [{
                    "effects": [
                        { "op": "adjust_int", "entity": "rig", "prop": "count", "delta": 1 },
                        { "op": "emit_cue", "asset_id": "cue_one", "channel": "sfx", "alt_text": "First cue." },
                        { "op": "emit_cue", "asset_id": "cue_two", "channel": "music", "alt_text": "Second cue." },
                        { "op": "emit_cue", "asset_id": "cue_three", "channel": "image", "alt_text": "Third cue." }
                    ]
                }]
            },
            {
                "id": "tainted_cue_then_overflow",
                "label": "Tainted rollback",
                "allow_when": { "op": "true" },
                "discover_when": { "op": "true" },
                "rules": [{
                    "effects": [
                        { "op": "roll_int", "entity": "rig", "prop": "count", "min": 1, "max": 1 },
                        { "op": "emit_cue", "asset_id": "cue_ghost", "channel": "sfx", "alt_text": "Should never leak." },
                        { "op": "adjust_int", "entity": "rig", "prop": "count", "delta": 5 }
                    ]
                }]
            },
            {
                "id": "blank_rendered_alt",
                "label": "Blank alt",
                "allow_when": { "op": "true" },
                "discover_when": { "op": "true" },
                "rules": [{
                    "effects": [
                        { "op": "adjust_int", "entity": "rig", "prop": "count", "delta": 1 },
                        { "op": "emit_cue", "asset_id": "cue_blank", "channel": "sfx", "alt_text": "{rig.label}" }
                    ]
                }]
            },
            {
                "id": "oversize_rendered_alt",
                "label": "Oversize alt",
                "allow_when": { "op": "true" },
                "discover_when": { "op": "true" },
                "rules": [{
                    "effects": [
                        { "op": "adjust_int", "entity": "rig", "prop": "count", "delta": 1 },
                        { "op": "emit_cue", "asset_id": "cue_big", "channel": "sfx", "alt_text": "{big_rig.label}" }
                    ]
                }]
            }
        ]
    });

    // 1. Cue count limit (`max_media_cues_step = 2`) catches 3rd cue, rolls back `count`, releases 0 cues!
    let count_limits = Limits {
        max_media_cues_step: 2,
        ..Limits::default()
    };
    let mut s_count = Session::new(compile_json_with_limits(&world, count_limits), 9);
    let snap0 = s_count.export_snapshot_json().expect("export");
    let r_count = s_count.step_with_diagnostics(act("emit_three_cues", &[]));
    assert!(matches!(
        r_count.outcome,
        StepOutcome::BudgetExceeded { .. }
    ));
    assert!(r_count.outcome.ordered_outputs().is_empty());
    assert_eq!(s_count.export_snapshot_json().expect("export"), snap0);

    // 2. Output byte budget (`max_narrative_bytes = 35`) accounts for cue asset_id + channel + alt_text!
    let byte_limits = Limits {
        max_narrative_bytes: 35,
        ..Limits::default()
    };
    let mut s_bytes = Session::new(compile_json_with_limits(&world, byte_limits), 9);
    let r_bytes = s_bytes.step_with_diagnostics(act("emit_three_cues", &[]));
    assert!(matches!(
        r_bytes.outcome,
        StepOutcome::BudgetExceeded { .. }
    ));
    assert!(r_bytes.outcome.ordered_outputs().is_empty());
    assert_eq!(s_bytes.inspect_debug().props["rig"]["count"], Value::Int(0));

    // 3. Tainted RNG + MediaCue + overflow: rolls back state AND RNG, discards cue, scrubs refusal!
    let mut s_taint = Session::new(compile_json_with_limits(&world, Limits::default()), 9);
    let before_taint = s_taint.export_snapshot_json().expect("export");
    let r_taint = s_taint.step_with_diagnostics(act("tainted_cue_then_overflow", &[]));
    assert_eq!(
        r_taint.outcome,
        StepOutcome::Refused(Refusal {
            code: "action_refused".to_owned(),
            message: "That action could not be completed.".to_owned(),
        })
    );
    assert_eq!(
        r_taint.diagnostic.as_ref().map(|d| d.code.as_str()),
        Some("int_overflow")
    );
    assert!(r_taint.outcome.ordered_outputs().is_empty());
    assert_eq!(
        s_taint.export_snapshot_json().expect("export"),
        before_taint
    );

    // 4. Runtime template rendering whitespace-only alt_text fails closed and rolls back!
    let r_blank = s_taint.step_with_diagnostics(act("blank_rendered_alt", &[]));
    assert_eq!(
        r_blank.outcome,
        StepOutcome::Refused(Refusal {
            code: "action_refused".to_owned(),
            message: "That action could not be completed.".to_owned(),
        })
    );
    assert_eq!(
        r_blank.diagnostic.as_ref().map(|d| d.code.as_str()),
        Some("invalid_media_cue_alt_text")
    );
    assert_eq!(
        s_taint.export_snapshot_json().expect("export"),
        before_taint
    );

    // 5. Runtime template rendering > 512 bytes alt_text fails with BudgetExceeded and rolls back!
    let r_big = s_taint.step_with_diagnostics(act("oversize_rendered_alt", &[]));
    assert!(matches!(r_big.outcome, StepOutcome::BudgetExceeded { .. }));
    assert!(r_big.outcome.ordered_outputs().is_empty());
    assert_eq!(
        s_taint.export_snapshot_json().expect("export"),
        before_taint
    );
}
