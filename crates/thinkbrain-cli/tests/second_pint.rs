//! Second Pint: independent expected outcomes from the pinned Python conformance slice.
use std::io::Write;
use std::path::PathBuf;
use std::process::{Command, Output, Stdio};
use thinkbrain_core::{Event, Limits, Session, StepOutcome, compile_world_bytes_with_limits};

fn fixture(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/second_pint")
        .join(name)
}

fn cli(subcommand: &str) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_thinkbrain"));
    command.args([subcommand, "--admission", "expanded"]);
    command
}

fn compile_secret(bytes: &[u8]) -> thinkbrain_core::CompiledWorld {
    compile_world_bytes_with_limits(bytes, Limits::expanded()).unwrap()
}

fn core() -> Vec<u8> {
    let output = cli("compile")
        .arg(fixture("secret.json"))
        .arg("--emit-core")
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    output.stdout
}

fn event(id: &str, bindings: &[(&str, &str)]) -> Event {
    Event::PlayerAction {
        action_id: id.to_owned(),
        bindings: bindings
            .iter()
            .map(|(name, value)| ((*name).to_owned(), (*value).to_owned()))
            .collect(),
    }
}

fn play(input: &str) -> String {
    play_with_sidecar(input, "aliases.json")
}

fn play_with_sidecar(input: &str, sidecar: &str) -> String {
    let mut child = cli("play-text")
        .arg(fixture("secret.json"))
        .arg("--aliases")
        .arg(fixture(sidecar))
        .args(["--seed", "42"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(input.as_bytes())
        .unwrap();
    let Output {
        status,
        stdout,
        stderr,
    } = child.wait_with_output().unwrap();
    assert!(status.success(), "{}", String::from_utf8_lossy(&stderr));
    let transcript = String::from_utf8(stdout).unwrap();
    assert!(!transcript.contains("Limit:"), "{transcript}");
    assert!(!transcript.contains("Observation could not be displayed."));
    transcript
}

fn contains_all(text: &str, needles: &[&str]) {
    for needle in needles {
        assert!(text.contains(needle), "missing {needle:?}: {text}");
    }
}

const WIN: &str = "drink\nnorth\ntake torch\nuse key\nnorth\npound chest\ntake sword\nsouth\nwest\nsouth\neast\nfight raiders\ntake treasure\n";

#[test]
fn complete_treasure_route_and_principal_deaths() {
    let win = play(WIN);
    contains_all(
        &win,
        &[
            "One drink, one favour",
            "The iron door groans open",
            "pound it like a gorilla",
            "raiders leap",
            "very tense picnic",
            "You win.",
            "The adventure has ended.",
        ],
    );
    assert!(!win.contains("Command not understood."));
    for (script, needle) in [
        ("drink\nnorth\ntake coin\nsouth\ndrink\n", "A second drink"),
        (
            "drink\nnorth\nuse key\nnorth\n",
            "The cave is black as a grave.",
        ),
        (
            "drink\nnorth\ntake torch\nuse key\nnorth\nuse torch\n",
            "smoke and darkness",
        ),
        ("east\nfight raiders\n", "They cut you down"),
        ("fight bartender\n", "bar towel"),
    ] {
        let text = play(script);
        contains_all(&text, &[needle, "The adventure has ended."]);
        assert!(!text.contains("Command not understood."));
    }
}

#[test]
fn blocked_moves_and_treasure_attempts_are_atomic() {
    let bytes = core();
    assert_eq!(bytes, core());
    let world = compile_secret(&bytes);
    let mut session = Session::new(world, 42);
    assert!(matches!(
        session.step(event("move", &[("exit", "tavern_north")])),
        StepOutcome::Committed { .. }
    ));
    let before = session.export_snapshot_json().unwrap();
    let blocked = session.step(event("move", &[("exit", "cellar_east")]));
    assert!(matches!(blocked, StepOutcome::Refused(r) if r.message.contains("need the key")));
    assert_eq!(before, session.export_snapshot_json().unwrap());
    assert!(matches!(
        session.step(event("move", &[("exit", "cellar_south")])),
        StepOutcome::Committed { .. }
    ));
    assert!(matches!(
        session.step(event("move", &[("exit", "tavern_east")])),
        StepOutcome::Committed { .. }
    ));
    let before = session.export_snapshot_json().unwrap();
    let guarded = session.step(event("take", &[("item", "hidden_treasure")]));
    assert!(
        matches!(guarded, StepOutcome::Refused(r) if r.message.contains("Deal with them first"))
    );
    assert_eq!(before, session.export_snapshot_json().unwrap());
}

#[test]
fn optional_experiments_do_not_advertise_or_probe_absent_targets() {
    let initial = play("speak kai\nunknown command\nq\n");
    assert_eq!(initial.matches("Command not understood.").count(), 2);
    assert!(!initial.contains("Committed step"));
    assert!(!initial.contains("Lick"));
    let text = play(
        "steal from bartender\nsteal from bartender\nspeak bartender\n\
         north\ntake torch\nsouth\nuse torch on bartender\ndrink bartender\nq\n",
    );
    contains_all(
        &text,
        &[
            "I was WEARING that",
            "You already stole his left boot",
            "My boot.",
            "freezing for twenty years",
            "you want a straw?",
        ],
    );
    assert!(!text.contains("Command not understood."));
}

const CURIOSITY: &str = "inspect chair\nlick wall\npet bartender\n\
north\ninspect cask\nkick wall\nsit on stairs\nsouth\neast\ninspect tree\nlick mud\n";

#[test]
fn curiosity_reveal_and_both_endings() {
    let prefix = play(&format!("{CURIOSITY}look\nq\n"));
    assert!(!prefix.contains("statistically interesting"));
    let reveal = play(&format!("{CURIOSITY}west\nspeak kai\nspeak kai\nq\n"));
    contains_all(
        &reveal,
        &["statistically interesting", "Observe. Advise when asked."],
    );
    assert!(!reveal.contains("Command not understood."));
    for (choice, expected) in [
        ("leave", "You leave with the relic."),
        ("leave with kai", "Further research, then."),
    ] {
        let text = play(&format!(
            "{CURIOSITY}west\nspeak kai\nspeak kai\n{WIN}{choice}\n"
        ));
        contains_all(
            &text,
            &[
                expected,
                "You can: leave or leave with kai.",
                "The adventure has ended.",
            ],
        );
        assert!(!text.contains("Command not understood."));
    }
}

#[test]
fn deterministic_replay_through_restore_includes_wandering() {
    let bytes = core();
    let world = compile_secret(&bytes);
    let mut a = Session::new(world.clone(), 42);
    let mut b = Session::new(world, 42);
    let events = [
        event("inspect", &[("target", "chair")]),
        event("lick", &[("target", "tavern_wall")]),
        event("pet", &[("target", "bartender")]),
        event("move", &[("exit", "tavern_north")]),
        event("inspect", &[("target", "cask")]),
        event("kick", &[("target", "cellar_wall")]),
        event("sit", &[("target", "stairs")]),
        event("move", &[("exit", "cellar_south")]),
        event("move", &[("exit", "tavern_east")]),
        event("inspect", &[("target", "tree")]),
        event("lick", &[("target", "mud")]),
        event("move", &[("exit", "forest_west")]),
        event("move", &[("exit", "tavern_north")]),
        event("move", &[("exit", "cellar_south")]),
        event("move", &[("exit", "tavern_east")]),
    ];
    for e in events {
        let expected = a.step(e.clone());
        assert!(matches!(expected, StepOutcome::Committed { .. }));
        assert_eq!(expected, b.step(e));
        assert_eq!(a.observe().unwrap(), b.observe().unwrap());
        let snapshot = a.export_snapshot_json().unwrap();
        assert_eq!(snapshot, b.export_snapshot_json().unwrap());
        b.restore_snapshot_bytes(snapshot.as_bytes()).unwrap();
    }
    let state = saved_state(&a);
    assert_eq!(state["props"]["player"]["kai_introduced"], true);
    assert_eq!(state["props"]["player"]["kai_moves"], "3");
}

fn production_inventory() -> serde_json::Value {
    serde_json::from_str(include_str!(
        "../../../fixtures/last_orders/production_inventory.json"
    ))
    .unwrap()
}

fn room_text(session: &Session) -> String {
    let observation = session.observe().unwrap();
    let view = observation
        .views
        .iter()
        .find(|view| view.id == "scene")
        .unwrap();
    view.sections
        .iter()
        .filter_map(|section| match section {
            thinkbrain_core::ObservedSection::Text { text, .. } => Some(text.as_str()),
            _ => None,
        })
        .collect::<Vec<_>>()
        .join("\n")
}

#[test]
fn last_orders_production_metadata_and_topology() {
    let inventory = production_inventory();
    let authored: serde_json::Value =
        serde_json::from_slice(&std::fs::read(fixture("secret.json")).unwrap()).unwrap();
    assert_eq!(authored["world_id"], "secret_last_orders");
    let entities = authored["core"]["entities"].as_array().unwrap();
    let edges = authored["core"]["initial_relations"].as_array().unwrap();
    let session = Session::new(compile_secret(&core()), 42);
    let snapshot = saved_state(&session);
    for (kind, group, count) in [
        ("Room", "rooms", 5),
        ("Item", "items", 9),
        ("Character", "characters", 4),
    ] {
        let mut seen = 0;
        for entity in entities.iter().filter(|entity| entity["kind"] == kind) {
            let id = entity["id"].as_str().unwrap();
            for prop in ["name", "description"] {
                assert_eq!(
                    snapshot["props"][id][prop], inventory[group][id][prop],
                    "{kind} {id}.{prop}"
                );
            }
            seen += 1;
        }
        assert_eq!(seen, count);
    }
    assert_eq!(inventory["items"].as_object().unwrap().len(), 10);
    assert_eq!(inventory["characters"].as_object().unwrap().len(), 5);
    let mut exit_count = 0;
    for (room, spec) in inventory["rooms"].as_object().unwrap() {
        for (direction, destination) in spec["exits"].as_object().unwrap() {
            let matches: Vec<_> = entities
                .iter()
                .filter(|entity| {
                    entity["kind"] == "Exit"
                        && entity["props"]["name"] == direction.as_str()
                        && edges.iter().any(|edge| {
                            edge["rel"] == "exit_from"
                                && edge["from"] == entity["id"]
                                && edge["to"] == room.as_str()
                        })
                        && edges.iter().any(|edge| {
                            edge["rel"] == "exit_to"
                                && edge["from"] == entity["id"]
                                && edge["to"] == *destination
                        })
                })
                .collect();
            assert_eq!(matches.len(), 1, "{room} {direction}");
            exit_count += 1;
        }
    }
    assert_eq!(exit_count, 8);
    assert_eq!(
        entities
            .iter()
            .filter(|entity| entity["kind"] == "Exit")
            .count(),
        exit_count
    );
}

#[test]
fn last_orders_observation_owns_contextual_room_prose() {
    let inventory = production_inventory();
    let world = compile_secret(&core());
    let mut session = Session::new(world, 42);
    let tavern = inventory["rooms"]["tavern"]["description"]
        .as_str()
        .unwrap();
    let cellar = inventory["rooms"]["root_cellar"]["description"]
        .as_str()
        .unwrap();
    assert!(room_text(&session).contains(tavern));
    for e in [
        event("drink", &[]),
        event("move", &[("exit", "tavern_north")]),
    ] {
        assert!(matches!(session.step(e), StepOutcome::Committed { .. }));
    }
    assert!(room_text(&session).contains(cellar));
    assert!(matches!(
        session.step(event("take", &[("item", "torch")])),
        StepOutcome::Committed { .. }
    ));
    assert!(room_text(&session).contains("One torch bracket is conspicuously empty."));
    assert!(matches!(
        session.step(event("use_key", &[("item", "old_key")])),
        StepOutcome::Committed { .. }
    ));
    assert!(
        room_text(&session).contains(
            inventory["rooms"]["cave_entrance"]["description"]
                .as_str()
                .unwrap()
        )
    );
    assert!(matches!(
        session.step(event("move", &[("exit", "mouth_west")])),
        StepOutcome::Committed { .. }
    ));
    let text = room_text(&session);
    assert!(text.contains("the iron door stands open to the east"));
    assert!(text.contains("One torch bracket is conspicuously empty."));
    assert!(!text.contains("a locked iron door waits"));
    assert!(matches!(
        session.step(event("move", &[("exit", "cellar_south")])),
        StepOutcome::Committed { .. }
    ));
    assert!(matches!(
        session.step(event(
            "use_on",
            &[("item", "torch"), ("target", "bartender")]
        )),
        StepOutcome::Committed { .. }
    ));
    assert!(
        room_text(&session)
            .contains("Smoke hangs under the rafters and the room smells strongly of hot wool.")
    );
    let transcript = play("drink\nnorth\ntake torch\nuse key\nwest\nsouth\nq\n");
    contains_all(
        &transcript,
        &[
            "the iron door stands open to the east",
            "One torch bracket is conspicuously empty.",
        ],
    );
    assert!(!transcript.contains("Command not understood."));
}

fn committed_lines(session: &mut Session, action: &str, bindings: &[(&str, &str)]) -> String {
    match session.step(event(action, bindings)) {
        StepOutcome::Committed { narrative, .. } => narrative.join("\n"),
        outcome => panic!("expected committed {action}: {outcome:?}"),
    }
}

fn last_orders_session() -> Session {
    Session::new(compile_secret(&core()), 42)
}

/// The saved state with `props` expanded to every effective value. A sparse snapshot stores only
/// deviations from the world's defaults, so "player.coins is 0" is the *absence* of a key there;
/// these tests assert gameplay state, so they read the effective value (typed `{type,value}` from
/// `inspect_debug`, flattened to the plain JSON the assertions already use).
fn saved_state(session: &Session) -> serde_json::Value {
    let mut state: serde_json::Value =
        serde_json::from_str(&session.export_snapshot_json().unwrap()).unwrap();
    let effective = serde_json::to_value(session.inspect_debug()).unwrap();
    let mut props = serde_json::Map::new();
    for (entity, slots) in effective["props"].as_object().unwrap() {
        let flat: serde_json::Map<String, serde_json::Value> = slots
            .as_object()
            .unwrap()
            .iter()
            .map(|(name, typed)| (name.clone(), typed["value"].clone()))
            .collect();
        props.insert(entity.clone(), serde_json::Value::Object(flat));
    }
    state["props"] = serde_json::Value::Object(props);
    state
}

fn assert_refusal(session: &mut Session, action: &str, text: &str) {
    let before = session.export_snapshot_json().unwrap();
    assert!(matches!(
        session.step(event(action, &[])),
        StepOutcome::Refused(r) if r.message.contains(text)
    ));
    assert_eq!(before, session.export_snapshot_json().unwrap());
}

#[test]
fn last_orders_map_purchase_is_atomic_and_spoiler_safe() {
    let mut session = last_orders_session();
    assert_refusal(&mut session, "read_map", "You do not have a map");
    assert_refusal(&mut session, "buy_map", "Buy a drink first");
    committed_lines(&mut session, "drink", &[]);
    assert_refusal(
        &mut session,
        "buy_map",
        "Maps remain tragically non-charitable",
    );
    committed_lines(&mut session, "move", &[("exit", "tavern_north")]);
    assert_refusal(&mut session, "buy_map", "There is nobody here selling maps");
    committed_lines(&mut session, "take", &[("item", "cellar_coin")]);
    let arrival = committed_lines(&mut session, "move", &[("exit", "cellar_south")]);
    assert!(arrival.contains("...or a map."));
    assert_eq!(
        saved_state(&session)["props"]["player"]["map_offer_made"],
        true
    );
    let purchase = committed_lines(&mut session, "buy_map", &[]);
    assert!(purchase.contains("badly folded map"));
    let snapshot = saved_state(&session);
    assert_eq!(snapshot["props"]["player"]["coins"], "0");
    assert!(
        snapshot["rels"]["contained_in"]
            .as_array()
            .unwrap()
            .contains(&serde_json::json!(["crumpled_map", "player"]))
    );
    assert_refusal(&mut session, "buy_map", "already bought the map");
    assert_refusal(&mut session, "drink", "no coin");
    let early = committed_lines(&mut session, "read_map", &[]);
    contains_all(
        &early,
        &["Crumpled Map:", "[Tavern]", "[Root Cellar]", "[?]"],
    );
    for hidden in ["Cave Entrance", "Cave Chamber", "Forest Path", "Treasure"] {
        assert!(!early.contains(hidden), "{early}");
    }
    let after = saved_state(&session);
    for field in ["props", "rels", "rng_state", "rng_seed", "ended"] {
        assert_eq!(snapshot[field], after[field], "{field}");
    }
    committed_lines(&mut session, "move", &[("exit", "tavern_north")]);
    committed_lines(&mut session, "take", &[("item", "torch")]);
    committed_lines(&mut session, "use_key", &[("item", "old_key")]);
    let deeper = committed_lines(&mut session, "read_map", &[]);
    assert!(deeper.contains("[Cave Entrance]"));
    assert!(!deeper.contains("Cave Chamber"));
    assert!(!deeper.contains("Treasure"));
}

#[test]
fn last_orders_bribe_once_and_three_coin_economy() {
    let mut session = last_orders_session();
    committed_lines(&mut session, "move", &[("exit", "tavern_east")]);
    let before = session.export_snapshot_json().unwrap();
    let first = committed_lines(&mut session, "move", &[("exit", "forest_west")]);
    assert!(first.contains("fuck off professionally"));
    assert!(!first.contains("...or a map."));
    let paid = session.export_snapshot_json().unwrap();
    session.restore_snapshot_bytes(before.as_bytes()).unwrap();
    assert_eq!(
        first,
        committed_lines(&mut session, "move", &[("exit", "forest_west")])
    );
    assert_eq!(paid, session.export_snapshot_json().unwrap());
    session.restore_snapshot_bytes(paid.as_bytes()).unwrap();
    assert_eq!(saved_state(&session)["props"]["player"]["coins"], "2");
    committed_lines(&mut session, "move", &[("exit", "tavern_east")]);
    let repeat = committed_lines(&mut session, "move", &[("exit", "forest_west")]);
    assert!(!repeat.contains("fuck off professionally"));
    assert_eq!(saved_state(&session)["props"]["player"]["coins"], "2");
    committed_lines(&mut session, "move", &[("exit", "tavern_north")]);
    committed_lines(&mut session, "take", &[("item", "cellar_coin")]);
    assert_eq!(saved_state(&session)["props"]["player"]["coins"], "3");
    committed_lines(&mut session, "move", &[("exit", "cellar_south")]);
    let drink = committed_lines(&mut session, "drink", &[]);
    assert!(drink.contains("...or a map."));
    assert_eq!(saved_state(&session)["props"]["player"]["coins"], "2");
    committed_lines(&mut session, "buy_map", &[]);
    let end = committed_lines(&mut session, "drink_chai", &[]);
    assert!(end.contains("Chai does not exempt you from the sign."));
    let state = saved_state(&session);
    assert_eq!(state["props"]["player"]["coins"], "0");
    assert_eq!(state["ended"], "second_drink");
}

#[test]
fn last_orders_chai_and_retreat_aliases() {
    let transcript = play("buy chai latte\neast\nturn back\nbuy map\nmap\nq\n");
    contains_all(
        &transcript,
        &[
            "Fine. We diversify.",
            "One drink, one favour.",
            "fuck off professionally",
            "...or a map.",
            "badly folded map",
            "Crumpled Map:",
            "[Forest Path]",
        ],
    );
    assert!(!transcript.contains("Command not understood."));
    let mut session = last_orders_session();
    committed_lines(&mut session, "drink_chai", &[]);
    let state = saved_state(&session);
    assert_eq!(state["props"]["player"]["drinks_bought"], "1");
    assert_eq!(state["props"]["player"]["coins"], "0");
    assert!(
        state["rels"]["contained_in"]
            .as_array()
            .unwrap()
            .contains(&serde_json::json!(["old_key", "player"]))
    );
    assert_refusal(&mut session, "drink_chai", "no coin");
    committed_lines(&mut session, "move", &[("exit", "tavern_north")]);
    assert_refusal(&mut session, "drink_chai", "nobody here making chai lattes");
}

fn assert_dance_key(session: &Session, expected: bool) {
    let state = saved_state(session);
    let owns_key = state["rels"]["contained_in"]
        .as_array()
        .unwrap()
        .contains(&serde_json::json!(["old_key", "player"]));
    assert_eq!(owns_key, expected);
}

#[test]
fn last_orders_dance_all_six_orders_and_restore() {
    let world = compile_secret(&core());
    for moves in [
        ["dance", "jig", "boogie"],
        ["dance", "boogie", "jig"],
        ["jig", "dance", "boogie"],
        ["jig", "boogie", "dance"],
        ["boogie", "dance", "jig"],
        ["boogie", "jig", "dance"],
    ] {
        let mut session = Session::new(world.clone(), 42);
        let challenge = committed_lines(&mut session, "challenge_bartender_dance", &[]);
        assert!(challenge.contains("dance, jig, and boogie"));
        assert_dance_key(&session, false);
        let first = committed_lines(&mut session, moves[0], &[]);
        assert!(first.contains("1 of 3 distinct moves"));
        let repeated = committed_lines(&mut session, moves[0], &[]);
        assert!(repeated.contains("three DIFFERENT moves"));
        assert!(
            committed_lines(&mut session, "challenge_bartender_dance", &[])
                .contains("already duelling")
        );
        let second = committed_lines(&mut session, moves[1], &[]);
        assert!(second.contains("2 of 3 distinct moves"));
        assert_dance_key(&session, false);
        let before = session.export_snapshot_json().unwrap();
        let victory = committed_lines(&mut session, moves[2], &[]);
        contains_all(&victory, &["You win", "cellar key"]);
        let after = session.export_snapshot_json().unwrap();
        session.restore_snapshot_bytes(before.as_bytes()).unwrap();
        assert_eq!(victory, committed_lines(&mut session, moves[2], &[]));
        assert_eq!(after, session.export_snapshot_json().unwrap());
        let state = saved_state(&session);
        assert_eq!(state["props"]["player"]["coins"], "1");
        assert_eq!(state["props"]["player"]["drinks_bought"], "0");
        assert_eq!(state["props"]["player"]["bartender_defeated"], true);
        assert_eq!(state["props"]["player"]["bartender_hostile"], false);
        assert_eq!(state["props"]["player"]["bartender_key_given"], true);
        assert_eq!(state["props"]["player"]["sword_taken"], false);
        assert_eq!(state["props"]["bartender"]["duel_won"], true);
        assert_eq!(state["props"]["bartender"]["duel_open"], false);
        assert!(state["ended"].is_null());
        assert_dance_key(&session, true);
        committed_lines(&mut session, "move", &[("exit", "tavern_north")]);
        committed_lines(&mut session, "use_key", &[("item", "old_key")]);
        assert_eq!(saved_state(&session)["props"]["player"]["lock_open"], true);
    }
}

#[test]
fn last_orders_dance_aliases_and_context() {
    let transcript = play(
        "threaten bartender\ndance\njig\nboogie\n\
         challenge the barkeep to dance off\ndance a jig\njig\n\
         north\nboogie\nsouth\nboogie with bartender\ndance\n\
         challenge bartender to a dance-off\ndance\nspeak bartender\n\
         inspect bartender\nask bartender for key\nfight bartender\nq\n",
    );
    contains_all(
        &transcript,
        &[
            "fight bartender",
            "1 of 3 distinct moves",
            "three DIFFERENT moves",
            "2 of 3 distinct moves",
            "You win",
            "One public humiliation",
            "encore",
            "Dancing has been banned",
            "spiritually outdanced",
            "already gave you the key",
            "surrendered after your dance-off",
        ],
    );
    assert!(!transcript.contains("Command not understood."));
    assert!(!transcript.contains("The adventure has ended."));

    let mut session = last_orders_session();
    for action in ["threaten_bartender", "dance", "jig", "boogie"] {
        committed_lines(&mut session, action, &[]);
    }
    assert_dance_key(&session, false);
    assert_eq!(
        saved_state(&session)["props"]["bartender"]["duel_open"],
        false
    );
    committed_lines(&mut session, "move", &[("exit", "tavern_north")]);
    let response = committed_lines(&mut session, "challenge_bartender_dance", &[]);
    assert!(response.contains("not here"));
    assert_eq!(
        saved_state(&session)["props"]["bartender"]["duel_open"],
        false
    );
    assert_dance_key(&session, false);
}

#[test]
fn last_orders_dance_and_commerce_or_combat_remain_distinct() {
    let world = compile_secret(&core());
    for drink_first in [false, true] {
        let mut session = Session::new(world.clone(), 42);
        if drink_first {
            committed_lines(&mut session, "drink", &[]);
        }
        committed_lines(&mut session, "challenge_bartender_dance", &[]);
        for action in ["dance", "jig"] {
            committed_lines(&mut session, action, &[]);
        }
        let win = committed_lines(&mut session, "boogie", &[]);
        if drink_first {
            assert!(win.contains("already have my key"));
        } else {
            let drink = committed_lines(&mut session, "drink", &[]);
            assert!(drink.contains("already have my cellar key"));
        }
        assert_dance_key(&session, true);
        let state = saved_state(&session);
        assert_eq!(state["props"]["player"]["drinks_bought"], "1");
        assert_eq!(state["props"]["player"]["coins"], "0");
        assert_eq!(
            state["rels"]["contained_in"]
                .as_array()
                .unwrap()
                .iter()
                .filter(|edge| **edge == serde_json::json!(["old_key", "player"]))
                .count(),
            1
        );
        let response = committed_lines(&mut session, "fight", &[("target", "bartender")]);
        assert!(response.contains("dance-off"));
        assert!(saved_state(&session)["ended"].is_null());
    }

    let mut session = Session::new(world, 42);
    committed_lines(&mut session, "challenge_bartender_dance", &[]);
    committed_lines(&mut session, "dance", &[]);
    let fatal = committed_lines(&mut session, "fight", &[("target", "bartender")]);
    assert!(fatal.contains("bar towel"));
    assert_eq!(saved_state(&session)["ended"], "bartender");
    assert_dance_key(&session, false);
}

#[test]
fn last_orders_sword_victory_cancels_pending_dance_duel() {
    let mut session = last_orders_session();
    committed_lines(&mut session, "challenge_bartender_dance", &[]);
    committed_lines(&mut session, "dance", &[]);
    committed_lines(&mut session, "drink", &[]);
    committed_lines(&mut session, "move", &[("exit", "tavern_north")]);
    committed_lines(&mut session, "take", &[("item", "torch")]);
    committed_lines(&mut session, "use_key", &[("item", "old_key")]);
    committed_lines(&mut session, "move", &[("exit", "mouth_north")]);
    committed_lines(&mut session, "pound_chest", &[]);
    committed_lines(&mut session, "take", &[("item", "sword")]);
    for exit in ["den_south", "mouth_west", "cellar_south"] {
        committed_lines(&mut session, "move", &[("exit", exit)]);
    }
    let before = saved_state(&session);
    assert_eq!(before["props"]["bartender"]["duel_open"], true);
    assert_eq!(before["props"]["player"]["sword_taken"], true);
    let response = committed_lines(&mut session, "fight", &[("target", "bartender")]);
    assert!(response.contains("Sword meets chair."));
    let state = saved_state(&session);
    assert_eq!(state["props"]["player"]["bartender_defeated"], true);
    assert_eq!(state["props"]["bartender"]["duel_open"], false);
    assert_eq!(state["props"]["bartender"]["duel_won"], false);
    let saved = session.export_snapshot_json().unwrap();
    session.restore_snapshot_bytes(saved.as_bytes()).unwrap();
    assert!(
        committed_lines(&mut session, "challenge_bartender_dance", &[])
            .contains("already surrendered")
    );
    for action in ["dance", "jig", "boogie"] {
        let lines = committed_lines(&mut session, action, &[]);
        assert!(lines.contains("victory dance"));
        assert!(!lines.contains("distinct moves"));
        assert!(!lines.contains("You win"));
    }
    let after = saved_state(&session);
    assert_eq!(after["props"]["bartender"], state["props"]["bartender"]);
    assert_eq!(after["props"]["bartender"]["duel_won"], false);
    assert_dance_key(&session, true);

    // Even a structurally valid edited snapshot with a stale open flag
    // cannot award a second, contradictory victory.
    // Edit the canonical sparse save, not the effective-state test projection.
    let mut stale: serde_json::Value =
        serde_json::from_str(&session.export_snapshot_json().unwrap()).unwrap();
    stale["props"]["bartender"]["duel_open"] = serde_json::json!(true);
    session
        .restore_snapshot_bytes(&serde_json::to_vec(&stale).unwrap())
        .unwrap();
    for action in ["jig", "boogie", "dance"] {
        assert!(committed_lines(&mut session, action, &[]).contains("victory dance"));
    }
    let guarded = saved_state(&session);
    assert_eq!(guarded["props"]["bartender"]["duel_won"], false);
    assert_eq!(guarded["props"]["bartender"]["duel_jig"], false);
    assert_eq!(guarded["props"]["bartender"]["duel_boogie"], false);
    assert_dance_key(&session, true);
}

#[test]
fn last_orders_poke_matches_pinned_static_payloads() {
    let compiled = compile_secret(&core());
    let payload: serde_json::Value = serde_json::from_slice(include_bytes!(
        "../../../fixtures/last_orders/interaction_payload.json"
    ))
    .unwrap();
    assert_eq!(payload["static"].as_array().unwrap().len(), 654);
    assert_eq!(payload["ranked"].as_array().unwrap().len(), 149);
    for (room, target, ordinal) in [
        ("tavern", "chair", 30),
        ("tavern", "tavern_wall", 121),
        ("tavern", "bar", 250),
        ("tavern", "tavern_door", 492),
        ("root_cellar", "cellar_wall", 133),
        ("root_cellar", "stairs", 142),
        ("cave_entrance", "darkness", 150),
        ("cave_chamber", "bones", 73),
        ("cave_chamber", "den", 157),
        ("forest_path", "tree", 328),
        ("forest_path", "mud", 343),
        ("forest_path", "bushes", 94),
    ] {
        let mut session = Session::new(compiled.clone(), 42);
        if room == "forest_path" {
            committed_lines(&mut session, "move", &[("exit", "tavern_east")]);
        } else if room != "tavern" {
            if room != "root_cellar" {
                committed_lines(&mut session, "drink", &[]);
            }
            committed_lines(&mut session, "move", &[("exit", "tavern_north")]);
            if room != "root_cellar" {
                committed_lines(&mut session, "take", &[("item", "torch")]);
                committed_lines(&mut session, "use_key", &[("item", "old_key")]);
                if room == "cave_chamber" {
                    committed_lines(&mut session, "move", &[("exit", "mouth_north")]);
                }
            }
        }
        let expected = payload["static"][ordinal]["lines"]
            .as_array()
            .unwrap()
            .iter()
            .map(|line| line.as_str().unwrap())
            .collect::<Vec<_>>()
            .join("\n");
        let before = saved_state(&session);
        for _ in 0..2 {
            let actual = committed_lines(&mut session, "poke", &[("target", target)]);
            assert_eq!(actual, expected, "{room}/{target}");
            let after = saved_state(&session);
            for field in ["props", "rels", "rng_state", "rng_seed", "ended"] {
                assert_eq!(before[field], after[field], "{room}/{target}/{field}");
            }
            let snapshot = session.export_snapshot_json().unwrap();
            session.restore_snapshot_bytes(snapshot.as_bytes()).unwrap();
            assert_eq!(session.export_snapshot_json().unwrap(), snapshot);
        }
    }
}

#[test]
fn last_orders_poke_is_local_and_aliases_are_unambiguous() {
    let mut session = last_orders_session();
    let before = session.export_snapshot_json().unwrap();
    assert!(matches!(
        session.step(event("poke", &[("target", "cellar_wall")])),
        StepOutcome::Refused(_)
    ));
    assert_eq!(session.export_snapshot_json().unwrap(), before);
    assert!(matches!(
        session.step(event("poke", &[("target", "mug")])),
        StepOutcome::Refused(_)
    ));
    assert_eq!(session.export_snapshot_json().unwrap(), before);
    let transcript = play("poke chair\nprod wall\nnorth\npoke wall\npoke chair\nq\n");
    contains_all(
        &transcript,
        &[
            "bartender's combat instincts wake briefly",
            "Centuries of masonry remain unmoved by peer review",
            "Moisture wins initiative",
        ],
    );
    assert_eq!(transcript.matches("Command not understood.").count(), 1);
    assert_eq!(transcript.matches("Committed step ").count(), 4);
}

#[test]
fn last_orders_static_scenery_matches_source_rows_without_new_state() {
    let compiled = compile_secret(&core());
    let payload: serde_json::Value = serde_json::from_slice(include_bytes!(
        "../../../fixtures/last_orders/interaction_payload.json"
    ))
    .unwrap();
    for (room, action, target, ordinal) in [
        ("tavern", "inspect", "tavern_stairs", 0),
        ("tavern", "poke", "tavern_stairs", 1),
        ("tavern", "kick", "tavern_stairs", 2),
        ("tavern", "lick", "tavern_stairs", 3),
        ("tavern", "pet_scenery", "tavern_stairs", 4),
        ("tavern", "sit", "tavern_stairs", 5),
        ("tavern", "inspect", "mug", 485),
        ("tavern", "poke", "mug", 486),
        ("tavern", "kick", "mug", 487),
        ("tavern", "lick", "mug", 488),
        ("tavern", "pet_scenery", "mug", 489),
        ("tavern", "sit", "mug", 490),
        ("tavern", "inspect", "bar", 26),
        ("tavern", "kick", "bar", 32),
        ("tavern", "kick", "chair", 33),
        ("tavern", "lick", "bar", 35),
        ("tavern", "pet_scenery", "chair", 36),
        ("tavern", "sit", "chair", 38),
        ("tavern", "sit", "bar", 40),
        ("cave_entrance", "pet_scenery", "darkness", 77),
        ("cave_chamber", "sit", "den", 78),
        ("forest_path", "inspect", "mud", 91),
        ("forest_path", "inspect", "bushes", 92),
        ("forest_path", "kick", "tree", 95),
        ("forest_path", "kick", "mud", 96),
        ("forest_path", "lick", "tree", 97),
        ("forest_path", "pet_scenery", "tree", 99),
        ("forest_path", "pet_scenery", "bushes", 100),
        ("forest_path", "sit", "bushes", 101),
        ("tavern", "inspect", "tavern_wall", 120),
        ("tavern", "kick", "tavern_wall", 122),
        ("tavern", "pet_scenery", "tavern_wall", 123),
        ("tavern", "sit", "tavern_wall", 124),
        ("root_cellar", "inspect", "cellar_wall", 132),
        ("root_cellar", "pet_scenery", "cellar_wall", 135),
        ("root_cellar", "sit", "cellar_wall", 136),
        ("root_cellar", "inspect", "stairs", 141),
        ("root_cellar", "kick", "stairs", 143),
        ("cave_entrance", "inspect", "darkness", 149),
        ("cave_entrance", "sit", "darkness", 151),
        ("cave_chamber", "kick", "bones", 153),
        ("cave_chamber", "lick", "bones", 154),
        ("cave_chamber", "pet_scenery", "bones", 155),
        ("cave_chamber", "sit", "bones", 156),
        ("cave_chamber", "kick", "den", 158),
        ("cave_chamber", "lick", "den", 159),
        ("cave_chamber", "pet_scenery", "den", 160),
        ("tavern", "pet_scenery", "bar", 251),
        ("tavern", "lick", "chair", 252),
        ("root_cellar", "lick", "stairs", 267),
        ("root_cellar", "pet_scenery", "stairs", 268),
        ("cave_entrance", "kick", "darkness", 284),
        ("cave_entrance", "lick", "darkness", 285),
        ("forest_path", "sit", "tree", 329),
        ("forest_path", "pet_scenery", "mud", 344),
        ("tavern", "inspect", "tavern_door", 491),
        ("tavern", "kick", "tavern_door", 493),
        ("tavern", "lick", "tavern_door", 494),
        ("tavern", "pet_scenery", "tavern_door", 495),
        ("tavern", "sit", "tavern_door", 496),
        ("forest_path", "sit", "mud", 521),
        ("forest_path", "kick", "bushes", 522),
        ("forest_path", "lick", "bushes", 523),
        ("root_cellar", "inspect", "damp_stone", 50),
        ("root_cellar", "poke", "damp_stone", 54),
        ("forest_path", "sit", "grass", 102),
        ("forest_path", "inspect", "grass", 171),
        ("forest_path", "poke", "grass", 172),
        ("forest_path", "kick", "grass", 173),
        ("forest_path", "lick", "grass", 174),
        ("forest_path", "pet_scenery", "grass", 175),
        ("root_cellar", "kick", "damp_stone", 269),
        ("root_cellar", "lick", "damp_stone", 270),
        ("root_cellar", "pet_scenery", "damp_stone", 271),
        ("root_cellar", "sit", "damp_stone", 272),
        ("tavern", "sit", "tavern_floor", 39),
        ("cave_chamber", "sit", "den_floor", 79),
        ("tavern", "inspect", "tavern_floor", 260),
        ("tavern", "poke", "tavern_floor", 261),
        ("tavern", "kick", "tavern_floor", 262),
        ("tavern", "lick", "tavern_floor", 263),
        ("tavern", "pet_scenery", "tavern_floor", 264),
        ("root_cellar", "inspect", "cellar_floor", 278),
        ("root_cellar", "poke", "cellar_floor", 279),
        ("root_cellar", "kick", "cellar_floor", 280),
        ("root_cellar", "lick", "cellar_floor", 281),
        ("root_cellar", "pet_scenery", "cellar_floor", 282),
        ("root_cellar", "sit", "cellar_floor", 283),
        ("cave_entrance", "inspect", "mouth_floor", 289),
        ("cave_entrance", "poke", "mouth_floor", 290),
        ("cave_entrance", "kick", "mouth_floor", 291),
        ("cave_entrance", "lick", "mouth_floor", 292),
        ("cave_entrance", "pet_scenery", "mouth_floor", 293),
        ("cave_entrance", "sit", "mouth_floor", 294),
        ("cave_chamber", "inspect", "den_floor", 312),
        ("cave_chamber", "poke", "den_floor", 313),
        ("cave_chamber", "kick", "den_floor", 314),
        ("cave_chamber", "lick", "den_floor", 315),
        ("cave_chamber", "pet_scenery", "den_floor", 316),
        ("forest_path", "inspect", "forest_floor", 524),
        ("forest_path", "poke", "forest_floor", 525),
        ("forest_path", "kick", "forest_floor", 526),
        ("forest_path", "lick", "forest_floor", 527),
        ("forest_path", "pet_scenery", "forest_floor", 528),
        ("forest_path", "sit", "forest_floor", 529),
        ("tavern", "inspect", "trophies", 28),
        ("tavern", "inspect", "tavern_lantern", 29),
        ("tavern", "poke", "trophies", 31),
        ("root_cellar", "inspect", "torch_bracket", 51),
        ("cave_entrance", "lick", "mouth_wall", 75),
        ("cave_chamber", "lick", "den_wall", 76),
        ("tavern", "poke", "tavern_lantern", 130),
        ("tavern", "pet_scenery", "tavern_lantern", 131),
        ("cave_entrance", "inspect", "mouth_wall", 144),
        ("cave_entrance", "poke", "mouth_wall", 145),
        ("cave_entrance", "kick", "mouth_wall", 146),
        ("cave_entrance", "pet_scenery", "mouth_wall", 147),
        ("cave_entrance", "sit", "mouth_wall", 148),
        ("cave_chamber", "inspect", "den_wall", 163),
        ("cave_chamber", "poke", "den_wall", 164),
        ("cave_chamber", "pet_scenery", "den_wall", 165),
        ("forest_path", "inspect", "path", 176),
        ("forest_path", "poke", "path", 177),
        ("tavern", "kick", "trophies", 253),
        ("tavern", "lick", "trophies", 254),
        ("tavern", "pet_scenery", "trophies", 255),
        ("tavern", "sit", "trophies", 256),
        ("tavern", "kick", "tavern_lantern", 257),
        ("tavern", "lick", "tavern_lantern", 258),
        ("tavern", "sit", "tavern_lantern", 259),
        ("root_cellar", "poke", "torch_bracket", 273),
        ("root_cellar", "kick", "torch_bracket", 274),
        ("root_cellar", "lick", "torch_bracket", 275),
        ("root_cellar", "pet_scenery", "torch_bracket", 276),
        ("root_cellar", "sit", "torch_bracket", 277),
        ("cave_entrance", "inspect", "mouth_stone", 295),
        ("cave_entrance", "poke", "mouth_stone", 296),
        ("cave_entrance", "kick", "mouth_stone", 297),
        ("cave_entrance", "lick", "mouth_stone", 298),
        ("cave_entrance", "pet_scenery", "mouth_stone", 299),
        ("cave_entrance", "sit", "mouth_stone", 300),
        ("cave_chamber", "kick", "den_wall", 304),
        ("cave_chamber", "sit", "den_wall", 305),
        ("cave_chamber", "inspect", "den_darkness", 306),
        ("cave_chamber", "poke", "den_darkness", 307),
        ("cave_chamber", "kick", "den_darkness", 308),
        ("cave_chamber", "lick", "den_darkness", 309),
        ("cave_chamber", "pet_scenery", "den_darkness", 310),
        ("cave_chamber", "sit", "den_darkness", 311),
        ("forest_path", "inspect", "forest", 321),
        ("forest_path", "poke", "forest", 322),
        ("forest_path", "kick", "forest", 323),
        ("forest_path", "lick", "forest", 324),
        ("forest_path", "pet_scenery", "forest", 325),
        ("forest_path", "sit", "forest", 326),
        ("forest_path", "kick", "path", 330),
        ("forest_path", "lick", "path", 331),
        ("forest_path", "pet_scenery", "path", 332),
        ("forest_path", "sit", "path", 333),
        ("root_cellar", "poke", "cellar_door", 53),
        ("root_cellar", "kick", "cellar_door", 55),
        ("cave_chamber", "inspect", "bones", 69),
        ("cave_entrance", "inspect", "eyes", 70),
        ("cave_chamber", "inspect", "den", 71),
        ("cave_entrance", "poke", "eyes", 72),
        ("root_cellar", "inspect", "cellar_door", 137),
        ("root_cellar", "lick", "cellar_door", 138),
        ("root_cellar", "pet_scenery", "cellar_door", 139),
        ("root_cellar", "sit", "cellar_door", 140),
        ("cave_entrance", "pet_scenery", "eyes", 152),
        ("cave_entrance", "kick", "eyes", 286),
        ("cave_entrance", "lick", "eyes", 287),
        ("cave_entrance", "sit", "eyes", 288),
        ("root_cellar", "kick", "cask", 56),
        ("root_cellar", "pet_scenery", "cask", 59),
        ("root_cellar", "sit", "cask", 60),
        ("root_cellar", "poke", "cask", 265),
        ("root_cellar", "lick", "cask", 266),
    ] {
        let mut session = Session::new(compiled.clone(), 42);
        if room == "forest_path" {
            committed_lines(&mut session, "move", &[("exit", "tavern_east")]);
        } else if room != "tavern" {
            if room != "root_cellar" {
                committed_lines(&mut session, "drink", &[]);
            }
            committed_lines(&mut session, "move", &[("exit", "tavern_north")]);
            if room != "root_cellar" {
                committed_lines(&mut session, "take", &[("item", "torch")]);
                committed_lines(&mut session, "use_key", &[("item", "old_key")]);
                if room == "cave_chamber" {
                    committed_lines(&mut session, "move", &[("exit", "mouth_north")]);
                }
            }
        }
        let expected = payload["static"][ordinal]["lines"]
            .as_array()
            .unwrap()
            .iter()
            .map(|line| line.as_str().unwrap())
            .collect::<Vec<_>>()
            .join("\n");
        let before = saved_state(&session);
        for _ in 0..2 {
            let actual = committed_lines(&mut session, action, &[("target", target)]);
            assert_eq!(actual, expected, "{room}/{action}/{target}");
            let after = saved_state(&session);
            for field in ["props", "rels", "rng_state", "rng_seed", "ended"] {
                assert_eq!(
                    before[field], after[field],
                    "{room}/{action}/{target}/{field}"
                );
            }
            let snapshot = session.export_snapshot_json().unwrap();
            session.restore_snapshot_bytes(snapshot.as_bytes()).unwrap();
            assert_eq!(session.export_snapshot_json().unwrap(), snapshot);
        }
    }
}

#[test]
fn last_orders_static_scenery_routes_do_not_expose_remote_targets() {
    let mut session = last_orders_session();
    let before = session.export_snapshot_json().unwrap();
    for (action, target) in [
        ("pet_scenery", "bones"),
        ("inspect", "stairs"),
        ("kick", "tree"),
        ("lick", "darkness"),
        ("sit", "mud"),
        ("inspect", "grass"),
        ("poke", "damp_stone"),
    ] {
        assert!(matches!(
            session.step(event(action, &[("target", target)])),
            StepOutcome::Refused(_)
        ));
        assert_eq!(session.export_snapshot_json().unwrap(), before);
    }
    let transcript = play(
        "examine bar\npat chair\nkick wall\npet bones\nnorth\nkick wall\n\
         stroke stairs\nq\n",
    );
    contains_all(
        &transcript,
        &[
            "several decisions that became case law",
            "gentlest interaction this furniture has had all week",
            "very brief donation",
            "The wall wins decisively.",
            "being diagonally arranged floor",
        ],
    );
    assert_eq!(transcript.matches("Command not understood.").count(), 1);
    assert_eq!(transcript.matches("Committed step ").count(), 6);
}

#[test]
fn last_orders_impossible_drink_matches_the_production_derived_oracle() {
    let compiled = compile_secret(&core());
    let original: serde_json::Value =
        serde_json::from_str(include_str!("../../../fixtures/rules_shared/thirst.json")).unwrap();
    for room in [
        "root_cellar",
        "cave_entrance",
        "cave_chamber",
        "forest_path",
    ] {
        let mut session = Session::new(compiled.clone(), 42);
        if room == "forest_path" {
            committed_lines(&mut session, "move", &[("exit", "tavern_east")]);
        } else {
            if room != "root_cellar" {
                committed_lines(&mut session, "drink", &[]);
            }
            committed_lines(&mut session, "move", &[("exit", "tavern_north")]);
            if room != "root_cellar" {
                committed_lines(&mut session, "take", &[("item", "torch")]);
                committed_lines(&mut session, "use_key", &[("item", "old_key")]);
                if room == "cave_chamber" {
                    committed_lines(&mut session, "move", &[("exit", "mouth_north")]);
                }
            }
        }
        let mut reference = original.clone();
        reference["initial_relations"][0]["to"] = serde_json::json!(room);
        let mut oracle = Session::new(compile_secret(&serde_json::to_vec(&reference).unwrap()), 42);
        let before = saved_state(&session);
        for attempt in 1..=1002 {
            let actual = committed_lines(&mut session, "drink", &[]);
            let expected = committed_lines(&mut oracle, "drink", &[]);
            assert_eq!(actual, expected, "{room} attempt {attempt}");
            let state = saved_state(&session);
            assert_eq!(
                state["props"]["drink_history"]["failed_drink_attempts"],
                attempt.to_string()
            );
            assert_eq!(
                state["props"]["player"]["coins"],
                before["props"]["player"]["coins"]
            );
            assert_eq!(
                state["props"]["player"]["drinks_bought"],
                before["props"]["player"]["drinks_bought"]
            );
            let owned = state["rels"]["contained_in"]
                .as_array()
                .unwrap()
                .contains(&serde_json::json!(["impossible_drink", "player"]));
            assert_eq!(owned, attempt >= 20);
            assert!(state["ended"].is_null());
            if matches!(attempt, 19 | 20 | 49 | 99 | 999) {
                let snapshot = session.export_snapshot_json().unwrap();
                session.restore_snapshot_bytes(snapshot.as_bytes()).unwrap();
                assert_eq!(session.export_snapshot_json().unwrap(), snapshot);
            }
        }
        let lines = committed_lines(&mut session, "drink_impossible", &[]);
        assert!(lines.contains("You were thirsty."));
        let state = saved_state(&session);
        assert_eq!(state["props"]["player"]["victory"], true);
        assert_eq!(state["ended"], "impossible_drink");
        assert!(
            !state["rels"]["contained_in"]
                .as_array()
                .unwrap()
                .contains(&serde_json::json!(["impossible_drink", "player"]))
        );
        let before = session.export_snapshot_json().unwrap();
        assert!(!matches!(
            session.step(event("drink_impossible", &[])),
            StepOutcome::Committed { .. }
        ));
        assert_eq!(session.export_snapshot_json().unwrap(), before);
    }
}

#[test]
fn last_orders_impossible_drink_text_and_counter_boundary() {
    let mut session = last_orders_session();
    assert_refusal(
        &mut session,
        "drink_impossible",
        "You do not have an Impossible Drink.",
    );
    committed_lines(&mut session, "drink", &[]);
    assert_eq!(
        saved_state(&session)["props"]["drink_history"]["failed_drink_attempts"],
        "0"
    );
    committed_lines(&mut session, "move", &[("exit", "tavern_north")]);
    let mut snapshot: serde_json::Value =
        serde_json::from_str(&session.export_snapshot_json().unwrap()).unwrap();
    snapshot["props"]["drink_history"]["failed_drink_attempts"] =
        serde_json::json!("9223372036854775807");
    session
        .restore_snapshot_bytes(&serde_json::to_vec(&snapshot).unwrap())
        .unwrap();
    let before = session.export_snapshot_json().unwrap();
    assert!(!matches!(
        session.step(event("drink", &[])),
        StepOutcome::Committed { .. }
    ));
    assert_eq!(session.export_snapshot_json().unwrap(), before);

    let script = format!(
        "drink impossible\nnorth\nbuy drink\n{}drink the impossible drink\n",
        "drink\n".repeat(20)
    );
    let transcript = play(&script);
    contains_all(
        &transcript,
        &[
            "You do not have an Impossible Drink.",
            "Attempt 1: You reach for a glass",
            "Twenty attempts. Reality has filed a complaint.",
            "You were thirsty.",
            "You win.",
            "The adventure has ended.",
        ],
    );
    assert_eq!(transcript.matches("Command not understood.").count(), 1);
    assert_eq!(
        transcript
            .matches("A sealed drink appears in your hand.")
            .count(),
        1
    );
}

#[test]
fn last_orders_purchase_phrases_do_not_require_parser_conventions() {
    for phrase in [
        "buy drink",
        "buy a drink",
        "buy the drink",
        "buy an ale",
        "purchase a drink",
        "buy a drink from the bartender",
        "buy a drink from bartender",
    ] {
        let script = format!("{phrase}\nnorth\ntake torch\nuse key\nq\n");
        let transcript = play(&script);
        contains_all(
            &transcript,
            &["One drink, one favour", "The iron door groans open"],
        );
        assert!(!transcript.contains("Command not understood."), "{phrase}");
        assert_eq!(transcript.matches("One drink, one favour").count(), 1);
        assert_eq!(transcript.matches("Committed step ").count(), 4);
        assert!(!transcript.contains("The adventure has ended."));
    }
    // An explicit purchase is not the bare, off-premises thirst action.
    let transcript = play("north\nbuy a drink from the bartender\nq\n");
    assert_eq!(transcript.matches("Command not understood.").count(), 1);
    assert_eq!(transcript.matches("Committed step ").count(), 1);
    assert!(!transcript.contains("Attempt 1:"));
}

#[test]
fn last_orders_beasts_leave_sword_in_den_until_taken() {
    let compiled = compile_secret(&core());
    for (action, bindings) in [
        ("pound_chest", &[][..]),
        ("fight", &[("target", "beasts")][..]),
    ] {
        let mut session = Session::new(compiled.clone(), 42);
        committed_lines(&mut session, "drink", &[]);
        committed_lines(&mut session, "move", &[("exit", "tavern_north")]);
        committed_lines(&mut session, "take", &[("item", "torch")]);
        committed_lines(&mut session, "use_key", &[("item", "old_key")]);
        committed_lines(&mut session, "move", &[("exit", "mouth_north")]);
        let before = session.export_snapshot_json().unwrap();
        assert!(matches!(
            session.step(event("take", &[("item", "sword")])),
            StepOutcome::Refused(_)
        ));
        assert_eq!(session.export_snapshot_json().unwrap(), before);
        assert!(
            !session
                .observe()
                .unwrap()
                .affordances
                .iter()
                .any(|a| { a.bindings.values().any(|id| id == "sword") })
        );
        let response = committed_lines(&mut session, action, bindings);
        contains_all(
            &response,
            &[
                "The creatures recoil, shriek, and collapse into the stone.",
                "A heavy iron sword is left resting in the beast's den.",
                "You are left alone in the den, breathless, victorious, and free to look around.",
            ],
        );
        let state = saved_state(&session);
        assert_eq!(state["props"]["player"]["cave_battle_done"], true);
        assert_eq!(state["props"]["player"]["sword_taken"], false);
        assert_eq!(state["props"]["player"]["notable_beasts_defeated"], true);
        let located = state["rels"]["located_in"].as_array().unwrap();
        let contained = state["rels"]["contained_in"].as_array().unwrap();
        assert!(located.contains(&serde_json::json!(["player", "cave_chamber"])));
        assert!(!located.iter().any(|edge| edge[0] == "beasts"));
        assert!(contained.contains(&serde_json::json!(["sword", "cave_chamber"])));
        assert!(!contained.contains(&serde_json::json!(["sword", "player"])));
        assert!(room_text(&session).contains("the breathing has stopped"));
        let snapshot = session.export_snapshot_json().unwrap();
        session.restore_snapshot_bytes(snapshot.as_bytes()).unwrap();
        assert_eq!(session.export_snapshot_json().unwrap(), snapshot);
        committed_lines(&mut session, "move", &[("exit", "den_south")]);
        assert!(room_text(&session).contains("The darkness beyond is still now."));
        let remote = session.export_snapshot_json().unwrap();
        assert!(matches!(
            session.step(event("take", &[("item", "sword")])),
            StepOutcome::Refused(_)
        ));
        assert_eq!(session.export_snapshot_json().unwrap(), remote);
        committed_lines(&mut session, "move", &[("exit", "mouth_north")]);
        assert!(room_text(&session).contains("the breathing has stopped"));
        assert!(
            committed_lines(&mut session, "take", &[("item", "sword")])
                .contains("You lift the sword")
        );
        let taken = saved_state(&session);
        assert_eq!(taken["props"]["player"]["sword_taken"], true);
        assert!(
            taken["rels"]["contained_in"]
                .as_array()
                .unwrap()
                .contains(&serde_json::json!(["sword", "player"]))
        );
        let carried = session.export_snapshot_json().unwrap();
        assert!(matches!(
            session.step(event("take", &[("item", "sword")])),
            StepOutcome::Refused(_)
        ));
        assert_eq!(session.export_snapshot_json().unwrap(), carried);
        assert!(
            committed_lines(&mut session, "pound_chest", &[])
                .contains("There is no fight left to have.")
        );
        assert!(
            committed_lines(&mut session, "use_torch", &[("item", "torch")])
                .contains("The beasts are no longer here to fight.")
        );
        let after = saved_state(&session);
        for field in ["props", "rels", "rng_state", "rng_seed", "ended"] {
            assert_eq!(after[field], taken[field], "{action}/{field}");
        }
        for exit in ["den_south", "mouth_west", "cellar_south"] {
            committed_lines(&mut session, "move", &[("exit", exit)]);
        }
        assert!(
            saved_state(&session)["rels"]["located_in"]
                .as_array()
                .unwrap()
                .contains(&serde_json::json!(["player", "tavern"]))
        );
    }
}

#[test]
fn last_orders_cave_text_requires_explicit_sword_and_return() {
    let transcript = play(
        "drink\nnorth\ntake torch\nuse key\nnorth\ntake sword\nfight beast\n\
         take sword\npound chest\nuse torch\nsouth\nwest\nsouth\neast\nfight raiders\ntake treasure\n",
    );
    contains_all(
        &transcript,
        &[
            "It looks extremely takeable.",
            "You lift the sword from the beast's den.",
            "There is no fight left to have.",
            "The beasts are no longer here to fight.",
            "The darkness beyond is still now.",
            "You win.",
        ],
    );
    assert_eq!(transcript.matches("Command not understood.").count(), 1);
    assert_eq!(transcript.matches("You lift the sword").count(), 1);
}

#[test]
fn last_orders_hydration_is_free_and_preserves_the_beasts() {
    let mut session = last_orders_session();
    committed_lines(&mut session, "drink", &[]);
    committed_lines(&mut session, "move", &[("exit", "tavern_north")]);
    committed_lines(&mut session, "take", &[("item", "torch")]);
    committed_lines(&mut session, "use_key", &[("item", "old_key")]);
    committed_lines(&mut session, "move", &[("exit", "mouth_north")]);
    let use_drink = [("item", "beast_drink"), ("target", "beasts")];
    let before = session.export_snapshot_json().unwrap();
    assert!(matches!(
        session.step(event("use_on", &use_drink)),
        StepOutcome::Refused(_)
    ));
    assert_eq!(session.export_snapshot_json().unwrap(), before);
    assert!(
        committed_lines(&mut session, "pet", &[("target", "beasts")])
            .contains("leans its enormous head into your palm")
    );
    assert_eq!(
        saved_state(&session)["props"]["beasts"]["beasts_thirsty"],
        false
    );
    assert!(
        committed_lines(&mut session, "pet", &[("target", "beasts")])
            .contains("The monster problem has become a hydration problem.")
    );
    assert!(
        committed_lines(&mut session, "pet", &[("target", "beasts")]).contains("Still thirsty.")
    );
    let thirsty = saved_state(&session);
    assert_eq!(thirsty["props"]["player"]["beast_pet_count"], "2");
    assert_eq!(thirsty["props"]["beasts"]["beasts_thirsty"], true);
    assert_eq!(thirsty["props"]["player"]["cave_battle_done"], false);
    let snapshot = session.export_snapshot_json().unwrap();
    session.restore_snapshot_bytes(snapshot.as_bytes()).unwrap();
    for exit in ["den_south", "mouth_west", "cellar_south"] {
        committed_lines(&mut session, "move", &[("exit", exit)]);
    }
    let purse = saved_state(&session)["props"]["player"]["coins"].clone();
    let gift = committed_lines(&mut session, "speak", &[("target", "bartender")]);
    assert!(gift.contains("He slides a reinforced mug across the bar."));
    let gifted = saved_state(&session);
    assert_eq!(gifted["props"]["player"]["coins"], purse);
    assert_eq!(gifted["props"]["bartender"]["beast_drink_given"], true);
    assert!(
        gifted["rels"]["contained_in"]
            .as_array()
            .unwrap()
            .contains(&serde_json::json!(["beast_drink", "player"]))
    );
    let again = committed_lines(&mut session, "speak", &[("target", "bartender")]);
    assert!(!again.contains("He slides a reinforced mug"));
    assert_eq!(saved_state(&session)["props"]["player"]["coins"], purse);
    for exit in ["tavern_north", "cellar_east", "mouth_north"] {
        committed_lines(&mut session, "move", &[("exit", exit)]);
    }
    let response = committed_lines(&mut session, "use_on", &use_drink);
    assert!(response.contains("The battle is over. You win through hydration."));
    let peaceful = saved_state(&session);
    assert_eq!(peaceful["props"]["beasts"]["beasts_thirsty"], false);
    assert_eq!(peaceful["props"]["player"]["beasts_asleep"], true);
    assert_eq!(peaceful["props"]["player"]["cave_battle_done"], true);
    assert_eq!(peaceful["props"]["player"]["sword_taken"], false);
    assert_eq!(
        peaceful["props"]["player"]["notable_beasts_defeated"],
        false
    );
    assert!(peaceful["ended"].is_null());
    let location = peaceful["rels"]["located_in"].as_array().unwrap();
    assert!(location.contains(&serde_json::json!(["beasts", "cave_chamber"])));
    assert!(location.contains(&serde_json::json!(["player", "cave_chamber"])));
    let contents = peaceful["rels"]["contained_in"].as_array().unwrap();
    assert!(contents.contains(&serde_json::json!(["sword", "cave_chamber"])));
    assert!(!contents.iter().any(|edge| edge[0] == "beast_drink"));
    assert!(room_text(&session).contains("entirely unthreatening now"));
    let saved = session.export_snapshot_json().unwrap();
    session.restore_snapshot_bytes(saved.as_bytes()).unwrap();
    assert_eq!(session.export_snapshot_json().unwrap(), saved);
    assert!(matches!(
        session.step(event("use_on", &use_drink)),
        StepOutcome::Refused(_)
    ));
    assert_eq!(session.export_snapshot_json().unwrap(), saved);
    assert!(
        committed_lines(&mut session, "pet", &[("target", "beasts")])
            .contains("recognises your hand even in its sleep")
    );
    assert!(
        committed_lines(&mut session, "fight", &[("target", "beasts")])
            .contains("There is no fight left to have.")
    );
    let named_torch = [("item", "torch"), ("target", "beasts")];
    assert!(committed_lines(&mut session, "use_on", &named_torch).contains("Neither wakes."));
    let after = saved_state(&session);
    for field in ["props", "rels", "rng_state", "rng_seed", "ended"] {
        assert_eq!(after[field], peaceful[field], "{field}");
    }
    committed_lines(&mut session, "take", &[("item", "sword")]);
    committed_lines(&mut session, "move", &[("exit", "den_south")]);
    assert!(room_text(&session).contains("something enormous snores."));
    committed_lines(&mut session, "move", &[("exit", "mouth_north")]);
    assert!(room_text(&session).contains("entirely unthreatening now"));
    assert_eq!(
        saved_state(&session)["props"]["player"]["sword_taken"],
        true
    );
}

#[test]
fn last_orders_hydration_text_route() {
    let transcript = play(
        "drink\nnorth\ntake torch\nuse key\nnorth\npet beasts\npet beast\n\
         south\nwest\nsouth\nspeak bartender\nspeak bartender\nnorth\neast\nnorth\n\
         use beast drink on beast\npet beasts\ntake sword\nsouth\nwest\nsouth\n\
         east\nfight raiders\ntake treasure\n",
    );
    contains_all(
        &transcript,
        &[
            "try something else",
            "hydration problem",
            "He slides a reinforced mug across the bar.",
            "You win through hydration.",
            "recognises your hand",
            "You lift the sword",
            "You win.",
        ],
    );
    assert!(!transcript.contains("Command not understood."));
    assert_eq!(transcript.matches("He slides a reinforced mug").count(), 1);
    assert_eq!(transcript.matches("You lift the sword").count(), 1);
    assert!(!transcript.contains("The wrong choice will kill you."));
}

fn enter_beast_den(session: &mut Session) {
    committed_lines(session, "drink", &[]);
    committed_lines(session, "move", &[("exit", "tavern_north")]);
    committed_lines(session, "take", &[("item", "torch")]);
    committed_lines(session, "use_key", &[("item", "old_key")]);
    committed_lines(session, "move", &[("exit", "mouth_north")]);
}

fn return_from_den(session: &mut Session) {
    for exit in ["den_south", "mouth_west", "cellar_south"] {
        committed_lines(session, "move", &[("exit", exit)]);
    }
}

fn assert_no_beast_names(lines: &str) {
    assert!(!lines.contains("Custard"), "{lines}");
    assert!(!lines.contains("Gravy"), "{lines}");
}

#[test]
fn last_orders_names_require_all_three_clues_and_never_leak() {
    let mut s = last_orders_session();
    let barkeep = [("target", "bartender")];
    let pair = [("target", "beasts")];
    let bowl = [("target", "basin")];
    assert_no_beast_names(&committed_lines(&mut s, "ask_about_beasts", &barkeep));
    assert_eq!(
        saved_state(&s)["props"]["bartender"]["beast_history_revealed"],
        false
    );
    let before = s.export_snapshot_json().unwrap();
    assert!(matches!(
        s.step(event("ask_about_beasts", &pair)),
        StepOutcome::Refused(_)
    ));
    assert!(matches!(
        s.step(event("inspect", &bowl)),
        StepOutcome::Refused(_)
    ));
    assert_eq!(s.export_snapshot_json().unwrap(), before);
    enter_beast_den(&mut s);
    assert_no_beast_names(&committed_lines(&mut s, "ask_about_beasts", &pair));
    committed_lines(&mut s, "pet", &pair);
    committed_lines(&mut s, "pet", &pair);
    committed_lines(&mut s, "move", &[("exit", "den_south")]);
    assert!(committed_lines(&mut s, "inspect", &bowl).contains("scored with broad claw marks"));
    assert_eq!(
        saved_state(&s)["props"]["basin"]["pet_bowl_reframe_seen"],
        false
    );
    for exit in ["mouth_west", "cellar_south"] {
        committed_lines(&mut s, "move", &[("exit", exit)]);
    }
    let coins = saved_state(&s)["props"]["player"]["coins"].clone();
    let gift = committed_lines(&mut s, "ask_about_beasts", &barkeep);
    assert!(gift.contains("He slides a reinforced mug"));
    assert_no_beast_names(&gift);
    assert_eq!(
        saved_state(&s)["props"]["bartender"]["beast_history_revealed"],
        true
    );
    assert_eq!(saved_state(&s)["props"]["player"]["coins"], coins);
    let repeat = committed_lines(&mut s, "ask_about_beast_drink", &barkeep);
    assert!(repeat.contains("already gave you"));
    assert_no_beast_names(&repeat);
    for exit in ["tavern_north", "cellar_east"] {
        committed_lines(&mut s, "move", &[("exit", exit)]);
    }
    assert!(committed_lines(&mut s, "inspect", &bowl).contains("definition of pet bowl"));
    assert!(!committed_lines(&mut s, "inspect", &bowl).contains("definition of pet bowl"));
    assert_eq!(
        saved_state(&s)["props"]["basin"]["pet_bowl_reframe_seen"],
        true
    );
    for exit in ["mouth_west", "cellar_south"] {
        committed_lines(&mut s, "move", &[("exit", exit)]);
    }
    assert_no_beast_names(&committed_lines(&mut s, "ask_about_beasts", &barkeep));
    for exit in ["tavern_north", "cellar_east", "mouth_north"] {
        committed_lines(&mut s, "move", &[("exit", exit)]);
    }
    committed_lines(
        &mut s,
        "use_on",
        &[("item", "beast_drink"), ("target", "beasts")],
    );
    assert_no_beast_names(&committed_lines(&mut s, "ask_about_beasts", &pair));
    assert_no_beast_names(&serde_json::to_string(&s.observe().unwrap()).unwrap());
    return_from_den(&mut s);
    let before = saved_state(&s);
    let save = s.export_snapshot_json().unwrap();
    s.restore_snapshot_bytes(save.as_bytes()).unwrap();
    assert_eq!(s.export_snapshot_json().unwrap(), save);
    let reveal = committed_lines(&mut s, "ask_about_beasts", &barkeep);
    contains_all(
        &reveal,
        &[
            "Custard and Gravy.",
            "The broader one is Custard.",
            "They are NOT my pets.",
        ],
    );
    let after = saved_state(&s);
    assert_eq!(after["props"]["beasts"]["names_revealed"], true);
    for field in ["rels", "rng_seed", "rng_state", "ended"] {
        assert_eq!(before[field], after[field], "{field}");
    }
    let mut expected_props = before["props"].clone();
    expected_props["beasts"]["names_revealed"] = serde_json::json!(true);
    assert_eq!(after["props"], expected_props);
    assert_eq!(
        committed_lines(&mut s, "ask_about_beasts", &barkeep),
        reveal
    );
    assert_no_beast_names(&committed_lines(&mut s, "ask_about_beast_drink", &barkeep));
    for exit in ["tavern_north", "cellar_east", "mouth_north"] {
        committed_lines(&mut s, "move", &[("exit", exit)]);
    }
    let reply = committed_lines(&mut s, "ask_about_beasts", &pair);
    contains_all(
        &reply,
        &["Custard, the broader beast", "Gravy, the leaner one"],
    );
}

#[test]
fn last_orders_violent_beast_history_does_not_reveal_names() {
    let mut s = last_orders_session();
    let barkeep = [("target", "bartender")];
    enter_beast_den(&mut s);
    committed_lines(&mut s, "pound_chest", &[]);
    return_from_den(&mut s);
    assert_no_beast_names(&committed_lines(&mut s, "ask_about_beasts", &barkeep));
    assert_eq!(
        saved_state(&s)["props"]["bartender"]["beast_history_revealed"],
        true
    );
    for exit in ["tavern_north", "cellar_east"] {
        committed_lines(&mut s, "move", &[("exit", exit)]);
    }
    assert!(committed_lines(&mut s, "inspect", &[("target", "basin")]).contains("pet bowl"));
    for exit in ["mouth_west", "cellar_south"] {
        committed_lines(&mut s, "move", &[("exit", exit)]);
    }
    assert_no_beast_names(&committed_lines(&mut s, "ask_about_beasts", &barkeep));
    assert_eq!(saved_state(&s)["props"]["beasts"]["names_revealed"], false);
}

#[test]
fn last_orders_earned_names_text_topics_and_scope() {
    let early = play(
        "ask bartender about custard\nask bartender about gravy\nask beasts about custard\nq\n",
    );
    assert_no_beast_names(&early);
    assert_eq!(early.matches("Command not understood.").count(), 1);
    let transcript = play(
        "drink\nnorth\ntake torch\nuse key\nnorth\npet beasts\npet beasts\n\
         south\nwest\nsouth\nask bartender about beasts\nnorth\neast\ninspect basin\nnorth\n\
         use beast drink on beasts\nask beasts about custard\nsouth\nwest\nsouth\n\
         ask bartender about gravy\nnorth\neast\nnorth\nask beasts about custard\nq\n",
    );
    contains_all(
        &transcript,
        &[
            "He slides a reinforced mug",
            "definition of pet bowl",
            "You win through hydration.",
            "Custard and Gravy.",
            "Custard, the broader beast",
            "Gravy, the leaner one",
        ],
    );
    assert!(!transcript.contains("Command not understood."));
    assert_eq!(transcript.matches("He slides a reinforced mug").count(), 1);
    let reveal = transcript.find("Custard and Gravy.").unwrap();
    assert_no_beast_names(&transcript[..reveal]);
}

fn boot_den(s: &mut Session) {
    committed_lines(s, "drink", &[]);
    committed_lines(s, "steal", &[("target", "bartender")]);
    committed_lines(s, "move", &[("exit", "tavern_north")]);
    committed_lines(s, "take", &[("item", "torch")]);
    committed_lines(s, "use_key", &[("item", "old_key")]);
    committed_lines(s, "move", &[("exit", "mouth_north")]);
}

#[test]
fn last_orders_boot_wetting_ignition_restitution_and_theft_again() {
    let mut s = last_orders_session();
    let boot = [("target", "bartender")];
    let before = s.export_snapshot_json().unwrap();
    assert!(matches!(
        s.step(event("give_boot", &boot)),
        StepOutcome::Refused(_)
    ));
    assert_eq!(s.export_snapshot_json().unwrap(), before);
    committed_lines(&mut s, "steal", &boot);
    committed_lines(&mut s, "move", &[("exit", "tavern_north")]);
    committed_lines(&mut s, "take", &[("item", "torch")]);
    let damp = committed_lines(&mut s, "rub_boot_surface", &[("target", "damp_stone")]);
    assert!(damp.contains("The boot is now thoroughly damp."));
    assert_eq!(saved_state(&s)["props"]["bartender_boot"]["boot_wet"], true);
    let ignition = committed_lines(&mut s, "ignite_boot", &[]);
    assert!(ignition.contains("steam"));
    assert_eq!(
        saved_state(&s)["props"]["bartender_boot"]["boot_on_fire"],
        true
    );
    assert_eq!(
        saved_state(&s)["props"]["bartender_boot"]["boot_wet"],
        false
    );
    committed_lines(&mut s, "move", &[("exit", "cellar_south")]);
    committed_lines(&mut s, "move", &[("exit", "tavern_east")]);
    let remote = s.export_snapshot_json().unwrap();
    assert!(matches!(
        s.step(event("give_boot", &boot)),
        StepOutcome::Refused(_)
    ));
    assert_eq!(s.export_snapshot_json().unwrap(), remote);
    assert!(
        committed_lines(&mut s, "use_boot_surface", &[("target", "mud")])
            .contains("The fire goes out.")
    );
    committed_lines(&mut s, "move", &[("exit", "forest_west")]);
    let restored = s.export_snapshot_json().unwrap();
    s.restore_snapshot_bytes(restored.as_bytes()).unwrap();
    let gift = committed_lines(&mut s, "give_boot", &boot);
    contains_all(&gift, &["matching footwear", "forest mud on the heel"]);
    let after = saved_state(&s);
    assert_eq!(after["props"]["bartender_boot"]["boot_wet"], false);
    assert_eq!(after["props"]["player"]["bartender_boot_stolen"], false);
    assert_eq!(after["props"]["player"]["bartender_hostile"], false);
    assert_eq!(after["props"]["bartender"]["boot_returned"], true);
    assert!(
        !after["rels"]["contained_in"]
            .as_array()
            .unwrap()
            .iter()
            .any(|edge| edge[0] == "bartender_boot")
    );
    assert!(committed_lines(&mut s, "speak", &boot).contains("not forgiven"));
    committed_lines(&mut s, "steal", &boot);
    committed_lines(&mut s, "ignite_boot", &[]);
    let flaming = committed_lines(&mut s, "give_boot", &boot);
    contains_all(&flaming, &["iron tongs", "worse condition"]);
    assert!(!flaming.contains("travel itinerary"));
    assert_eq!(
        saved_state(&s)["props"]["player"]["bartender_on_fire"],
        false
    );
}

#[test]
fn last_orders_boot_eviction_reentry_rotation_and_hydration() {
    let mut s = last_orders_session();
    boot_den(&mut s);
    committed_lines(&mut s, "ignite_boot", &[]);
    for index in 0..3 {
        let lines = committed_lines(&mut s, "use_boot_beasts", &[]);
        assert!(lines.contains("Not frightened. Just... unwell."));
        let state = saved_state(&s);
        assert_eq!(state["props"]["player"]["cave_battle_done"], true);
        assert_eq!(state["props"]["player"]["notable_beasts_defeated"], false);
        assert_eq!(state["props"]["beasts"]["boot_evicted"], true);
        assert!(
            !state["rels"]["located_in"]
                .as_array()
                .unwrap()
                .iter()
                .any(|edge| edge[0] == "beasts")
        );
        assert!(room_text(&s).contains("temporarily empty"));
        committed_lines(&mut s, "take", &[("item", "sword")]);
        committed_lines(&mut s, "move", &[("exit", "den_south")]);
        assert!(room_text(&s).contains("quiet for now"));
        let saved = s.export_snapshot_json().unwrap();
        s.restore_snapshot_bytes(saved.as_bytes()).unwrap();
        let arrival = committed_lines(&mut s, "move", &[("exit", "mouth_north")]);
        assert!(
            arrival.contains(["still their house", "come back again", "now procedural"][index])
        );
        assert!(room_text(&s).contains("back in residence"));
        assert_eq!(saved_state(&s)["props"]["player"]["sword_taken"], true);
        assert!(
            committed_lines(&mut s, "fight", &[("target", "beasts")])
                .contains("There is no fight left")
        );
    }
    committed_lines(&mut s, "pet", &[("target", "beasts")]);
    committed_lines(&mut s, "pet", &[("target", "beasts")]);
    return_from_den(&mut s);
    assert!(
        committed_lines(&mut s, "give_boot", &[("target", "bartender")]).contains("beast saliva")
    );
    committed_lines(&mut s, "ask_about_beasts", &[("target", "bartender")]);
    for exit in ["tavern_north", "cellar_east", "mouth_north"] {
        committed_lines(&mut s, "move", &[("exit", exit)]);
    }
    assert!(
        committed_lines(
            &mut s,
            "use_on",
            &[("item", "beast_drink"), ("target", "beasts")]
        )
        .contains("You win through hydration.")
    );
    let state = saved_state(&s);
    assert_eq!(state["props"]["player"]["beasts_asleep"], true);
    assert_eq!(state["props"]["player"]["notable_beasts_defeated"], false);
    assert_eq!(state["props"]["player"]["sword_taken"], false);
    assert!(
        state["rels"]["contained_in"]
            .as_array()
            .unwrap()
            .contains(&serde_json::json!(["sword", "cave_chamber"]))
    );
}

#[test]
fn last_orders_cold_boot_is_fatal_and_returned_boot_is_not_imaginary() {
    let mut dead = last_orders_session();
    boot_den(&mut dead);
    assert!(committed_lines(&mut dead, "use_boot_beasts", &[]).contains("Then they maul you."));
    assert_eq!(saved_state(&dead)["ended"], "cave_boot");

    let mut s = last_orders_session();
    boot_den(&mut s);
    committed_lines(&mut s, "ignite_boot", &[]);
    committed_lines(&mut s, "use_boot_beasts", &[]);
    return_from_den(&mut s);
    committed_lines(&mut s, "give_boot", &[("target", "bartender")]);
    for exit in ["tavern_north", "cellar_east"] {
        committed_lines(&mut s, "move", &[("exit", exit)]);
    }
    let arrival = committed_lines(&mut s, "move", &[("exit", "mouth_north")]);
    assert!(arrival.contains("empty hands"));
    assert!(!arrival.contains("Both look at the flaming boot"));
    assert!(room_text(&s).contains("back in residence"));
}

#[test]
fn last_orders_boot_text_route_and_kai_custody() {
    let text = play(
        "drink\nsteal from bartender\nnorth\ntake torch\nuse key\nnorth\n\
         use torch on boot\nuse boot on beasts\nsouth\nnorth\nrub boot on beasts\n\
         south\nwest\nsouth\ngive bartender boot\nq\n",
    );
    contains_all(
        &text,
        &[
            "Not frightened. Just... unwell.",
            "still their house",
            "iron tongs",
        ],
    );
    assert_eq!(text.matches("The beasts leave.").count(), 2);
    assert!(!text.contains("Command not understood."));
    let kai = play(&format!(
        "{CURIOSITY}west\nsteal from bartender\ngive kai boot\ngive boot to bartender\nq\n"
    ));
    contains_all(
        &kai,
        &[
            "forensic care",
            "He hands the boot back",
            "matching footwear",
        ],
    );
    assert!(!kai.contains("Command not understood."));
}

#[test]
fn last_orders_n_development_grass_and_damp_stone_text_routes_are_local() {
    let transcript = play(
        "inspect grass\nnorth\ninspect damp stone\nprod damp stone\n\
         poke grass\nsouth\neast\nexamine grass\nprod grass\nsit in grass\n\
         lick damp stone\nq\n",
    );
    contains_all(
        &transcript,
        &[
            "perfecting the colour 'basement'",
            "exactly as damp as advertised",
            "carrying more evidence than the raiders realise",
            "A beetle relocates without filing paperwork",
            "whenever your knees are ready",
        ],
    );
    assert_eq!(transcript.matches("Command not understood.").count(), 3);
    assert_eq!(transcript.matches("Committed step ").count(), 8);
}

#[test]
fn last_orders_floor_routes_follow_the_player_between_rooms() {
    let mut session = last_orders_session();
    let before = session.export_snapshot_json().unwrap();
    for target in ["cellar_floor", "mouth_floor", "den_floor", "forest_floor"] {
        assert!(matches!(
            session.step(event("inspect", &[("target", target)])),
            StepOutcome::Refused(_)
        ));
        assert_eq!(session.export_snapshot_json().unwrap(), before);
    }
    let transcript = play(
        "drink\ninspect floor\nnorth\nexamine floor\ntake torch\nuse key\n\
         inspect floor\nnorth\nexamine floor\nsouth\nwest\nsouth\neast\ninspect floor\nq\n",
    );
    let mut previous = 0;
    for expected in [
        "geological record of spilled ale",
        "opinions about drainage",
        "tasteful arrangement of grit",
        "several persuasive arguments for caution",
        "several excellent places to lose a key",
    ] {
        let index = transcript
            .find(expected)
            .unwrap_or_else(|| panic!("missing {expected:?}: {transcript}"));
        assert!(index >= previous, "floor responses out of order");
        previous = index;
    }
    assert!(!transcript.contains("Command not understood."));
    assert!(!transcript.contains("Be more specific."));
}

#[test]
fn last_orders_room_surfaces_resolve_only_in_their_own_rooms() {
    let mut session = last_orders_session();
    let before = session.export_snapshot_json().unwrap();
    for target in [
        "torch_bracket",
        "mouth_wall",
        "den_darkness",
        "forest",
        "path",
    ] {
        assert!(matches!(
            session.step(event("inspect", &[("target", target)])),
            StepOutcome::Refused(_)
        ));
        assert_eq!(session.export_snapshot_json().unwrap(), before);
    }
    let transcript = play(
        "drink\ninspect trophies\nprod lantern\ninspect forest\nnorth\n\
         examine torch bracket\ntake torch\nuse key\ninspect wall\ninspect stone\n\
         north\ninspect wall\npat darkness\nsouth\nwest\nsouth\neast\n\
         inspect forest\nprod path\ninspect trophies\nq\n",
    );
    contains_all(
        &transcript,
        &[
            "exhausted dignity of former side quests",
            "fear or poor maintenance",
            "somehow looks accusatory",
            "unreasonable quantity of geological confidence",
            "premium example of the local product",
            "extremely hostile guestbook",
            "For a moment, the void feels seen.",
            "refusing to be individually audited",
            "Navigation remains unchanged.",
        ],
    );
    assert_eq!(transcript.matches("Command not understood.").count(), 2);
    assert!(!transcript.contains("Be more specific."));
}

fn assert_context_scenery(session: &mut Session, action: &str, target: &str, expected: &[&str]) {
    let before = saved_state(session);
    assert_eq!(
        committed_lines(session, action, &[("target", target)]),
        expected.join("\n"),
        "{action}/{target}"
    );
    let after = saved_state(session);
    for field in ["props", "rels", "rng_state", "rng_seed", "ended"] {
        assert_eq!(before[field], after[field], "{action}/{target}/{field}");
    }
    let snapshot = session.export_snapshot_json().unwrap();
    session.restore_snapshot_bytes(snapshot.as_bytes()).unwrap();
    assert_eq!(session.export_snapshot_json().unwrap(), snapshot);
}

fn assert_all_context_scenery(session: &mut Session, target: &str, expected: &[&str]) {
    for action in ["inspect", "poke", "kick", "lick", "pet_scenery", "sit"] {
        assert_context_scenery(session, action, target, expected);
    }
}

#[test]
fn last_orders_open_door_overrides_every_standalone_verb() {
    let mut s = last_orders_session();
    let before = s.export_snapshot_json().unwrap();
    assert!(matches!(
        s.step(event("inspect", &[("target", "cellar_door")])),
        StepOutcome::Refused(_)
    ));
    assert_eq!(s.export_snapshot_json().unwrap(), before);
    committed_lines(&mut s, "drink", &[]);
    committed_lines(&mut s, "move", &[("exit", "tavern_north")]);
    assert_context_scenery(
        &mut s,
        "pet_scenery",
        "cellar_door",
        &["You pat the iron door. It remains locked but may now feel supported."],
    );
    committed_lines(&mut s, "take", &[("item", "torch")]);
    committed_lines(&mut s, "use_key", &[("item", "old_key")]);
    committed_lines(&mut s, "move", &[("exit", "mouth_west")]);
    assert_all_context_scenery(
        &mut s,
        "cellar_door",
        &[
            "The heavy iron door stands open now.",
            "The lock that once blocked the cave has been reduced to historical context.",
        ],
    );
    let text = play(
        "drink\nnorth\nexamine iron door\ntake torch\nuse key\nwest\n\
         pat cellar door\nq\n",
    );
    contains_all(
        &text,
        &[
            "subtlety a security vulnerability",
            "reduced to historical context",
        ],
    );
    assert!(!text.contains("Command not understood."));
}

#[test]
fn last_orders_eyes_and_den_reflect_permanent_defeat() {
    let mut s = last_orders_session();
    enter_beast_den(&mut s);
    committed_lines(&mut s, "pound_chest", &[]);
    assert_context_scenery(
        &mut s,
        "inspect",
        "bones",
        &[
            "You inspect the bones scattered around the den.",
            "Several were knocked out of place during the fight.",
            "The aftermath has achieved its own archaeology.",
        ],
    );
    assert_context_scenery(
        &mut s,
        "inspect",
        "den",
        &[
            "You inspect the beast den after the fight.",
            "The nest is disturbed and permanently empty now.",
            "One deep impact mark in the stone records where the argument ended.",
        ],
    );
    committed_lines(&mut s, "move", &[("exit", "den_south")]);
    assert_all_context_scenery(
        &mut s,
        "eyes",
        &[
            "There are no glowing eyes in the cave mouth now.",
            "Whatever watched you from the darkness has stayed gone.",
        ],
    );
}

#[test]
fn last_orders_eyes_distinguish_eviction_return_and_sleep() {
    let mut s = last_orders_session();
    boot_den(&mut s);
    committed_lines(&mut s, "ignite_boot", &[]);
    committed_lines(&mut s, "use_boot_beasts", &[]);
    committed_lines(&mut s, "move", &[("exit", "den_south")]);
    assert_all_context_scenery(
        &mut s,
        "eyes",
        &[
            "There are no glowing eyes watching from the cave mouth right now.",
            "Their absence feels temporary. Apparently flaming footwear is an eviction notice, not a change of address.",
        ],
    );
    committed_lines(&mut s, "move", &[("exit", "mouth_north")]);
    committed_lines(&mut s, "pet", &[("target", "beasts")]);
    committed_lines(&mut s, "pet", &[("target", "beasts")]);
    committed_lines(&mut s, "move", &[("exit", "den_south")]);
    assert_all_context_scenery(
        &mut s,
        "eyes",
        &[
            "A familiar pair of glowing eyes watches from deeper in the cave again.",
            "Apparently the footwear dispute did not terminate the tenancy.",
        ],
    );
    for exit in ["mouth_west", "cellar_south"] {
        committed_lines(&mut s, "move", &[("exit", exit)]);
    }
    committed_lines(&mut s, "give_boot", &[("target", "bartender")]);
    committed_lines(&mut s, "ask_about_beasts", &[("target", "bartender")]);
    for exit in ["tavern_north", "cellar_east", "mouth_north"] {
        committed_lines(&mut s, "move", &[("exit", exit)]);
    }
    committed_lines(
        &mut s,
        "use_on",
        &[("item", "beast_drink"), ("target", "beasts")],
    );
    committed_lines(&mut s, "move", &[("exit", "den_south")]);
    assert_all_context_scenery(
        &mut s,
        "eyes",
        &[
            "There are no glowing eyes watching from the cave mouth now.",
            "A distant, ridiculous snore confirms where their owners went.",
        ],
    );
}

#[test]
fn last_orders_cask_scorch_and_terminal_path() {
    for item in ["torch", "bartender_boot"] {
        let mut s = last_orders_session();
        let bindings = [("item", item)];
        let before = s.export_snapshot_json().unwrap();
        assert!(matches!(
            s.step(event("ignite_cask", &bindings)),
            StepOutcome::Refused(_)
        ));
        assert_eq!(s.export_snapshot_json().unwrap(), before);
        if item == "bartender_boot" {
            committed_lines(&mut s, "steal", &[("target", "bartender")]);
        }
        committed_lines(&mut s, "move", &[("exit", "tavern_north")]);
        assert!(
            committed_lines(&mut s, "inspect", &[("target", "cask")])
                .contains("handwriting that became illegal")
        );
        committed_lines(&mut s, "take", &[("item", "torch")]);
        if item == "bartender_boot" {
            let cold = s.export_snapshot_json().unwrap();
            assert!(matches!(
                s.step(event("ignite_cask", &bindings)),
                StepOutcome::Refused(_)
            ));
            assert_eq!(s.export_snapshot_json().unwrap(), cold);
            committed_lines(&mut s, "ignite_boot", &[]);
        }
        let response = committed_lines(&mut s, "ignite_cask", &bindings);
        assert!(response.contains("Doing that again would be a decision."));
        assert_eq!(
            saved_state(&s)["props"]["root_cellar"]["cask_scorched"],
            true
        );
        assert!(saved_state(&s)["ended"].is_null());
        assert!(room_text(&s).contains("fresh black scorch mark"));
        assert_all_context_scenery(
            &mut s,
            "cask",
            &[
                "One cask carries a fresh black scorch where you tested the torch.",
                "Something alcoholic sloshes inside with newly relevant menace.",
            ],
        );
        committed_lines(&mut s, "move", &[("exit", "cellar_south")]);
        let remote = s.export_snapshot_json().unwrap();
        assert!(matches!(
            s.step(event("ignite_cask", &bindings)),
            StepOutcome::Refused(_)
        ));
        assert_eq!(s.export_snapshot_json().unwrap(), remote);
        committed_lines(&mut s, "move", &[("exit", "tavern_north")]);
        let snapshot = s.export_snapshot_json().unwrap();
        s.restore_snapshot_bytes(snapshot.as_bytes()).unwrap();
        let ending = committed_lines(&mut s, "ignite_cask", &bindings);
        assert!(ending.contains("Ending: Last Orders"));
        assert!(ending.contains(if item == "bartender_boot" {
            "YOU TOOK MY BOOT AND MY PUB?"
        } else {
            "...what did you do?"
        }));
        assert_eq!(saved_state(&s)["ended"], "last_orders");
    }
    let text = play("north\ntake torch\nuse torch on cask\ninspect cask\nrub torch on cask\n");
    contains_all(
        &text,
        &["fresh black scorch", "Ending: Last Orders", "You lose."],
    );
    assert!(!text.contains("Command not understood."));
}

#[test]
fn last_orders_bartender_dousing_is_stateful_and_does_not_buy_a_drink() {
    for stolen in [false, true] {
        let mut s = last_orders_session();
        let torch = [("item", "torch"), ("target", "bartender")];
        let before = s.export_snapshot_json().unwrap();
        assert!(matches!(
            s.step(event("rub_drink_bartender", &[])),
            StepOutcome::Refused(_)
        ));
        assert_eq!(s.export_snapshot_json().unwrap(), before);
        committed_lines(&mut s, "drink", &[]);
        if stolen {
            committed_lines(&mut s, "steal", &[("target", "bartender")]);
        }
        committed_lines(&mut s, "move", &[("exit", "tavern_north")]);
        committed_lines(&mut s, "take", &[("item", "torch")]);
        let remote = s.export_snapshot_json().unwrap();
        assert!(matches!(
            s.step(event("rub_drink_face", &[])),
            StepOutcome::Refused(_)
        ));
        assert_eq!(s.export_snapshot_json().unwrap(), remote);
        committed_lines(&mut s, "move", &[("exit", "cellar_south")]);
        assert!(committed_lines(&mut s, "use_on", &torch).contains("freezing for twenty years"));
        assert!(committed_lines(&mut s, "use_on", &torch).contains("already on fire"));
        let before = saved_state(&s);
        let response = committed_lines(&mut s, "rub_drink_face", &[]);
        assert!(response.contains("I was warm."));
        assert!(response.contains(if stolen {
            "I miss normal customers."
        } else {
            "Refreshing. I hate it."
        }));
        let after = saved_state(&s);
        for field in ["coins", "drinks_bought", "bartender_boot_stolen"] {
            assert_eq!(
                before["props"]["player"][field],
                after["props"]["player"][field]
            );
        }
        assert_eq!(before["rels"], after["rels"]);
        assert_eq!(after["props"]["player"]["bartender_on_fire"], false);
        assert_eq!(after["props"]["player"]["bartender_hostile"], stolen);
        assert_eq!(after["props"]["bartender"]["extinguished"], true);
        assert_eq!(after["props"]["bartender"]["was_extinguished"], true);
        assert!(room_text(&s).contains("smell of damp wool"));
        let snapshot = s.export_snapshot_json().unwrap();
        s.restore_snapshot_bytes(snapshot.as_bytes()).unwrap();
        assert!(
            committed_lines(&mut s, "rub_drink_bartender", &[]).contains(if stolen {
                "moisturizing me with lager"
            } else {
                "spreading stain"
            })
        );
        committed_lines(&mut s, "use_on", &torch);
        let again = saved_state(&s);
        assert_eq!(again["props"]["player"]["bartender_on_fire"], true);
        assert_eq!(again["props"]["bartender"]["extinguished"], false);
        assert_eq!(again["props"]["bartender"]["was_extinguished"], true);
    }
    let text = play(
        "drink\nnorth\ntake torch\nsouth\nuse torch on bartender\n\
         rub ale on bartender face\nrub torch on bartender\nq\n",
    );
    contains_all(
        &text,
        &["I was warm.", "Refreshing. I hate it.", "damp wool"],
    );
    assert!(!text.contains("Command not understood."));
}

#[test]
fn last_orders_bartender_speech_rotates_and_restores_independent_pools() {
    let mut s = last_orders_session();
    let bartender = [("target", "bartender")];
    for expected in [
        "Secrets around here tend to go down before they go out.",
        "One coin buys one drink. Sometimes one drink buys something else.",
        "The End has doors that reward nosy people.",
        "Secrets around here tend to go down before they go out.",
    ] {
        assert!(committed_lines(&mut s, "speak", &bartender).contains(expected));
    }
    committed_lines(&mut s, "drink", &[]);
    assert!(
        committed_lines(&mut s, "speak", &bartender).contains("The cellar is colder than the ale.")
    );
    committed_lines(&mut s, "move", &[("exit", "tavern_north")]);
    let remote = s.export_snapshot_json().unwrap();
    assert!(matches!(
        s.step(event("speak", &bartender)),
        StepOutcome::Refused(_)
    ));
    assert_eq!(s.export_snapshot_json().unwrap(), remote);
    committed_lines(&mut s, "take", &[("item", "torch")]);
    committed_lines(&mut s, "move", &[("exit", "cellar_south")]);
    let torch = [("item", "torch"), ("target", "bartender")];
    committed_lines(&mut s, "use_on", &torch);
    assert!(committed_lines(&mut s, "speak", &bartender).contains("freezing for twenty years"));
    committed_lines(&mut s, "rub_drink_bartender", &[]);
    assert!(committed_lines(&mut s, "speak", &bartender).contains("I was warm."));
    committed_lines(&mut s, "use_on", &torch);
    let line = committed_lines(&mut s, "speak", &bartender);
    contains_all(
        &line,
        &[
            "No. You put me out last time. I remember summer now.",
            "I have developed opinions about that torch.",
        ],
    );
    committed_lines(&mut s, "steal", &bartender);
    let line = committed_lines(&mut s, "speak", &bartender);
    contains_all(
        &line,
        &[
            "You put me out last time and you still have my boot. Pick a grievance.",
            "I have developed opinions about that torch.",
        ],
    );
    let snap = s.export_snapshot_json().unwrap();
    let line = committed_lines(&mut s, "speak", &bartender);
    contains_all(
        &line,
        &[
            "Fire again? Fine. My sock was getting cold.",
            "Keep the torch where I can see it.",
        ],
    );
    s.restore_snapshot_bytes(snap.as_bytes()).unwrap();
    assert_eq!(committed_lines(&mut s, "speak", &bartender), line);
    committed_lines(&mut s, "give_boot", &bartender);
    let line = committed_lines(&mut s, "speak", &bartender);
    contains_all(
        &line,
        &[
            "I know how this ends. Warmth, betrayal, then lager.",
            "Keep the torch where I can see it.",
        ],
    );
}

#[test]
fn last_orders_dignity_is_local_once_and_requires_a_real_victory() {
    let mut s = last_orders_session();
    let bartender = [("target", "bartender")];
    assert!(committed_lines(&mut s, "steal_dignity", &[]).contains("Beat me at something first"));
    assert_eq!(
        saved_state(&s)["props"]["bartender_dialogue_state"]["dignity_stolen"],
        false
    );
    committed_lines(&mut s, "steal", &bartender);
    assert!(
        committed_lines(&mut s, "steal_dignity", &[]).contains("My dignity stays behind the bar")
    );
    committed_lines(&mut s, "move", &[("exit", "tavern_north")]);
    let before = s.export_snapshot_json().unwrap();
    assert!(matches!(
        s.step(event("steal_dignity", &[])),
        StepOutcome::Refused(r) if r.message.contains("cannot be appropriated remotely")
    ));
    assert_eq!(s.export_snapshot_json().unwrap(), before);
    committed_lines(&mut s, "move", &[("exit", "cellar_south")]);
    committed_lines(&mut s, "challenge_bartender_dance", &[]);
    for action in ["dance", "jig", "boogie"] {
        committed_lines(&mut s, action, &[]);
    }
    let result = committed_lines(&mut s, "steal_dignity", &[]);
    assert!(result.contains("I used to own a respectable establishment."));
    let after = saved_state(&s);
    assert_eq!(
        after["props"]["bartender_dialogue_state"]["dignity_stolen"],
        true
    );
    let snapshot = s.export_snapshot_json().unwrap();
    s.restore_snapshot_bytes(snapshot.as_bytes()).unwrap();
    assert!(
        committed_lines(&mut s, "steal_dignity", &[])
            .contains("You cannot steal what I no longer possess.")
    );
    let text = play(
        "steal bartender's dignity\nchallenge bartender to a dance-off\ndance\njig\nboogie\n\
         rob his dignity\nnick dignity\nq\n",
    );
    contains_all(
        &text,
        &[
            "Beat me at something first",
            "I used to own a respectable establishment.",
            "You cannot steal what I no longer possess.",
        ],
    );
    assert!(!text.contains("Command not understood."));
}

#[test]
fn last_orders_dignity_after_chair_combat_and_while_burning() {
    let mut s = last_orders_session();
    enter_beast_den(&mut s);
    committed_lines(&mut s, "pound_chest", &[]);
    committed_lines(&mut s, "take", &[("item", "sword")]);
    for exit in ["den_south", "mouth_west", "cellar_south"] {
        committed_lines(&mut s, "move", &[("exit", exit)]);
    }
    committed_lines(
        &mut s,
        "use_on",
        &[("item", "torch"), ("target", "bartender")],
    );
    assert!(committed_lines(&mut s, "steal_dignity", &[]).contains("behind the flames"));
    committed_lines(&mut s, "fight", &[("target", "bartender")]);
    assert!(
        committed_lines(&mut s, "steal_dignity", &[]).contains("what survived the chair incident")
    );
}

#[test]
fn last_orders_lick_rotations_and_one_shot_skincare() {
    let mut s = last_orders_session();
    let first = committed_lines(&mut s, "lick_bartender", &[]);
    contains_all(
        &first,
        &[
            "immediate professional consequences",
            "definition of skincare",
        ],
    );
    let saved = s.export_snapshot_json().unwrap();
    let second = committed_lines(&mut s, "lick_bartender", &[]);
    assert!(second.contains("Twice is a policy decision."));
    assert!(!second.contains("definition of skincare"));
    s.restore_snapshot_bytes(saved.as_bytes()).unwrap();
    assert_eq!(committed_lines(&mut s, "lick_bartender", &[]), second);
    committed_lines(&mut s, "drink", &[]);
    let bartender = [("target", "bartender")];
    committed_lines(&mut s, "steal", &bartender);
    assert!(committed_lines(&mut s, "lick_bartender", &[]).contains("enough intimacy"));
    committed_lines(&mut s, "move", &[("exit", "tavern_north")]);
    let remote = s.export_snapshot_json().unwrap();
    assert!(matches!(
        s.step(event("lick_bartender", &[])),
        StepOutcome::Refused(_)
    ));
    assert_eq!(s.export_snapshot_json().unwrap(), remote);
    committed_lines(&mut s, "take", &[("item", "torch")]);
    committed_lines(&mut s, "ignite_boot", &[]);
    committed_lines(&mut s, "move", &[("exit", "cellar_south")]);
    assert!(committed_lines(&mut s, "lick_bartender", &[]).contains("flaming stolen boot"));
    committed_lines(&mut s, "use_boot_bartender", &[]);
    assert!(committed_lines(&mut s, "lick_bartender", &[]).contains("complete inventory"));
    let text = play("lick bartender\ntaste the barkeep\nnorth\nlick bartender\nq\n");
    contains_all(
        &text,
        &["definition of skincare", "Twice is a policy decision."],
    );
    assert_eq!(text.matches("definition of skincare").count(), 1);
    assert_eq!(text.matches("Command not understood.").count(), 1);
}

#[test]
fn last_orders_beast_speech_is_stateful_and_absence_is_not_presence() {
    let mut s = last_orders_session();
    enter_beast_den(&mut s);
    let beasts = [("target", "beasts")];
    assert!(committed_lines(&mut s, "speak", &beasts).contains("low chittering growl"));
    assert!(
        committed_lines(&mut s, "speak_beasts_in_den", &[]).contains("opinions, all of them teeth")
    );
    committed_lines(&mut s, "pet", &beasts);
    assert!(committed_lines(&mut s, "speak", &beasts).contains("confused rumbling noise"));
    committed_lines(&mut s, "pet", &beasts);
    assert!(committed_lines(&mut s, "speak", &beasts).contains("very dry tongue"));
    for exit in ["den_south", "mouth_west", "cellar_south"] {
        committed_lines(&mut s, "move", &[("exit", exit)]);
    }
    committed_lines(&mut s, "speak", &[("target", "bartender")]);
    for exit in ["tavern_north", "cellar_east", "mouth_north"] {
        committed_lines(&mut s, "move", &[("exit", exit)]);
    }
    committed_lines(
        &mut s,
        "use_on",
        &[("item", "beast_drink"), ("target", "beasts")],
    );
    assert!(committed_lines(&mut s, "speak", &beasts).contains("tiny dream-chuff"));
    let saved = s.export_snapshot_json().unwrap();
    let next = committed_lines(&mut s, "speak", &beasts);
    assert!(next.contains("answers without waking"));
    s.restore_snapshot_bytes(saved.as_bytes()).unwrap();
    assert_eq!(committed_lines(&mut s, "speak", &beasts), next);
    let mut s = last_orders_session();
    enter_beast_den(&mut s);
    committed_lines(&mut s, "pound_chest", &[]);
    let before = s.export_snapshot_json().unwrap();
    assert!(matches!(
        s.step(event("speak", &beasts)),
        StepOutcome::Refused(_)
    ));
    assert_eq!(s.export_snapshot_json().unwrap(), before);
    assert!(committed_lines(&mut s, "speak_beasts_in_den", &[]).contains("one distant drip"));
    assert!(committed_lines(&mut s, "speak_beasts_in_den", &[]).contains("no longer here"));
    let text = play(
        "speak beasts\ndrink\nnorth\ntake torch\nuse key\nnorth\nchat monster\npound chest\n\
         talk to beasts\nspeak beasts\nsouth\nspeak beasts\nq\n",
    );
    contains_all(
        &text,
        &["low chittering growl", "one distant drip", "no longer here"],
    );
    assert_eq!(text.matches("Command not understood.").count(), 2);
}

#[test]
fn last_orders_raider_speech_independent_active_and_defeated_cycles() {
    let mut s = last_orders_session();
    let raiders = [("target", "raiders")];
    committed_lines(&mut s, "move", &[("exit", "tavern_east")]);
    for expected in [
        "discovered this path first",
        "It is a public path, Mags.",
        "facts are becoming unhelpful",
        "Four points. Sword-adjacent.",
        "bought that fork at breakfast",
        "Acquisition history",
        "organised raiding company",
        "treasury is in a biscuit tin",
        "Lean structure. Low overheads.",
        "discovered this path first",
    ] {
        assert!(committed_lines(&mut s, "speak", &raiders).contains(expected));
    }
    committed_lines(&mut s, "move", &[("exit", "forest_west")]);
    enter_beast_den(&mut s);
    committed_lines(&mut s, "pound_chest", &[]);
    committed_lines(&mut s, "take", &[("item", "sword")]);
    for exit in ["den_south", "mouth_west", "cellar_south", "tavern_east"] {
        committed_lines(&mut s, "move", &[("exit", exit)]);
    }
    committed_lines(&mut s, "fight", &raiders);
    assert!(committed_lines(&mut s, "speak", &raiders).contains("conducting a tactical surrender"));
    let snap = s.export_snapshot_json().unwrap();
    let line = committed_lines(&mut s, "speak", &raiders);
    assert!(line.contains("We lost."));
    s.restore_snapshot_bytes(snap.as_bytes()).unwrap();
    assert_eq!(committed_lines(&mut s, "speak", &raiders), line);
    let text = play("east\nchat bandits\ntalk to raider\nq\n");
    contains_all(&text, &["discovered this path first", "public path"]);
    assert!(!text.contains("Command not understood."));
}

#[test]
fn last_orders_boot_ignition_is_not_restitution() {
    let mut s = last_orders_session();
    let bartender = [("target", "bartender")];
    let before = s.export_snapshot_json().unwrap();
    assert!(matches!(
        s.step(event("use_boot_bartender", &[])),
        StepOutcome::Refused(_)
    ));
    assert_eq!(s.export_snapshot_json().unwrap(), before);
    committed_lines(&mut s, "drink", &[]);
    committed_lines(&mut s, "steal", &bartender);
    assert!(committed_lines(&mut s, "use_boot_bartender", &[]).contains("NOT the same"));
    committed_lines(&mut s, "move", &[("exit", "tavern_north")]);
    committed_lines(&mut s, "take", &[("item", "torch")]);
    committed_lines(&mut s, "ignite_boot", &[]);
    let remote = s.export_snapshot_json().unwrap();
    assert!(matches!(
        s.step(event("use_boot_bartender", &[])),
        StepOutcome::Refused(_)
    ));
    assert_eq!(s.export_snapshot_json().unwrap(), remote);
    committed_lines(&mut s, "move", &[("exit", "cellar_south")]);
    let response = committed_lines(&mut s, "use_boot_bartender", &[]);
    contains_all(&response, &["FWOOMPH", "weaponised my own boot"]);
    let state = saved_state(&s);
    assert_eq!(state["props"]["player"]["bartender_on_fire"], true);
    assert_eq!(state["props"]["bartender_boot"]["boot_on_fire"], true);
    assert_eq!(state["props"]["player"]["bartender_boot_stolen"], true);
    assert!(
        state["rels"]["contained_in"]
            .as_array()
            .unwrap()
            .contains(&serde_json::json!(["bartender_boot", "player"]))
    );
    assert!(committed_lines(&mut s, "use_boot_bartender", &[]).contains("enough fire"));
    committed_lines(&mut s, "rub_drink_bartender", &[]);
    assert!(
        committed_lines(&mut s, "use_boot_bartender", &[]).contains("I hate that this helped.")
    );
    let state = saved_state(&s);
    assert_eq!(state["props"]["bartender"]["extinguished"], false);
    assert_eq!(state["props"]["bartender"]["was_extinguished"], true);
    let text = play(
        "drink\nsteal from bartender\nnorth\ntake torch\nuse torch on boot\nsouth\n\
         use flaming boot on bartender\nrub boot on barkeep\nq\n",
    );
    contains_all(&text, &["weaponised my own boot", "enough fire"]);
    assert!(!text.contains("Command not understood."));
}

#[test]
fn last_orders_character_flavour_preserves_rank_and_locality() {
    let mut s = last_orders_session();
    let bartender = [("target", "bartender")];
    assert!(committed_lines(&mut s, "inspect_bartender", &[]).contains("His apron has survived"));
    committed_lines(&mut s, "steal", &bartender);
    committed_lines(&mut s, "move", &[("exit", "tavern_north")]);
    let before = s.export_snapshot_json().unwrap();
    assert!(matches!(
        s.step(event("poke_character", &bartender)),
        StepOutcome::Refused(_)
    ));
    assert_eq!(s.export_snapshot_json().unwrap(), before);
    committed_lines(&mut s, "take", &[("item", "torch")]);
    committed_lines(&mut s, "move", &[("exit", "cellar_south")]);
    committed_lines(
        &mut s,
        "use_on",
        &[("item", "torch"), ("target", "bartender")],
    );
    assert!(committed_lines(&mut s, "inspect_bartender", &[]).contains("Stop auditing me."));
    assert!(committed_lines(&mut s, "pet", &bartender).contains("Affection is closed."));
    assert!(
        committed_lines(&mut s, "poke_character", &bartender)
            .contains("visual summary is devastatingly efficient")
    );
    let text = play(
        "steal from bartender\nnorth\ntake torch\nsouth\nuse torch on bartender\n\
         examine barkeep\nprod bartender\nstroke bartender\nq\n",
    );
    contains_all(
        &text,
        &[
            "Stop auditing me.",
            "visual summary",
            "Affection is closed.",
        ],
    );
    assert!(!text.contains("Command not understood."));
}

#[test]
fn last_orders_beast_verbs_distinguish_lethal_and_safe_states() {
    let compiled = compile_secret(&core());
    for (action, expected) in [
        ("poke_character", "Peer review is immediate"),
        ("lick_character", "having found common ground"),
        ("kick_character", "excellent footwork"),
        ("sit_character", "seating experiment ends"),
    ] {
        let mut s = Session::new(compiled.clone(), 42);
        enter_beast_den(&mut s);
        let beasts = [("target", "beasts")];
        let text = committed_lines(&mut s, action, &beasts);
        assert!(text.contains(expected));
        assert_eq!(saved_state(&s)["ended"], "cave_mauling");
    }
    let mut s = Session::new(compiled, 42);
    enter_beast_den(&mut s);
    let beasts = [("target", "beasts")];
    committed_lines(&mut s, "pet", &beasts);
    committed_lines(&mut s, "pet", &beasts);
    assert!(committed_lines(&mut s, "inspect_character", &beasts).contains("customer service"));
    assert!(committed_lines(&mut s, "poke_character", &beasts).contains("disappointment"));
    assert!(committed_lines(&mut s, "sit_character", &beasts).contains("beverage order"));
    assert!(saved_state(&s)["ended"].is_null());
    let text = play("drink\nnorth\ntake torch\nuse key\nnorth\nlick beast\nq\n");
    contains_all(&text, &["having found common ground", "You lose."]);
    assert!(!text.contains("Command not understood."));
}

#[test]
fn last_orders_sword_combat_and_raider_rank_preserve_custody() {
    let mut s = last_orders_session();
    committed_lines(&mut s, "steal", &[("target", "bartender")]);
    enter_beast_den(&mut s);
    committed_lines(&mut s, "pound_chest", &[]);
    committed_lines(&mut s, "take", &[("item", "sword")]);
    let before = s.export_snapshot_json().unwrap();
    assert!(matches!(
        s.step(event("use_sword_bartender", &[])),
        StepOutcome::Refused(_)
    ));
    assert_eq!(s.export_snapshot_json().unwrap(), before);
    for exit in ["den_south", "mouth_west", "cellar_south"] {
        committed_lines(&mut s, "move", &[("exit", exit)]);
    }
    committed_lines(
        &mut s,
        "use_on",
        &[("item", "torch"), ("target", "bartender")],
    );
    let response = committed_lines(&mut s, "use_sword_bartender", &[]);
    contains_all(
        &response,
        &[
            "NOW THIS IS HOSPITALITY.",
            "Sword meets chair.",
            "already have the cellar key",
        ],
    );
    assert_eq!(
        saved_state(&s)["props"]["player"]["bartender_defeated"],
        true
    );
    assert!(committed_lines(&mut s, "inspect_bartender", &[]).contains("findings sealed"));
    assert!(committed_lines(&mut s, "use_sword_bartender", &[]).contains("already surrendered"));
    committed_lines(&mut s, "move", &[("exit", "tavern_east")]);
    let raiders = [("target", "raiders")];
    assert!(
        committed_lines(&mut s, "inspect_character", &raiders)
            .contains("fear the answers are chronological")
    );
    assert!(saved_state(&s)["ended"].is_null());
    assert!(
        saved_state(&s)["rels"]["contained_in"]
            .as_array()
            .unwrap()
            .contains(&serde_json::json!(["sword", "player"]))
    );
}

#[test]
fn last_orders_impossible_gifts_are_consumed_once_without_winning() {
    let mut s = last_orders_session();
    let bartender = [("target", "bartender")];
    committed_lines(&mut s, "move", &[("exit", "tavern_north")]);
    for _ in 0..20 {
        committed_lines(&mut s, "drink", &[]);
    }
    let before = s.export_snapshot_json().unwrap();
    assert!(matches!(
        s.step(event("give_impossible", &bartender)),
        StepOutcome::Refused(_)
    ));
    assert_eq!(s.export_snapshot_json().unwrap(), before);
    committed_lines(&mut s, "move", &[("exit", "cellar_south")]);
    let text = committed_lines(&mut s, "give_impossible", &bartender);
    assert!(text.contains("I preferred being on fire."));
    let state = saved_state(&s);
    assert_eq!(
        state["props"]["drink_history"]["impossible_recipient"],
        "bartender"
    );
    assert!(state["ended"].is_null());
    assert_eq!(state["props"]["player"]["victory"], false);
    assert!(
        !state["rels"]["contained_in"]
            .as_array()
            .unwrap()
            .contains(&serde_json::json!(["impossible_drink", "player"]))
    );
    let saved = s.export_snapshot_json().unwrap();
    s.restore_snapshot_bytes(saved.as_bytes()).unwrap();
    assert!(matches!(
        s.step(event("give_impossible", &bartender)),
        StepOutcome::Refused(_)
    ));
    assert_eq!(s.export_snapshot_json().unwrap(), saved);
    committed_lines(&mut s, "move", &[("exit", "tavern_north")]);
    committed_lines(&mut s, "drink", &[]);
    assert!(
        !saved_state(&s)["rels"]["contained_in"]
            .as_array()
            .unwrap()
            .contains(&serde_json::json!(["impossible_drink", "player"]))
    );
}

#[test]
fn last_orders_impossible_gifts_keep_recipient_specific_context() {
    let thirst = "drink\n".repeat(20);
    let den = "drink\nnorth\ntake torch\nuse key\nnorth\n";
    for (script, expected) in [
        (
            format!("east\n{thirst}offer impossible drink to bandit\nq\n"),
            "four raiders",
        ),
        (
            format!("{den}{thirst}give impossible drink to beast\nq\n"),
            "Metaphysics is not diplomacy.",
        ),
        (
            format!("{den}{thirst}pet beasts\npet beasts\ngive impossible to beasts\nq\n"),
            "They are still thirsty.",
        ),
        (
            format!(
                "{den}{thirst}pet beasts\npet beasts\nsouth\nwest\nsouth\n\
                 speak bartender\nnorth\neast\nnorth\nuse beast drink on beasts\n\
                 offer impossible drink to beasts\nq\n"
            ),
            "dreamed themselves a new playmate",
        ),
        (
            format!(
                "north\n{thirst}south\n{CURIOSITY}west\n\
                 offer impossible drink to kai\nq\n"
            ),
            "take notes.",
        ),
    ] {
        let text = play(&script);
        assert!(text.contains(expected), "{text}");
        assert!(!text.contains("Command not understood."), "{text}");
        assert!(!text.contains("The adventure has ended."), "{text}");
    }
}

#[test]
fn last_orders_item_catalogue_matches_all_241_pinned_rows() {
    let payload: serde_json::Value = serde_json::from_slice(include_bytes!(
        "../../../fixtures/last_orders/interaction_payload.json"
    ))
    .unwrap();
    let register: serde_json::Value = serde_json::from_slice(include_bytes!(
        "../../../fixtures/last_orders/item_interaction_cases.json"
    ))
    .unwrap();
    assert_eq!(register["source_commit"], payload["source_commit"]);
    let cases = register["cases"].as_array().unwrap();
    assert_eq!(cases.len(), 241);
    let owned = [
        "old_key",
        "torch",
        "sword",
        "bartender_boot",
        "crumpled_map",
        "beast_drink",
        "impossible_drink",
    ];
    let lowered = core();
    let mut checked = 0;
    // Synthetic admission contexts test the literal table independently of
    // progression. The separate playable-route test proves real acquisition.
    for room in [
        "tavern",
        "root_cellar",
        "cave_entrance",
        "cave_chamber",
        "forest_path",
    ] {
        let mut raw: serde_json::Value = serde_json::from_slice(&lowered).unwrap();
        let edges = raw["initial_relations"].as_array_mut().unwrap();
        for edge in edges.iter_mut() {
            if edge["rel"] == "located_in" && edge["from"] == "player" {
                edge["to"] = serde_json::json!(room);
            }
        }
        edges.retain(|edge| {
            edge["rel"] != "contained_in" || !owned.contains(&edge["from"].as_str().unwrap())
        });
        for item in owned {
            edges.push(serde_json::json!({
                "rel": "contained_in", "from": item, "to": "player"
            }));
        }
        let compiled = compile_secret(&serde_json::to_vec(&raw).unwrap());
        let mut session = Session::new(compiled, 42);
        for case in cases.iter().filter(|case| case["room"] == room) {
            let ordinal = case["ordinal"].as_u64().unwrap() as usize;
            let action = case["action"].as_str().unwrap();
            let item = case["item"].as_str().unwrap();
            let target = case["target"].as_str().unwrap();
            let expected = payload["static"][ordinal]["lines"]
                .as_array()
                .unwrap()
                .iter()
                .map(|line| line.as_str().unwrap())
                .collect::<Vec<_>>()
                .join("\n");
            let before = saved_state(&session);
            for _ in 0..2 {
                let actual =
                    committed_lines(&mut session, action, &[("item", item), ("target", target)]);
                assert_eq!(actual, expected, "source row {ordinal}");
                let after = saved_state(&session);
                for field in ["props", "rels", "rng_state", "rng_seed", "ended"] {
                    assert_eq!(before[field], after[field], "row {ordinal}/{field}");
                }
            }
            checked += 1;
        }
        let snapshot = session.export_snapshot_json().unwrap();
        session.restore_snapshot_bytes(snapshot.as_bytes()).unwrap();
        assert_eq!(session.export_snapshot_json().unwrap(), snapshot);
    }
    assert_eq!(checked, 241);
}

#[test]
fn last_orders_item_catalogue_guards_ownership_scope_and_authored_pairs() {
    let mut s = last_orders_session();
    let key_chair = [("item", "old_key"), ("target", "chair")];
    let missing = s.export_snapshot_json().unwrap();
    assert!(matches!(
        s.step(event("rub_item_scenery", &key_chair)),
        StepOutcome::Refused(_)
    ));
    assert_eq!(s.export_snapshot_json().unwrap(), missing);
    committed_lines(&mut s, "drink", &[]);
    let line = committed_lines(&mut s, "rub_item_scenery", &key_chair);
    assert!(line.contains("chair has survived worse customers"));
    committed_lines(&mut s, "move", &[("exit", "tavern_north")]);
    let remote = s.export_snapshot_json().unwrap();
    assert!(matches!(
        s.step(event("rub_item_scenery", &key_chair)),
        StepOutcome::Refused(_)
    ));
    assert_eq!(s.export_snapshot_json().unwrap(), remote);
    let key_torch = [("item", "old_key"), ("target", "torch")];
    assert!(committed_lines(&mut s, "use_item_item", &key_torch).contains("secondary profession"));
    committed_lines(&mut s, "take", &[("item", "torch")]);
    assert!(committed_lines(&mut s, "rub_item_item", &key_torch).contains("burning timber"));
    let unsupported = s.export_snapshot_json().unwrap();
    assert!(matches!(
        s.step(event(
            "use_item_item",
            &[("item", "old_key"), ("target", "old_key")]
        )),
        StepOutcome::Refused(_)
    ));
    assert_eq!(s.export_snapshot_json().unwrap(), unsupported);
    committed_lines(&mut s, "use_key", &[("item", "old_key")]);
    let wrong_room = s.export_snapshot_json().unwrap();
    assert!(matches!(
        s.step(event("use_item_item", &key_torch)),
        StepOutcome::Refused(_)
    ));
    assert_eq!(s.export_snapshot_json().unwrap(), wrong_room);
}

#[test]
fn last_orders_item_text_routes_preserve_existing_special_mechanics() {
    let text = play(
        "drink\nrub key on chair\nsteal from bartender\nuse boot on wall\n\
         north\nuse key on torch\ntake torch\nrub old key on torch\n\
         use torch on boot\nuse boot on damp stone\nuse torch on cask\n\
         use key on cellar door\nuse torch on wall\nq\n",
    );
    contains_all(
        &text,
        &[
            "chair has survived worse customers",
            "boot becomes spiritually worse",
            "secondary profession",
            "burning timber",
            "leather catches",
            "The fire goes out.",
            "dry oak blackens",
            "iron door groans open",
            "Scratches appear",
        ],
    );
    assert!(!text.contains("Command not understood."), "{text}");
    assert!(!text.contains("The adventure has ended."), "{text}");
}

#[test]
fn last_orders_remaining_scenery_and_abstract_operands_match_source() {
    let payload: serde_json::Value = serde_json::from_slice(include_bytes!(
        "../../../fixtures/last_orders/interaction_payload.json"
    ))
    .unwrap();
    let register: serde_json::Value = serde_json::from_slice(include_bytes!(
        "../../../fixtures/last_orders/scenery_currency_cases.json"
    ))
    .unwrap();
    assert_eq!(register["source_commit"], payload["source_commit"]);
    let cases = register["cases"].as_array().unwrap();
    assert_eq!(cases.len(), 107);
    let owned = [
        "old_key",
        "torch",
        "sword",
        "bartender_boot",
        "crumpled_map",
        "beast_drink",
        "impossible_drink",
    ];
    let lowered = core();
    let mut checked = 0;
    for room in [
        "tavern",
        "root_cellar",
        "cave_entrance",
        "cave_chamber",
        "forest_path",
    ] {
        let mut raw: serde_json::Value = serde_json::from_slice(&lowered).unwrap();
        let player = raw["entities"]
            .as_array_mut()
            .unwrap()
            .iter_mut()
            .find(|e| e["id"] == "player")
            .unwrap();
        player["props"] = serde_json::json!({"coins": 1, "drinks_bought": 1});
        let edges = raw["initial_relations"].as_array_mut().unwrap();
        for edge in edges.iter_mut() {
            if edge["rel"] == "located_in" && edge["from"] == "player" {
                edge["to"] = serde_json::json!(room);
            }
        }
        edges.retain(|edge| {
            edge["rel"] != "contained_in" || !owned.contains(&edge["from"].as_str().unwrap())
        });
        for item in owned {
            edges.push(serde_json::json!({
                "rel": "contained_in", "from": item, "to": "player"
            }));
        }
        let compiled = compile_secret(&serde_json::to_vec(&raw).unwrap());
        let mut session = Session::new(compiled, 42);
        for case in cases.iter().filter(|case| case["room"] == room) {
            let ordinal = case["ordinal"].as_u64().unwrap() as usize;
            let action = case["action"].as_str().unwrap();
            let target = case["target"].as_str().unwrap();
            let mut bindings = vec![("target", target)];
            if let Some(item) = case["item"].as_str() {
                bindings.push(("item", item));
            }
            let expected = payload["static"][ordinal]["lines"]
                .as_array()
                .unwrap()
                .iter()
                .map(|line| line.as_str().unwrap())
                .collect::<Vec<_>>()
                .join("\n");
            let before = saved_state(&session);
            for _ in 0..2 {
                let actual = committed_lines(&mut session, action, &bindings);
                assert_eq!(actual, expected, "source row {ordinal}");
                let after = saved_state(&session);
                let mut expected_props = before["props"].clone();
                if case["source"] == "coin" && target.ends_with("_wall") {
                    expected_props["interaction_history"]["stone_capitalism"] =
                        serde_json::json!(true);
                }
                assert_eq!(after["props"], expected_props, "row {ordinal}");
                for field in ["rels", "rng_state", "rng_seed", "ended"] {
                    assert_eq!(before[field], after[field], "row {ordinal}/{field}");
                }
            }
            checked += 1;
        }
        let snapshot = session.export_snapshot_json().unwrap();
        session.restore_snapshot_bytes(snapshot.as_bytes()).unwrap();
        assert_eq!(session.export_snapshot_json().unwrap(), snapshot);
    }
    assert_eq!(checked, 107);
}

#[test]
fn last_orders_currency_is_not_consumed_and_ale_is_room_local() {
    let mut s = last_orders_session();
    let wall = [("target", "tavern_wall")];
    let chair = [("target", "chair")];
    let before = s.export_snapshot_json().unwrap();
    assert!(matches!(
        s.step(event("use_drink_scenery", &chair)),
        StepOutcome::Refused(_)
    ));
    assert_eq!(s.export_snapshot_json().unwrap(), before);
    let text = committed_lines(&mut s, "use_coin_scenery", &wall);
    assert!(text.contains("wait for capitalism"));
    assert_eq!(saved_state(&s)["props"]["player"]["coins"], "1");
    assert_eq!(
        saved_state(&s)["props"]["interaction_history"]["stone_capitalism"],
        true
    );
    let snap = s.export_snapshot_json().unwrap();
    s.restore_snapshot_bytes(snap.as_bytes()).unwrap();
    assert!(
        committed_lines(&mut s, "rub_coin_scenery", &wall).contains("economy remains unstable")
    );
    committed_lines(&mut s, "drink", &[]);
    let empty = s.export_snapshot_json().unwrap();
    assert!(matches!(
        s.step(event("use_coin_scenery", &wall)),
        StepOutcome::Refused(_)
    ));
    assert_eq!(s.export_snapshot_json().unwrap(), empty);
    assert!(committed_lines(&mut s, "use_drink_scenery", &chair).contains("a worse chair"));
    committed_lines(&mut s, "move", &[("exit", "tavern_north")]);
    let remote = s.export_snapshot_json().unwrap();
    assert!(matches!(
        s.step(event("use_drink_scenery", &chair)),
        StepOutcome::Refused(_)
    ));
    assert_eq!(s.export_snapshot_json().unwrap(), remote);
    committed_lines(&mut s, "take", &[("item", "cellar_coin")]);
    assert!(
        committed_lines(&mut s, "use_coin_scenery", &[("target", "cellar_wall")])
            .contains("no liquidity")
    );
    assert_eq!(saved_state(&s)["props"]["player"]["coins"], "1");
}

#[test]
fn last_orders_missing_scenery_preserves_defeat_overlay_and_scoped_aliases() {
    let mut s = last_orders_session();
    enter_beast_den(&mut s);
    let stone = [("target", "den_stone")];
    assert!(committed_lines(&mut s, "inspect", &stone).contains("completely innocent"));
    committed_lines(&mut s, "pound_chest", &[]);
    assert!(committed_lines(&mut s, "inspect", &stone).contains("Fresh scrape marks"));
    let text = play(
        "inspect sign\nuse coin on wall\ndrink\nuse ale on chair\n\
         north\ntake coin\ntake torch\nuse key\ninspect stone\nnorth\n\
         inspect stone\npound chest\ninspect stone\nsouth\nwest\nsouth\neast\n\
         inspect spoon\ninspect fork\nuse coin on fork\nq\n",
    );
    contains_all(
        &text,
        &[
            "NO REFUNDS AFTER THE SECOND DRINK",
            "wait for capitalism",
            "a worse chair",
            "completely innocent",
            "Fresh scrape marks",
            "unsuitable for war",
            "tactical doctrine of a picnic",
        ],
    );
    assert!(!text.contains("Command not understood."), "{text}");
}

#[test]
fn last_orders_personal_space_character_operands_and_face_routes() {
    let text = play(
        "inspect bartender face\nuse coin on bartender face\nuse mug on bartender\n\
         drink\nuse key on bartender face\nrub ale on bartender face\nlick bartender face\n\
         north\ntake coin\ntake torch\nsouth\nbuy map\nuse map on bartender\n\
         use torch on bartender\nuse map on bartender\nrub ale on bartender\n\
         rub map on bartender\nnorth\nuse map on bartender\nq\n",
    );
    contains_all(
        &text,
        &[
            "weathered look",
            "Do I look coin-operated?",
            "A complete economic cycle.",
            "Still a key.",
            "I gave you access to the plot.",
            "Looks accurate.",
            "Do not make this one shorter.",
            "Cartographic towelling.",
        ],
    );
    assert_eq!(text.matches("Command not understood.").count(), 1);
    // Ale on the face records the same one-time event as licking.
    assert!(!text.contains("definition of skincare"));
}

#[test]
fn last_orders_character_item_rank_preserves_noncombat_and_custody() {
    let mut s = last_orders_session();
    let bartender = [("target", "bartender")];
    let raiders = [("target", "raiders")];
    let map = [("item", "crumpled_map"), ("target", "raiders")];
    committed_lines(&mut s, "drink", &[]);
    committed_lines(&mut s, "steal", &bartender);
    committed_lines(&mut s, "move", &[("exit", "tavern_north")]);
    committed_lines(&mut s, "take", &[("item", "cellar_coin")]);
    committed_lines(&mut s, "take", &[("item", "torch")]);
    committed_lines(&mut s, "move", &[("exit", "cellar_south")]);
    committed_lines(&mut s, "buy_map", &[]);
    let remote = s.export_snapshot_json().unwrap();
    assert!(matches!(
        s.step(event("use_portable_character", &map)),
        StepOutcome::Refused(_)
    ));
    assert_eq!(s.export_snapshot_json().unwrap(), remote);
    committed_lines(&mut s, "move", &[("exit", "tavern_east")]);
    assert!(
        committed_lines(&mut s, "use_portable_character", &map).contains("operational setbacks")
    );
    assert!(
        committed_lines(&mut s, "rub_portable_character", &map)
            .contains("The boot tells us what you did there")
    );
    let state = saved_state(&s);
    assert_eq!(state["props"]["player"]["raiders_defeated"], false);
    assert!(state["ended"].is_null());
    assert!(
        state["rels"]["contained_in"]
            .as_array()
            .unwrap()
            .contains(&serde_json::json!(["crumpled_map", "player"]))
    );
    assert!(
        committed_lines(
            &mut s,
            "use_portable_character",
            &[("item", "bartender_boot"), raiders[0]]
        )
        .contains("Armour for a very large hand.")
    );
}

#[test]
fn last_orders_beast_item_rank_and_rub_hydration_are_transactional() {
    let mut s = last_orders_session();
    let beasts = [("target", "beasts")];
    let key = [("item", "old_key"), beasts[0]];
    let map = [("item", "crumpled_map"), beasts[0]];
    committed_lines(&mut s, "drink", &[]);
    committed_lines(&mut s, "move", &[("exit", "tavern_north")]);
    committed_lines(&mut s, "take", &[("item", "cellar_coin")]);
    committed_lines(&mut s, "take", &[("item", "torch")]);
    committed_lines(&mut s, "move", &[("exit", "cellar_south")]);
    committed_lines(&mut s, "buy_map", &[]);
    committed_lines(&mut s, "move", &[("exit", "tavern_north")]);
    committed_lines(&mut s, "use_key", &[("item", "old_key")]);
    committed_lines(&mut s, "move", &[("exit", "mouth_north")]);
    assert!(committed_lines(&mut s, "use_portable_character", &map).contains("map may actually"));
    assert_eq!(
        saved_state(&s)["props"]["interaction_history"]["map_chewed_by_beasts"],
        true
    );
    committed_lines(&mut s, "pet", &beasts);
    committed_lines(&mut s, "pet", &beasts);
    assert!(committed_lines(&mut s, "use_portable_character", &key).contains("Locksmithing"));
    for _ in 0..20 {
        committed_lines(&mut s, "drink", &[]);
    }
    let impossible = [("item", "impossible_drink"), beasts[0]];
    assert!(
        committed_lines(&mut s, "use_portable_character", &impossible)
            .contains("not a philosophical incident")
    );
    return_from_den(&mut s);
    committed_lines(&mut s, "speak", &[("target", "bartender")]);
    for exit in ["tavern_north", "cellar_east", "mouth_north"] {
        committed_lines(&mut s, "move", &[("exit", exit)]);
    }
    assert!(
        committed_lines(
            &mut s,
            "rub_portable_character",
            &[("item", "beast_drink"), beasts[0]]
        )
        .contains("win through hydration")
    );
    assert!(
        committed_lines(&mut s, "use_portable_character", &map)
            .contains("destination it can describe accurately: here")
    );
    assert!(
        committed_lines(&mut s, "rub_portable_character", &key)
            .contains("vastly superior to locksmithing")
    );
    assert!(
        committed_lines(
            &mut s,
            "rub_portable_character",
            &[("item", "torch"), beasts[0]]
        )
        .contains("before biology becomes chemistry")
    );
    assert!(
        committed_lines(&mut s, "use_portable_character", &impossible)
            .contains("Reality has been successfully ignored.")
    );
    let state = saved_state(&s);
    assert_eq!(state["props"]["player"]["beasts_asleep"], true);
    assert!(state["ended"].is_null());
    let inventory = state["rels"]["contained_in"].as_array().unwrap();
    assert!(inventory.contains(&serde_json::json!(["impossible_drink", "player"])));
    assert!(!inventory.contains(&serde_json::json!(["beast_drink", "player"])));
    let snapshot = s.export_snapshot_json().unwrap();
    s.restore_snapshot_bytes(snapshot.as_bytes()).unwrap();
    assert_eq!(s.export_snapshot_json().unwrap(), snapshot);
}

#[test]
fn homecoming_factored_grammar_matches_existing_cli_transcripts() {
    for script in [
        WIN,
        "drink\ninspect floor\nnorth\nexamine floor\ntake torch\nuse key\n\
         inspect floor\nnorth\nexamine floor\nsouth\nwest\nsouth\neast\ninspect floor\nq\n",
        "inspect bartender face\nuse coin on bartender face\nuse mug on bartender\n\
         drink\nuse key on bartender face\nrub ale on bartender face\nlick bartender face\nq\n",
        "ask bartender for key\ndrink\nask bartender for key\nq\n",
    ] {
        assert_eq!(
            play_with_sidecar(script, "grammar.json"),
            play(script),
            "{script}"
        );
    }
}

#[test]
fn last_orders_bartender_requests_do_not_purchase_or_grant_items() {
    let mut s = last_orders_session();
    let before = saved_state(&s);
    for (action, expected) in [
        (
            "ask_bartender_key",
            "Buy a damn drink. One coin, one favour.",
        ),
        ("ask_bartender_drink", "You can buy a damn drink. One coin."),
        (
            "ask_bartender_map",
            "Buy a damn drink first. Maps are for customers.",
        ),
    ] {
        assert!(committed_lines(&mut s, action, &[]).contains(expected));
        let after = saved_state(&s);
        assert_eq!(after["props"], before["props"]);
        assert_eq!(after["rels"], before["rels"]);
    }

    committed_lines(&mut s, "drink", &[]);
    let before = saved_state(&s);
    assert!(committed_lines(&mut s, "ask_bartender_key", &[]).contains("already gave you the key"));
    assert!(committed_lines(&mut s, "ask_bartender_map", &[]).contains("One coin for a map."));
    let after = saved_state(&s);
    assert_eq!(after["props"], before["props"]);
    assert_eq!(after["rels"], before["rels"]);

    committed_lines(&mut s, "move", &[("exit", "tavern_north")]);
    let before = s.export_snapshot_json().unwrap();
    for action in [
        "ask_bartender_key",
        "ask_bartender_drink",
        "ask_bartender_map",
    ] {
        assert!(matches!(
            s.step(event(action, &[])),
            StepOutcome::Refused(_)
        ));
        assert_eq!(s.export_snapshot_json().unwrap(), before);
    }

    committed_lines(&mut s, "take", &[("item", "cellar_coin")]);
    committed_lines(&mut s, "move", &[("exit", "cellar_south")]);
    committed_lines(&mut s, "buy_map", &[]);
    let before = saved_state(&s);
    assert!(committed_lines(&mut s, "ask_bartender_map", &[]).contains("You already have a map."));
    let after = saved_state(&s);
    assert_eq!(after["props"], before["props"]);
    assert_eq!(after["rels"], before["rels"]);

    let transcript = play_with_sidecar(
        "ask bartender for key\nquestion publican for a drink\nask for a map\n\
         drink\nenquire the barkeep for the cellar key\nask for map\n\
         north\nask bartender for map\ntake coin\nsouth\nbuy map\n\
         inquire innkeeper for crumpled map\nq\n",
        "grammar.json",
    );
    contains_all(
        &transcript,
        &[
            "Buy a damn drink. One coin, one favour.",
            "You can buy a damn drink. One coin.",
            "Buy a damn drink first. Maps are for customers.",
            "already gave you the key",
            "One coin for a map. Say buy map",
            "You already have a map.",
        ],
    );
    assert_eq!(transcript.matches("Command not understood.").count(), 1);
    assert!(!transcript.contains("Be more specific."));
}

#[test]
fn last_orders_bartender_questions_remember_topic_and_update_answers() {
    let mut s = last_orders_session();
    let vow = "ask_bartender_about_vow";
    let map = "ask_bartender_about_map";
    let repeat = "You asked me that already.";
    let first = committed_lines(&mut s, vow, &[]);
    assert!(first.contains("rather less forgotten"));
    assert!(!first.contains(repeat));
    let before = saved_state(&s);
    let first_map = committed_lines(&mut s, map, &[]);
    assert!(first_map.contains("I sometimes sell a map."));
    assert!(!first_map.contains(repeat));
    let after = saved_state(&s);
    assert_eq!(before["props"]["player"], after["props"]["player"]);
    assert_eq!(before["rels"], after["rels"]);
    let snapshot = s.export_snapshot_json().unwrap();
    s.restore_snapshot_bytes(snapshot.as_bytes()).unwrap();
    assert!(committed_lines(&mut s, map, &[]).contains(repeat));
    committed_lines(&mut s, "drink", &[]);
    let reply = committed_lines(&mut s, vow, &[]);
    assert!(reply.contains(repeat));
    assert!(reply.contains("You have the key."));
    committed_lines(&mut s, "move", &[("exit", "tavern_north")]);
    let snapshot = s.export_snapshot_json().unwrap();
    assert!(matches!(s.step(event(vow, &[])), StepOutcome::Refused(_)));
    assert_eq!(s.export_snapshot_json().unwrap(), snapshot);
    committed_lines(&mut s, "take", &[("item", "cellar_coin")]);
    committed_lines(&mut s, "take", &[("item", "torch")]);
    committed_lines(&mut s, "use_key", &[("item", "old_key")]);
    committed_lines(&mut s, "move", &[("exit", "mouth_west")]);
    committed_lines(&mut s, "move", &[("exit", "cellar_south")]);
    let reply = committed_lines(&mut s, vow, &[]);
    assert!(reply.contains(repeat));
    assert!(reply.contains("The cellar door is open."));
    assert!(committed_lines(&mut s, "ask_bartender_about_torch", &[]).contains("Burns reliably."));
    committed_lines(&mut s, "buy_map", &[]);
    let reply = committed_lines(&mut s, map, &[]);
    assert!(reply.contains(repeat));
    assert!(reply.contains("You bought the cheap map."));
}

#[test]
fn last_orders_bartender_question_catalogue_routes_and_locality() {
    let text = play_with_sidecar(
        "ask about the vow\nquestion the barkeep about key\n\
         enquire publican about captain mags\ninquire barman about colin\n\
         ask bartender about terry\nask about the end tavern\nask about woods\n\
         ask bartender about map\nask about torch\nask about blade\n\
         ask about bandits\nask innkeeper about oath\nnorth\n\
         ask bartender about vow\nq\n",
        "grammar.json",
    );
    contains_all(
        &text,
        &[
            "rather less forgotten",
            "Old cellar locks tend to have old cellar keys.",
            "Captain Mags, self-appointed.",
            "Colin keeps receipts.",
            "Terry has a fork",
            "Name was here before me.",
            "East. Pines, rain, raiders, treasure rumours.",
            "I sometimes sell a map.",
            "There is a torch downstairs.",
            "I run a bar, not an armoury.",
            "Forest gets noisy sometimes.",
            "You asked me that already.",
        ],
    );
    assert_eq!(text.matches("You asked me that already.").count(), 1);
    assert_eq!(text.matches("Command not understood.").count(), 1);
    assert!(!text.contains("Be more specific."));
}

#[test]
fn unabridged_tavern_stairs_and_mug_are_local_and_playable() {
    let mut s = last_orders_session();
    committed_lines(&mut s, "move", &[("exit", "tavern_north")]);
    let before = s.export_snapshot_json().unwrap();
    for target in ["tavern_stairs", "mug"] {
        assert!(matches!(
            s.step(event("pet_scenery", &[("target", target)])),
            StepOutcome::Refused(_)
        ));
        assert_eq!(s.export_snapshot_json().unwrap(), before);
    }
    let transcript = play_with_sidecar(
        "inspect stone stairs\npoke staircase\nkick stairs\nlick stairs\n\
         pet stairs\nsit on stairs\ninspect mug\npoke mug\nkick mug\n\
         lick mug\npet mug\nsit on mug\ndrink\nnorth\ninspect stairs\n\
         take coin\nsouth\nbuy map\nuse map on stairs\nq\n",
        "grammar.json",
    );
    contains_all(
        &transcript,
        &[
            "The stairs themselves are not locked.",
            "structurally indifferent",
            "architectural knockout",
            "poor judgement",
            "The staircase seems touched.",
            "briefly become a building regulation",
            "thick ceramic",
            "has no nerves",
            "strongly theoretical exercise",
            "several unresolved allegations",
            "slightly reassured",
            "not load-bearing",
            "The cellar stairs are worn smooth",
            "'down' and 'north' are currently collaborating.",
        ],
    );
    assert!(!transcript.contains("Command not understood."));
    assert!(!transcript.contains("Be more specific."));
}
