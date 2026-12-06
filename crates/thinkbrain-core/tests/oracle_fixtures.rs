//! KAI-019 acceptance fixtures for exp-1: LO #24 (keyless dance-duel route) and LO #27
//! (wrong-place drink obsession). Expectations are typed here from the pinned production reference
//! bundles (The-Secret-That-Wasn-t @ 5c4eec8021ef): STATIC source evidence, not executed Python.
//! Prose marked NON-ORACLE in the generators is authored for the fixture and is not asserted as
//! production text. Parser aliases are a host concern and are not modelled.

use serde_json::{Value as J, json};
use std::collections::BTreeMap;
use thinkbrain_core::{
    Event, Limits, Session, StepOutcome, Value, compile_world_bytes_with_limits,
};

fn fixture(name: &str) -> J {
    let p = format!(
        "{}/../../fixtures/rules_shared/{name}",
        env!("CARGO_MANIFEST_DIR")
    );
    serde_json::from_slice(&std::fs::read(p).unwrap()).unwrap()
}

fn session(w: &J) -> Session {
    let c = compile_world_bytes_with_limits(w.to_string().as_bytes(), Limits::default())
        .unwrap_or_else(|e| panic!("{:?}", e.diagnostics));
    Session::new(c, 1)
}

fn act(s: &mut Session, id: &str) -> (StepOutcome, Option<String>) {
    let r = s.step_with_diagnostics(Event::PlayerAction {
        action_id: id.to_owned(),
        bindings: BTreeMap::new(),
    });
    (r.outcome, r.diagnostic.map(|d| format!("{d:?}")))
}

fn lines(o: &StepOutcome) -> Vec<String> {
    match o {
        StepOutcome::Committed { narrative, .. } => narrative.clone(),
        other => panic!("expected a committed step, got {other:?}"),
    }
}

fn say(s: &mut Session, id: &str) -> String {
    lines(&act(s, id).0).join("\n").to_lowercase()
}

fn prop(s: &Session, e: &str, p: &str) -> Value {
    s.inspect_debug().props[e][p].clone()
}
fn flag(s: &Session, e: &str, p: &str) -> bool {
    prop(s, e, p) == Value::Bool(true)
}
fn int(s: &Session, e: &str, p: &str) -> i64 {
    match prop(s, e, p) {
        Value::Int(n) => n,
        v => panic!("{v:?}"),
    }
}

// ============================ #24 dance duel ===============================================

fn dance() -> Session {
    session(&fixture("dance.json"))
}

fn permutations() -> Vec<[&'static str; 3]> {
    let m = ["dance", "jig", "boogie"];
    let mut out = vec![];
    for a in 0..3 {
        for b in 0..3 {
            for c in 0..3 {
                if a != b && b != c && a != c {
                    out.push([m[a], m[b], m[c]]);
                }
            }
        }
    }
    out
}

#[test]
fn challenge_starts_without_awarding_the_key() {
    let mut s = dance();
    let before = s.step_count();
    let r = say(&mut s, "challenge");
    assert!(r.contains("dance-off") && r.contains("dance, jig, and boogie"));
    assert!(r.contains("win, and you get the cellar key")); // keyless stakes line
    assert!(flag(&s, "bartender", "duel_open"));
    assert!(!flag(&s, "bartender", "defeated") && !flag(&s, "player", "has_key"));
    assert!(!flag(&s, "bartender", "key_given"));
    assert_eq!(
        (int(&s, "player", "coins"), int(&s, "player", "drinks")),
        (1, 0)
    );
    assert_eq!(s.step_count(), before + 1);
}

