//! PALIMPSEST-002 T4: Errata's supplemental interactions against the committed fixtures —
//! Python's full record grammar, look/inventory, character interactions and read-only purity.
use super::{Adapter, Resolution};
use serde_json::Value;
use thinkbrain_core::{CompiledWorld, Event, Session, StepOutcome, compile_world_bytes};

const WORLD: &[u8] = include_bytes!("../../../../fixtures/errata/world.json");
const GRAMMAR: &[u8] = include_bytes!("../../../../fixtures/errata/grammar.json");
const ORACLE: &[u8] = include_bytes!("../../../../fixtures/errata/oracle.json");
const RECORDS: [&str; 5] = ["rec101", "rec102", "rec103", "rec104", "rec105"];

fn world() -> CompiledWorld {
    compile_world_bytes(WORLD).unwrap()
}

fn act(id: &str) -> Event {
    Event::PlayerAction {
        action_id: id.to_owned(),
        bindings: Default::default(),
    }
}

fn action_of(r: &Resolution) -> Option<&str> {
    match r {
        Resolution::Event(Event::PlayerAction { action_id, .. }) => Some(action_id),
        _ => None,
    }
}

/// Every record spelling Python accepts (id, title, aliases in lower, `_norm_token` and
/// article forms, as derived into the lexicon) routes every record verb.
#[test]
fn every_python_record_spelling_routes_every_record_verb() {
    let adapter = Adapter::compile(WORLD, GRAMMAR).unwrap();
    let session = Session::new(world(), 101);
    let obs = session.observe().unwrap();
    let grammar: Value = serde_json::from_slice(GRAMMAR).unwrap();
    let mut checked = 0;
    for rec in RECORDS {
        let entity = format!("{rec}_record");
        let spellings: Vec<&str> = grammar["lexicon"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|e| e["entity"] == entity.as_str())
            .map(|e| e["phrase"].as_str().unwrap())
            .collect();
        assert!(spellings.len() >= 20, "{rec}: {spellings:?}");
        // A draftable value of this record, spelled as its value id.
        let value = grammar["phrases"]
            .as_object()
            .unwrap()
            .keys()
            .find(|k| k.starts_with(&format!("{rec}_")) && *k != &format!("{rec}_redacted"))
            .unwrap()
            .clone();
        let value_word = value
            .trim_start_matches(&format!("{rec}_"))
            .replace('_', " ");
        for spelling in spellings {
            for (phrase, expected) in [
                (format!("stamp {spelling}"), format!("{rec}_commit")),
                (format!("seal {spelling}"), format!("{rec}_commit")),
                (
                    format!("redact {spelling}"),
                    format!("{rec}_draft_redacted"),
                ),
                (format!("restore {spelling}"), format!("{rec}_restore")),
                (format!("clear draft {spelling}"), format!("{rec}_discard")),
                (
                    format!("amend {spelling} to {value_word}"),
                    format!(
                        "{rec}_draft_{}",
                        value.trim_start_matches(&format!("{rec}_"))
                    ),
                ),
                (
                    format!("revise {spelling} as {value_word}"),
                    format!(
                        "{rec}_draft_{}",
                        value.trim_start_matches(&format!("{rec}_"))
                    ),
                ),
                (
                    format!("edit {spelling} {value_word}"),
                    format!(
                        "{rec}_draft_{}",
                        value.trim_start_matches(&format!("{rec}_"))
                    ),
                ),
            ] {
                let resolved = adapter.resolve(&phrase, &obs);
                assert_eq!(
                    action_of(&resolved),
                    Some(expected.as_str()),
                    "{phrase}: {resolved:?}"
                );
                checked += 1;
            }
        }
    }
    assert!(checked > 800, "{checked}");
}

