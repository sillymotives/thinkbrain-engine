//! R1a qualification & conformance integration tests for `thinkbrain-core`.

use thinkbrain_core::{
    Action, DiagnosticCode, Engine, Limits, ObservationError, compile_story_bytes,
    model::FlagValue, validate_story_bytes,
};

const BEACON_STORY: &[u8] = include_bytes!("../../../fixtures/narrow_r1a/beacon_tower.json");

#[test]
fn beacon_tower_winning_route_rollback_repeats_and_observation_purity() {
    let story = compile_story_bytes(BEACON_STORY, &Limits::default()).expect("valid beacon story");
    let mut eng = Engine::new(story, 18_446_744_073_709_551_615);

    let start = eng.start();
    assert!(start.lines.iter().any(|l| l.contains("Storm Jetty")));
    assert!(start.lines.iter().any(|l| l.contains("Salt spray")));
    assert_eq!(start.turn, 0);
    assert_eq!(start.rng_state.0, u64::MAX);

    // Pure observation: hidden exit 'down' MUST NOT leak, unvisited destinations masked
    let snap0 = eng.observe();
    assert_eq!(snap0.turn, 0);
    assert_eq!(snap0.rng_seed.0, u64::MAX);
    assert!(!snap0.exits.iter().any(|e| e.id == "down"));
    assert!(snap0.exits.iter().all(|e| e.destination_name.is_none()));
    assert_eq!(eng.state().turn, 0);

    // Non-takeable item rejection
    let bollard = eng.command("take bollard").expect("turn ok");
    assert!(bollard.lines[0].contains("cannot take"));
    assert!(!eng.state().inventory.contains(&"iron_bollard".to_owned()));

    // Take Brass Crank via typed Action (same path as text command)
    let take_crank = eng
        .execute(Action::Take {
            target: "crank".to_owned(),
        })
        .expect("turn ok");
    assert!(take_crank.lines[0].contains("Brass Crank"));
    assert!(eng.state().inventory.contains(&"brass_crank".to_owned()));

    // Move north to Beacon Base; 'up' is blocked before winding hatch
    eng.command("north").expect("move north");
    assert_eq!(eng.state().current_room, "base");
    let blocked_up = eng.command("up").expect("blocked up");
    assert_eq!(eng.state().current_room, "base");
    assert!(blocked_up.lines[0].contains("latched shut"));

    // Observe reflects blocked exit identically without advancing turn
    let turn_before_obs = eng.state().turn;
    let snap_base = eng.observe();
    let up_exit = snap_base
        .exits
        .iter()
        .find(|e| e.id == "up")
        .expect("up visible");
    assert!(!up_exit.traversable);
    assert!(
        up_exit
            .blocked_reason
            .as_deref()
            .unwrap_or("")
            .contains("wind hatch")
    );
    assert_eq!(eng.state().turn, turn_before_obs);

    // Wind hatch, verify repeat idempotency, then climb up
    let wind1 = eng.command("wind hatch").expect("wind 1");
    assert!(wind1.lines[0].contains("swings open"));
    let wind2 = eng.command("wind hatch").expect("wind repeat");
    assert!(wind2.lines[0].contains("already stands open"));

    eng.command("up").expect("climb up");
    assert_eq!(eng.state().current_room, "lantern_room");

    // Deliberate atomic transaction rollback: oil == 1 < 2 -> relay_attempts & coil_charged MUST roll back!
    let fail_ignite = eng.command("ignite").expect("ignite rollback");
    assert!(fail_ignite.lines[0].contains("Not enough Lamp Oil"));
    assert!(!eng.state().ended);
    assert_eq!(eng.state().resources["oil"], 1);
    assert_eq!(eng.state().flags["relay_attempts"], FlagValue::Int(0));
    assert_eq!(eng.state().flags["coil_charged"], FlagValue::Bool(false));

    // Fetch Reserve Oil Can from Oil Storehouse, refill (+2 oil -> 3), return and ignite!
    eng.command("down").expect("down");
    eng.command("south").expect("south");
    eng.command("east").expect("east");
    assert_eq!(eng.state().current_room, "storehouse");
    eng.command("take can").expect("take oil can");
    let refill = eng.command("refill").expect("refill");
    assert!(refill.lines[0].contains("+2 oil"));
    assert_eq!(eng.state().resources["oil"], 3);
    assert!(!eng.state().inventory.contains(&"oil_can".to_owned()));

    // Repeat refill with no oil can fails cleanly
    let refill_again = eng.command("refill").expect("refill empty");
    assert!(refill_again.lines[0].contains("no reserve oil can"));

    eng.command("west").expect("west");
    eng.command("north").expect("north");
    eng.command("up").expect("up");
    let win = eng.command("ignite").expect("win ignite");
    assert!(win.ended);
    assert_eq!(win.ending_id.as_deref(), Some("beacon_lit"));
    assert!(win.lines.iter().any(|l| l.contains("Golden light blooms")));
    assert_eq!(eng.state().resources["oil"], 1);
    assert_eq!(eng.state().flags["relay_attempts"], FlagValue::Int(1));
    assert_eq!(eng.state().flags["coil_charged"], FlagValue::Bool(true));

    // Post-ending terminal reminder never advances turn or mutates state
    let ended_turn = eng.state().turn;
    let rem = eng.command("look").expect("post-end look");
    assert!(rem.ended);
    assert_eq!(eng.state().turn, ended_turn);
    assert!(rem.lines[0].contains("already shines"));

    // Built-in views work read-only even after ending; unknown view fails closed
    let status = eng.render_view("status").expect("status view");
    assert!(
        status
            .lines
            .iter()
            .any(|l| l.contains("Ended (beacon_lit)"))
    );
    assert_eq!(
        eng.render_view("nonexistent"),
        Err(ObservationError::UnknownView("nonexistent".to_owned()))
    );
    assert_eq!(eng.state().turn, ended_turn);
}