#[test]
fn all_six_orders_win_keyless_and_nonfatal() {
    let orders = permutations();
    assert_eq!(orders.len(), 6);
    for moves in orders {
        let mut s = dance();
        say(&mut s, "challenge");
        let start = s.step_count();
        for (i, m) in moves[..2].iter().enumerate() {
            let r = say(&mut s, m);
            assert!(
                r.contains(&format!("{} of 3 distinct moves", i + 1)),
                "{moves:?}: {r}"
            );
            assert!(!flag(&s, "bartender", "defeated") && !flag(&s, "player", "has_key"));
        }
        let v = say(&mut s, moves[2]);
        assert!(
            v.contains("you win") && v.contains("cellar key"),
            "{moves:?}: {v}"
        );
        assert!(flag(&s, "bartender", "defeated") && flag(&s, "bartender", "key_given"));
        assert!(flag(&s, "player", "has_key") && !flag(&s, "bartender", "hostile"));
        assert!(s.ended().is_none(), "dance victory is non-fatal");
        // no coin, drink or sword consumption
        assert_eq!(
            (int(&s, "player", "coins"), int(&s, "player", "drinks")),
            (1, 0)
        );
        assert!(!flag(&s, "player", "sword"));
        assert_eq!(s.step_count(), start + 3);
        assert!(flag(&s, "bartender", "duel_won"));
    }
}

#[test]
fn exact_victory_prose_when_the_key_is_awarded() {
    let mut s = dance();
    say(&mut s, "challenge");
    say(&mut s, "dance");
    say(&mut s, "jig");
    let (o, _) = act(&mut s, "boogie");
    assert_eq!(
        lines(&o),
        vec![
            "Your final flourish strikes the tavern floor like an official verdict.",
            "The bartender counters with a surprisingly graceful shuffle.",
            "His knees make a noise no knee should make.",
            "He drops onto the nearest stool and raises both hands.",
            "Bartender: \"Fine. FINE. You win. On points and public humiliation.\"",
            "The defeated bartender slides the old cellar key across the bar.",
            "Bartender: \"Take it. Never tell anyone how you got it.\"",
        ]
    );
}

#[test]
fn partial_score_prose_is_exact() {
    let mut s = dance();
    say(&mut s, "challenge");
    let (o, _) = act(&mut s, "jig");
    assert_eq!(
        lines(&o),
        vec![
            "Your jig rattles every glass on the bar.",
            "The bartender marks your score: 1 of 3 distinct moves.",
            "Bartender: \"Keep going. I have not conceded to your knees yet.\"",
        ]
    );
}

#[test]
fn repeats_and_rematch_cannot_add_progress() {
    let mut s = dance();
    say(&mut s, "challenge");
    say(&mut s, "dance");
    let rep = say(&mut s, "dance");
    assert!(rep.contains("three different"), "{rep}");
    assert_eq!(int(&s, "bartender", "score"), 1);
    let again = say(&mut s, "challenge");
    assert!(again.contains("already duelling"));
    assert_eq!(
        int(&s, "bartender", "score"),
        1,
        "rematch does not reset progress"
    );
    say(&mut s, "jig");
    assert!(!flag(&s, "player", "has_key"));
    say(&mut s, "boogie");
    assert!(flag(&s, "player", "has_key") && flag(&s, "bartender", "defeated"));
}

#[test]
fn dancing_elsewhere_or_before_a_challenge_does_not_score() {
    let mut s = dance();
    let r = say(&mut s, "jig"); // ordinary dance, no challenge
    assert!(r.contains("bartender") && !flag(&s, "bartender", "duel_open"));
    for m in ["dance", "jig", "boogie"] {
        say(&mut s, m);
    }
    assert!(!flag(&s, "player", "has_key") && !flag(&s, "bartender", "defeated"));
    assert_eq!(int(&s, "bartender", "score"), 0);
    // remote dance during an open duel does not count either
    let mut s = dance();
    say(&mut s, "challenge");
    say(&mut s, "dance");
    say(&mut s, "go_north");
    let r = say(&mut s, "jig");
    assert!(r.contains("cold cellar floor"));
    assert_eq!(int(&s, "bartender", "score"), 1);
    say(&mut s, "go_south");
    assert!(say(&mut s, "jig").contains("2 of 3"));
    say(&mut s, "boogie");
    assert!(flag(&s, "player", "has_key"));
}