/// The T4 reads and diagnostics never dispatch an event at any corpus checkpoint.
#[test]
fn t4_reads_and_diagnostics_never_dispatch() {
    let adapter = Adapter::compile(WORLD, GRAMMAR).unwrap();
    let oracle: Value = serde_json::from_slice(ORACLE).unwrap();
    let phrases = [
        "inventory",
        "i",
        "inv",
        "amend weather",
        "edit time to noon",
        "strike bramwell",
        "redact folio",
        "drop dragon",
        "take dragon",
        "amend bridge to purple",
    ];
    for walk in oracle["walkthroughs"].as_array().unwrap() {
        let mut session = Session::new(world(), walk["seed"].as_u64().unwrap());
        for step in walk["steps"].as_array().unwrap() {
            if !step["skip"].is_null() {
                continue;
            }
            let obs = session.observe().unwrap();
            for phrase in phrases {
                let r = adapter.resolve(phrase, &obs);
                assert!(!matches!(r, Resolution::Event(_)), "{phrase}: {r:?}");
            }
            if let Resolution::Event(e) = adapter.resolve(step["command"].as_str().unwrap(), &obs) {
                session.step(e);
            }
        }
    }
}

/// `look` is an ordinary Core turn that replays the arrival description and changes nothing
/// but the step; the inventory read lists carried items in declaration order.
#[test]
fn look_and_inventory_match_their_contracts() {
    let adapter = Adapter::compile(WORLD, GRAMMAR).unwrap();
    let mut session = Session::new(world(), 101);
    let obs = session.observe().unwrap();
    assert_eq!(
        adapter.resolve("look around", &obs),
        Resolution::Event(act("look"))
    );
    assert_eq!(
        adapter.resolve("inventory", &obs),
        Resolution::Display(vec!["You are carrying nothing.".to_owned()])
    );
    let before = serde_json::to_value(session.inspect_debug()).unwrap();
    let StepOutcome::Committed { narrative, .. } = session.step(act("look")) else {
        panic!("look refused");
    };
    assert_eq!(narrative[0], "Reception Rotunda");
    assert!(
        narrative.iter().any(|l| l == "You see: Folio #409."),
        "{narrative:?}"
    );
    let after = serde_json::to_value(session.inspect_debug()).unwrap();
    for key in ["props", "relations"] {
        assert_eq!(before[key], after[key], "look changed {key}");
    }
    for phrase in ["take folio", "east", "take seal"] {
        let obs = session.observe().unwrap();
        let Resolution::Event(e) = adapter.resolve(phrase, &obs) else {
            panic!("{phrase}")
        };
        session.step(e);
    }
    let obs = session.observe().unwrap();
    // Python prints "- Folio #409" with no prefix. Scribe's inline lists currently always
    // print "Title: " (show_section_titles is ignored for inline lists); that one-line change is
    // requested from Anti (T4 text-layer request, item 6). When it lands, drop the prefix here.
    assert_eq!(
        adapter.resolve("i", &obs),
        Resolution::Display(vec![
            "You are carrying:".to_owned(),
            "Carrying: - Folio #409\n- Notary's Brass Seal".to_owned()
        ])
    );
}

/// Bare talk speaks to whoever is present; character inspection and absence follow Python.
#[test]
fn characters_answer_bare_talk_inspection_and_absence() {
    let adapter = Adapter::compile(WORLD, GRAMMAR).unwrap();
    let mut session = Session::new(world(), 101);
    let obs = session.observe().unwrap();
    let talk = adapter.resolve("talk", &obs);
    assert_eq!(action_of(&talk), Some("speak"));
    let Resolution::Event(Event::PlayerAction { bindings, .. }) = &talk else {
        unreachable!()
    };
    assert_eq!(bindings.get("person").map(String::as_str), Some("bramwell"));
    assert_eq!(
        action_of(&adapter.resolve("x watchman", &obs)),
        Some("inspect_person")
    );
    assert_eq!(
        adapter.resolve("talk to cartographer", &obs),
        Resolution::Display(vec!["There is no Maren here.".to_owned()])
    );
    assert_eq!(
        adapter.resolve("kick bramwell", &obs),
        Resolution::Display(vec![
            "Nothing interesting happens when you kick the Bramwell.".to_owned()
        ])
    );
    // Move to the Town Square: nobody there.
    let Resolution::Event(e) = adapter.resolve("north", &obs) else {
        panic!()
    };
    session.step(e);
    let obs = session.observe().unwrap();
    assert_eq!(
        adapter.resolve("talk", &obs),
        Resolution::Display(vec!["There is nobody here to speak to.".to_owned()])
    );
}