#[test]
fn typed_action_and_text_command_converge_identically() {
    let story_a = compile_story_bytes(BEACON_STORY, &Limits::default()).expect("valid");
    let story_b = story_a.clone();
    let mut eng_text = Engine::new(story_a, 777);
    let mut eng_typed = Engine::new(story_b, 777);

    eng_text.start();
    eng_typed.start();

    let text_cmds = ["look", "take crank", "north", "inspect hatch", "inventory"];
    let typed_acts = [
        Action::Look,
        Action::Take {
            target: "crank".to_owned(),
        },
        Action::Move {
            direction: "north".to_owned(),
        },
        Action::Inspect {
            target: "hatch".to_owned(),
        },
        Action::Inventory,
    ];

    for (cmd, act) in text_cmds.iter().zip(typed_acts) {
        let r1 = eng_text.command(cmd).expect("text ok");
        let r2 = eng_typed.execute(act).expect("typed ok");
        assert_eq!(r1, r2);
        assert_eq!(eng_text.state(), eng_typed.state());
        assert_eq!(eng_text.observe(), eng_typed.observe());
    }
}

#[test]
fn strict_validation_fails_closed_on_malformed_and_unsupported_stories() {
    // 1. Duplicate JSON keys rejected
    let dup = br#"{"story_schema_version": 2, "story_schema_version": 2}"#;
    let rep_dup = validate_story_bytes(dup, &Limits::default());
    assert!(!rep_dup.valid);
    assert!(rep_dup.errors[0].message.contains("duplicate"));

    // 2. Unsupported schema version
    let v99 = br#"{"story_schema_version": 99}"#;
    let rep_99 = validate_story_bytes(v99, &Limits::default());
    assert!(!rep_99.valid);
    assert_eq!(rep_99.errors[0].code, DiagnosticCode::UnsupportedSchema);

    // 3. Unsupported capability fails closed explicitly (never silently ignored)
    let mut val: serde_json::Value = serde_json::from_slice(BEACON_STORY).expect("json");
    val["capabilities"]
        .as_array_mut()
        .unwrap()
        .push(serde_json::json!("declarative_living_records_v1"));
    let raw_unsup = serde_json::to_vec(&val).unwrap();
    let rep_unsup = validate_story_bytes(&raw_unsup, &Limits::default());
    assert!(!rep_unsup.valid);
    assert!(
        rep_unsup
            .errors
            .iter()
            .any(|e| e.code == DiagnosticCode::UnsupportedCapability)
    );

    // 4. Boolean masquerading as strict integer resource bound rejected
    let mut bad_bool: serde_json::Value = serde_json::from_slice(BEACON_STORY).expect("json");
    bad_bool["resources"][0]["initial"] = serde_json::json!(true);
    let rep_bool =
        validate_story_bytes(&serde_json::to_vec(&bad_bool).unwrap(), &Limits::default());
    assert!(!rep_bool.valid);

    // 5. Oversized command safely rejected without advancing turn
    let story = compile_story_bytes(BEACON_STORY, &Limits::default()).expect("valid");
    let mut eng = Engine::new(story, 1);
    eng.start();
    let big = "a".repeat(1_025);
    let res = eng.command(&big).expect("ok");
    assert!(res.lines[0].contains("too long"));
    assert_eq!(eng.state().turn, 0);
}