#[test]
fn challenge_away_from_the_bartender_cannot_grant_the_key() {
    let mut s = dance();
    say(&mut s, "go_north");
    assert!(say(&mut s, "challenge").contains("not here"));
    for m in ["dance", "jig", "boogie"] {
        say(&mut s, m);
    }
    assert!(!flag(&s, "player", "has_key") && !flag(&s, "bartender", "duel_open"));
}

#[test]
fn sword_victory_closes_the_dance_route() {
    let mut s = dance();
    say(&mut s, "take_sword");
    say(&mut s, "fight");
    assert!(flag(&s, "bartender", "defeated") && flag(&s, "player", "has_key"));
    let c = say(&mut s, "challenge");
    assert!(c.contains("already surrendered"), "{c}");
    assert!(!flag(&s, "bartender", "duel_won") && !flag(&s, "bartender", "duel_open"));
}

#[test]
fn completed_duel_is_not_repeatable() {
    let mut s = dance();
    say(&mut s, "challenge");
    for m in ["dance", "jig", "boogie"] {
        say(&mut s, m);
    }
    assert!(say(&mut s, "challenge").contains("one public humiliation"));
    assert!(say(&mut s, "dance").contains("encore"));
    assert!(s.ended().is_none());
}

#[test]
fn key_already_owned_is_not_duplicated_and_commerce_follows() {
    // buy a drink first: the key arrives with it (non-oracle commerce), coins 1 -> 0
    let mut s = dance();
    say(&mut s, "buy_drink");
    assert!(flag(&s, "player", "has_key") && int(&s, "player", "drinks") == 1);
    let c = say(&mut s, "challenge");
    assert!(
        c.contains("you already have my key. win, and you take what is left"),
        "{c}"
    );
    let mut v = String::new();
    for m in ["boogie", "dance", "jig"] {
        v = say(&mut s, m);
    }
    assert!(v.contains("already have my key"), "{v}");
    assert_eq!(
        (int(&s, "player", "coins"), int(&s, "player", "drinks")),
        (0, 1)
    );
    assert!(flag(&s, "bartender", "defeated"));
}

#[test]
fn drink_after_a_dance_win_costs_a_coin_without_a_second_key() {
    let mut w = fixture("dance.json");
    w["entities"][0]["props"] = json!({ "coins": 2 });
    let mut s = session(&w);
    say(&mut s, "challenge");
    for m in ["dance", "jig", "boogie"] {
        say(&mut s, m);
    }
    let first = say(&mut s, "buy_drink");
    assert!(first.contains("already have my cellar key"), "{first}");
    assert_eq!(
        (int(&s, "player", "drinks"), int(&s, "player", "coins")),
        (1, 1)
    );
    assert!(s.ended().is_none());
    let second = say(&mut s, "buy_drink");
    assert!(second.contains("you lose"), "{second}");
    assert!(s.ended().is_some());
    assert_eq!(int(&s, "player", "drinks"), 2);
}

#[test]
fn dance_duel_does_not_disarm_intentional_combat() {
    // NON-ORACLE prose; asserts only the state transition the production test requires.
    let mut s = dance();
    say(&mut s, "challenge");
    say(&mut s, "dance");
    say(&mut s, "fight");
    assert!(s.ended().is_some() && !flag(&s, "player", "has_key"));
}

#[test]
fn closed_duel_guard_survives_a_restored_stale_open_state() {
    // sword victory, then force the stale combination duel_open && defeated into a snapshot
    let mut s = dance();
    say(&mut s, "take_sword");
    say(&mut s, "fight");
    let mut snap: J = serde_json::from_str(&s.export_snapshot_json().unwrap()).unwrap();
    let on = json!(true);
    snap["props"]["bartender"]["duel_open"] = on;
    s.restore_snapshot_bytes(snap.to_string().as_bytes())
        .expect("restores");
    assert!(flag(&s, "bartender", "duel_open") && flag(&s, "bartender", "defeated"));
    for m in ["dance", "jig", "boogie"] {
        let r = say(&mut s, m);
        assert!(r.contains("victory dance by the ruined chair"), "{r}");
    }
    assert_eq!(
        int(&s, "bartender", "score"),
        0,
        "stale-open duel never scores"
    );
    assert!(!flag(&s, "bartender", "duel_won"));
}

