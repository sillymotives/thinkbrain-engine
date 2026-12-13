//! HOMECOMING-001: Errata's use of the six BABEL-004 capabilities (#81), against the committed
//! fixtures. Every expected line is Python's (oracle 2a358130), checked through `play-text` by
//! tools/errata/t5.py, branchcov.py and explore.py; these tests pin the same behaviour in-process
//! and prove that every diagnostic is a display (no step, no state change).
use super::{Adapter, Resolution};
use thinkbrain_core::{CompiledWorld, Event, Session, compile_world_bytes};

const WORLD: &[u8] = include_bytes!("../../../../fixtures/errata/world.json");
const GRAMMAR: &[u8] = include_bytes!("../../../../fixtures/errata/grammar.json");

fn world() -> CompiledWorld {
    compile_world_bytes(WORLD).unwrap()
}

fn shows(adapter: &Adapter, session: &Session, phrase: &str, line: &str) {
    let obs = session.observe().unwrap();
    let before = serde_json::to_value(session.inspect_debug()).unwrap();
    assert_eq!(
        adapter.resolve(phrase, &obs),
        Resolution::Display(vec![line.to_owned()]),
        "{phrase}"
    );
    assert_eq!(
        before,
        serde_json::to_value(session.inspect_debug()).unwrap()
    );
}

fn step(adapter: &Adapter, session: &mut Session, phrase: &str) {
    let obs = session.observe().unwrap();
    let Resolution::Event(e) = adapter.resolve(phrase, &obs) else {
        panic!("{phrase} did not resolve to an event")
    };
    session.step(e);
}

fn action_of(r: &Resolution) -> Option<&str> {
    match r {
        Resolution::Event(Event::PlayerAction { action_id, .. }) => Some(action_id),
        _ => None,
    }
}

/// Items 1 and 2: Python's `use` order — tool carried (section-scoped), target visible, story
/// rules, then the fallback that echoes the typed target.
#[test]
fn use_follows_python_order_with_scoped_tools_and_echoed_targets() {
    let adapter = Adapter::compile(WORLD, GRAMMAR).unwrap();
    let mut s = Session::new(world(), 101);
    // The folio lies in the room: visible but not carried.
    shows(
        &adapter,
        &s,
        "use folio on desk",
        "You need to take the Folio #409 first.",
    );
    shows(&adapter, &s, "use quill on desk", "There is no quill here.");
    step(&adapter, &mut s, "take folio");
    shows(
        &adapter,
        &s,
        "use folio on desk",
        "Nothing happens when you use the Folio #409 on desk.",
    );
    shows(
        &adapter,
        &s,
        "use folio with clock",
        "Nothing happens when you use the Folio #409 with clock.",
    );
    shows(
        &adapter,
        &s,
        "use folio on maren",
        "There is no Maren here.",
    );
    shows(
        &adapter,
        &s,
        "use folio on fountain",
        "There is no fountain here.",
    );
    // The player's spelling is echoed, never an id, and never re-expanded.
    shows(
        &adapter,
        &s,
        "use folio on brass desk",
        "Nothing happens when you use the Folio #409 on brass desk.",
    );
    // The Bindery: seal and inks lie in the room; the key is elsewhere.
    step(&adapter, &mut s, "east");
    shows(&adapter, &s, "use key on cabinet", "There is no key here.");
    shows(
        &adapter,
        &s,
        "use seal on cabinet",
        "You need to take the Notary's Brass Seal first.",
    );
    step(&adapter, &mut s, "take seal");
    shows(
        &adapter,
        &s,
        "use seal on cabinet",
        "To enact an archival change, draft it first with 'amend <record> to <value>' (or 'redact <record>'), then type 'stamp <record>' while carrying your Brass Seal and the required ink.",
    );
}

/// The key on the cabinet is a scoped pattern to Core's `unlock_cabinet` (the old exact routes
/// bypassed the carried check); without the key in hand it never binds.
#[test]
fn key_on_cabinet_binds_only_when_carried_and_present() {
    let adapter = Adapter::compile(WORLD, GRAMMAR).unwrap();
    let mut s = Session::new(world(), 101);
    step(&adapter, &mut s, "east");
    let obs = s.observe().unwrap();
    assert_eq!(
        action_of(&adapter.resolve("use key on cabinet", &obs)),
        None
    );
    assert_eq!(
        action_of(&adapter.resolve("unlock cabinet", &obs)),
        Some("unlock_cabinet")
    );
}