// ============================ #27 thirst ===================================================

const OPEN: [&str; 6] = [
    "You reach for a glass that is emphatically not here.",
    "You raise an imaginary pint to absolutely nobody.",
    "You stare hopefully at your empty hand.",
    "You mime taking a long drink from the surrounding atmosphere.",
    "You check the immediate area for emergency ale. Again.",
    "You perform the ancient ritual of looking thirsty at architecture.",
];
const THOUGHT: [&str; 7] = [
    "\"Am I an alcoholic?\"",
    "\"Damn... was there something else in that first drink? Kind of want to, er... drink.\"",
    "\"This is becoming less of a request and more of a lifestyle.\"",
    "\"I do understand that drinks normally require... drinks, right?\"",
    "\"Maybe the tavern has ruined beverages everywhere else for me.\"",
    "\"I am beginning to miss that deeply suspicious ale.\"",
    "\"At some point thirst became a side quest.\"",
];
const ROOMS: [(&str, &str); 4] = [
    (
        "root_cellar",
        "The cellar contains several liquids. Every single one is a terrible candidate.",
    ),
    (
        "cave_entrance",
        "The cave entrance offers darkness, damp stone, and absolutely no table service.",
    ),
    (
        "cave_chamber",
        "The cave contains monsters, bones, and no functioning bar staff.",
    ),
    ("forest_path", "The forest remains stubbornly unlicensed."),
];
const ART: [&str; 12] = [
    "  .  o    *  .",
    "    .-~~~~-.",
    "  .'  ???   '.",
    " /  ~~~~~~~~  \\",
    "|  ~~~ /\\ ~~~  |",
    " \\ ~~~ \\/ ~~~ /",
    "  '.  ~~~~  .'",
    "   '-.____.-'",
    "      |  |",
    "     _[==]_",
    "   .--------.",
    "  '=========='",
];

/// Production milestone lines for `attempt`, given whether an impossible drink is held *before*
/// the milestone runs (the attempt-20 award happens inside its own milestone).
fn milestone(attempt: u32, held: bool) -> Vec<String> {
    let s = |x: &str| x.to_owned();
    match attempt {
        5 => vec![s(
            "[Drink obsession milestone] Five attempts. This is becoming a pattern.",
        )],
        10 => vec![s(
            "[Drink obsession milestone] Ten attempts. This has officially become a habit.",
        )],
        20 => vec![
            s("[Drink obsession milestone] Twenty attempts. Reality has filed a complaint."),
            s("There is a small pop."),
            ART.join("\n"),
            s("A sealed drink appears in your hand."),
            s("It is cold. It is real."),
            s("The universe has capitulated."),
        ],
        50 => {
            let mut v = vec![s("[Drink obsession milestone] Fifty attempts.")];
            if held {
                v.push(s("You are carrying a perfectly valid ending."));
                v.push(s(
                    "You have chosen instead to keep trying to drink the atmosphere.",
                ));
            } else {
                v.push(s(
                    "Somewhere, the bartender feels a disturbance in the ale.",
                ));
            }
            v
        }
        100 => {
            let mut v = vec![s("[Drink obsession milestone] Attempt 100.")];
            if held {
                v.push(s("You still have a perfectly valid ending in your pocket."));
            }
            v.push(s("This is no longer thirst."));
            v.push(s("This is a completed research programme."));
            v
        }
        250 => vec![
            s("[Drink obsession milestone] Attempt 250."),
            s("You have now attempted to drink the atmosphere two hundred and fifty times."),
            s("The atmosphere has retained legal counsel."),
        ],
        500 => vec![
            s("[Drink obsession milestone] Attempt 500."),
            s("This stopped being a habit several hundred attempts ago."),
            s("It is now infrastructure."),
        ],
        1000 => vec![
            s("[Drink obsession milestone] Attempt 1000."),
            s("One thousand attempts."),
            s("Please tell me you ran scripts."),
        ],
        _ => vec![],
    }
}

fn expected(attempt: u32, room_line: &str, held_before: bool) -> Vec<String> {
    let i = (attempt - 1) as usize;
    let mut v = vec![
        format!("Attempt {attempt}: {}", OPEN[i % 6]),
        THOUGHT[i % 7].to_owned(),
        room_line.to_owned(),
    ];
    v.extend(milestone(attempt, held_before));
    v
}

fn thirst_in(room: &str) -> Session {
    let mut w = fixture("thirst.json");
    w["initial_relations"][0]["to"] = json!(room);
    session(&w)
}

#[test]
fn every_attempt_one_to_1002_in_every_outside_room_matches_production_text() {
    for (room, room_line) in ROOMS {
        let mut s = thirst_in(room);
        let mut pairs = std::collections::BTreeSet::new();
        for n in 1..=1002u32 {
            let (o, _) = act(&mut s, "drink");
            // a drink is held from attempt 20 onward; the 20 award is inside its own milestone
            let held_before = n > 20;
            assert_eq!(
                lines(&o),
                expected(n, room_line, held_before),
                "{room} attempt {n}"
            );
            assert_eq!(int(&s, "player", "attempts"), i64::from(n));
            pairs.insert(((n - 1) % 6, (n - 1) % 7));
        }
        assert_eq!(
            pairs.len(),
            42,
            "all 42 opening/thought phase combinations were exercised"
        );
        assert!(flag(&s, "player", "has_drink"));
        for ev in ["ev_20", "ev_50", "ev_100", "ev_250", "ev_500", "ev_1000"] {
            assert!(flag(&s, "player", ev), "{ev}");
        }
    }
}

#[test]
fn milestones_50_and_100_vary_with_possession() {
    for (target, absent_marker) in [(50u32, "Somewhere, the bartender feels"), (100, "")] {
        let mut s = thirst_in("forest_path");
        for _ in 1..target {
            act(&mut s, "drink");
        }
        // drop the drink in a snapshot (stale-state edit): only possession changes
        let mut snap: J = serde_json::from_str(&s.export_snapshot_json().unwrap()).unwrap();
        // `false` is the initial value, so the canonical sparse form of "no drink" omits the key.
        let player = snap["props"]["player"].as_object_mut().unwrap();
        player.remove("has_drink");
        if player.is_empty() {
            snap["props"].as_object_mut().unwrap().remove("player");
        }
        s.restore_snapshot_bytes(snap.to_string().as_bytes())
            .unwrap();
        let (o, _) = act(&mut s, "drink");
        assert_eq!(
            lines(&o),
            expected(target, ROOMS[3].1, false),
            "attempt {target} without a drink"
        );
        if !absent_marker.is_empty() {
            assert!(lines(&o).iter().any(|l| l.starts_with(absent_marker)));
        }
    }
}

#[test]
fn named_impossible_drink_missing_is_inert_and_held_ends_in_victory() {
    let mut s = thirst_in("forest_path");
    let before = s.inspect_debug().props;
    let (o, _) = act(&mut s, "drink_impossible");
    assert_eq!(lines(&o), vec!["You do not have an Impossible Drink."]);
    assert_eq!(
        s.inspect_debug().props,
        before,
        "missing drink changes no state"
    );
    for _ in 0..20 {
        act(&mut s, "drink");
    }
    assert!(flag(&s, "player", "has_drink"));
    let (o, _) = act(&mut s, "drink_impossible");
    let l = lines(&o);
    assert_eq!(l.len(), 8, "{l:?}");
    assert_eq!(l[0], "You break the seal.");
    assert_eq!(l[6], "And now you are not.");
    assert_eq!(l[7], "You win.");
    assert!(!flag(&s, "player", "has_drink") && s.ended().is_some());
}

#[test]
fn tavern_bare_drink_is_not_the_obsession_handler() {
    let mut s = thirst_in("forest_path");
    act(&mut s, "go_tavern");
    let (o, _) = act(&mut s, "drink");
    assert!(matches!(o, StepOutcome::Refused(_)), "{o:?}");
    assert_eq!(int(&s, "player", "attempts"), 0);
}