/// Item 3: any verb on a character, present or absent (capture-first, after everything else).
#[test]
fn any_verb_on_a_character_answers_like_python() {
    let adapter = Adapter::compile(WORLD, GRAMMAR).unwrap();
    let s = Session::new(world(), 101);
    shows(
        &adapter,
        &s,
        "salute bramwell",
        "Nothing interesting happens when you salute the Bramwell.",
    );
    shows(&adapter, &s, "salute maren", "There is no Maren here.");
    shows(
        &adapter,
        &s,
        "wink at tamsin",
        "There is no Tamsin Vale here.",
    );
    // Literal-first diagnostics and actions still win.
    let obs = s.observe().unwrap();
    assert_eq!(
        action_of(&adapter.resolve("talk to bramwell", &obs)),
        Some("speak")
    );
}

/// Item 5: `drop` binds only an advertised (carried) item; otherwise Python's refusal.
#[test]
fn drop_requires_an_advertised_item() {
    let adapter = Adapter::compile(WORLD, GRAMMAR).unwrap();
    let mut s = Session::new(world(), 101);
    shows(&adapter, &s, "drop folio", "You are not carrying folio.");
    step(&adapter, &mut s, "take folio");
    let obs = s.observe().unwrap();
    assert_eq!(
        action_of(&adapter.resolve("drop folio", &obs)),
        Some("drop")
    );
}

/// Cross-reference access, in Python's order: both operands recognised, then the left one's
/// access, then the right one's; an unrecognised right operand is named.
#[test]
fn cross_reference_reports_inaccessible_and_unknown_evidence() {
    let adapter = Adapter::compile(WORLD, GRAMMAR).unwrap();
    let mut s = Session::new(world(), 101);
    shows(
        &adapter,
        &s,
        "xref folio with bridge",
        "You aren't carrying Folio #409 to cross-reference right now.",
    );
    step(&adapter, &mut s, "take folio");
    shows(
        &adapter,
        &s,
        "xref folio with zzz",
        "You don't recognize 'zzz' as a piece of evidence to cross-reference.",
    );
    shows(
        &adapter,
        &s,
        "xref folio with map",
        "You aren't carrying 1894 Oakhaven Survey Map to cross-reference right now.",
    );
    shows(
        &adapter,
        &s,
        "compare folio map",
        "You aren't carrying 1894 Oakhaven Survey Map to cross-reference right now.",
    );
    // HOMECOMING-004: the connector is not swallowed into the right operand.
    shows(
        &adapter,
        &s,
        "xref folio with junk map",
        "You don't recognize 'junk map' as a piece of evidence to cross-reference.",
    );
}

/// HOMECOMING-004: Python's precedence when the left operand is an uncarried item — the right
/// operand is recognised first, so an invalid right operand is named, not the uncarried item.
#[test]
fn cross_reference_recognises_operands_before_checking_access() {
    let adapter = Adapter::compile(WORLD, GRAMMAR).unwrap();
    let s = Session::new(world(), 101);
    let not_carrying = "You aren't carrying Folio #409 to cross-reference right now.";
    for phrase in [
        "xref folio with map",
        "xref folio map",
        "xref folio with rec-101",
        "xref 101 folio",
    ] {
        shows(&adapter, &s, phrase, not_carrying);
    }
    for (phrase, rest) in [
        ("xref folio with zzz", "zzz"),
        ("xref folio zzz", "zzz"),
        ("compare folio and junk words", "junk words"),
        ("xref zzz with folio", "zzz"),
        ("xref 101 with zzz", "zzz"),
    ] {
        shows(
            &adapter,
            &s,
            phrase,
            &format!("You don't recognize '{rest}' as a piece of evidence to cross-reference."),
        );
    }
    let usage = "Cross-reference which two documents or records? Example: 'cross-reference folio with bridge' or 'xref map sluice'.";
    for phrase in ["xref", "xref folio", "compare 101", "cross reference"] {
        shows(&adapter, &s, phrase, usage);
    }
}

/// HOMECOMING-006: the two forms that needed a one-word capture (#86, P3), with the folio
/// uncarried and then carried. Python gives a one-word body the usage line, and without a
/// connector names only the first word of an unrecognised left operand.
#[test]
fn cross_reference_one_word_forms_match_python() {
    let adapter = Adapter::compile(WORLD, GRAMMAR).unwrap();
    let mut s = Session::new(world(), 101);
    let usage = "Cross-reference which two documents or records? Example: 'cross-reference folio with bridge' or 'xref map sluice'.";
    let unknown =
        |w: &str| format!("You don't recognize '{w}' as a piece of evidence to cross-reference.");
    for carried in [false, true] {
        if carried {
            step(&adapter, &mut s, "take folio");
        }
        for phrase in ["xref zzz", "compare zzz", "cross reference zzz"] {
            shows(&adapter, &s, phrase, usage);
        }
        shows(&adapter, &s, "xref zzz folio", &unknown("zzz"));
        shows(&adapter, &s, "xref zzz yyy folio", &unknown("zzz"));
        shows(&adapter, &s, "compare zzz rec-101", &unknown("zzz"));
    }
}
