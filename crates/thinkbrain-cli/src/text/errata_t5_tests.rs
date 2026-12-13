//! PALIMPSEST-002 T5: Errata's extended qualification invariants on the committed fixtures.
//! (The Python differential suites live in tools/errata/t5.py.)
//!
//! - GEM-033's requests through the real `play` loop: bare stamp/discard with zero and several
//!   drafts, fallback record inspection and post-ending commands change nothing.
//! - Save/restore at every corpus step, then replaying the remainder, reaches the identical
//!   final state and narrative; identical seeds replay identically.
//! - Seeded random sessions keep every record and journal invariant, roll refusals back
//!   byte-for-byte, and commit exactly one step otherwise.
//! - Visibility: no hidden action is ever advertised, and every listed item, character,
//!   scenery and exit belongs to the player's room (or is carried).
use super::{Adapter, Resolution, play};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use std::io::Cursor;
use thinkbrain_core::{CompiledWorld, Session, StepOutcome, compile_world_bytes};

const WORLD: &[u8] = include_bytes!("../../../../fixtures/errata/world.json");
const GRAMMAR: &[u8] = include_bytes!("../../../../fixtures/errata/grammar.json");
const ORACLE: &[u8] = include_bytes!("../../../../fixtures/errata/oracle.json");
const RECORDS: [&str; 5] = ["rec101", "rec102", "rec103", "rec104", "rec105"];

fn world() -> CompiledWorld {
    compile_world_bytes(WORLD).unwrap()
}

fn adapter() -> Adapter {
    Adapter::compile(WORLD, GRAMMAR).unwrap()
}

fn walkthroughs() -> Vec<(String, u64, Vec<String>)> {
    let oracle: Value = serde_json::from_slice(ORACLE).unwrap();
    oracle["walkthroughs"]
        .as_array()
        .unwrap()
        .iter()
        .map(|w| {
            let cmds = w["steps"]
                .as_array()
                .unwrap()
                .iter()
                .filter(|s| s["skip"].is_null())
                .map(|s| s["command"].as_str().unwrap().to_owned())
                .collect();
            (
                w["name"].as_str().unwrap().to_owned(),
                w["seed"].as_u64().unwrap(),
                cmds,
            )
        })
        .collect()
}

fn props(s: &Session) -> Value {
    serde_json::to_value(s.inspect_debug()).unwrap()["props"].clone()
}

fn prop<'a>(p: &'a Value, entity: &str, name: &str) -> &'a Value {
    &p[entity][name]["value"]
}

/// Debug-view integers are decimal strings.
fn int(v: &Value) -> i64 {
    v.as_i64()
        .or_else(|| v.as_str().and_then(|t| t.parse().ok()))
        .unwrap()
}

fn pending_count(s: &Session) -> usize {
    let p = props(s);
    RECORDS
        .iter()
        .filter(|r| prop(&p, &format!("{r}_record"), "pending") != "none")
        .count()
}

/// Resolve and step one command as `play` would; returns the outcome if an event ran.
fn run(s: &mut Session, a: &Adapter, cmd: &str) -> Option<StepOutcome> {
    let obs = s.observe().unwrap();
    match a.resolve(cmd, &obs) {
        Resolution::Event(e) => Some(s.step(e)),
        _ => None,
    }
}

fn play_all(s: &mut Session, a: &Adapter, cmds: &[String]) -> String {
    let mut input = Cursor::new(format!("{}\nq\n", cmds.join("\n")).into_bytes());
    let mut out = Vec::new();
    let _ = play(&mut input, &mut out, s, a).unwrap();
    String::from_utf8(out).unwrap()
}

/// GEM-033: bare stamp/discard at zero and several drafts, fallback record inspection and
/// post-ending commands, interleaved through the real `play` loop, change no state.
#[test]
fn gem_033_interleavings_through_play_change_nothing() {
    let a = adapter();
    let walks = walkthroughs();
    let (_, seed, e1) = &walks[0];
    let bindery = &e1[..=e1.iter().position(|c| c == "take verdigris").unwrap()];
    let plan: Vec<String> = bindery
        .iter()
        .cloned()
        .chain(
            [
                "west",
                "south",
                "amend bridge to sound",
                "amend sluice to open",
                "redact corridor",
                "stamp bridge",
                "discard sluice",
                "amend lamps to bright",
                "discard all",
                "amend charter to public commons",
                "amend lamps to bright",
                "stamp lamps",
            ]
            .map(str::to_owned),
        )
        .collect();
    let probes = [
        "stamp",
        "discard",
        "inspect rec-105",
        "seal",
        "clear draft",
        "ledger",
        "diff",
    ];

    // Interleave the probes wherever zero or two-plus drafts are pending (one pending draft
    // makes a bare stamp a real commit, which is not read-only by design).
    let mut s = Session::new(world(), *seed);
    let mut mixed = Vec::new();
    let mut zero = 0;
    let mut many = 0;
    for cmd in &plan {
        match pending_count(&s) {
            0 => zero += 1,
            1 => {}
            _ => many += 1,
        }
        if pending_count(&s) != 1 {
            mixed.extend(probes.iter().map(|p| (*p).to_owned()));
        }
        mixed.push(cmd.clone());
        run(&mut s, &a, cmd);
    }
    assert!(zero >= 3 && many >= 3, "zero {zero}, many {many}");

    let mut plain = Session::new(world(), *seed);
    play_all(&mut plain, &a, &plan);
    let mut interleaved = Session::new(world(), *seed);
    let transcript = play_all(&mut interleaved, &a, &mixed);
    assert_eq!(
        plain.export_snapshot_json().unwrap(),
        interleaved.export_snapshot_json().unwrap()
    );
    assert!(transcript.contains("Multiple drafts are waiting."));
    assert!(transcript.contains("There are no pending pencil drafts to stamp."));

    // Post-ending: after the Quiet Rescue, further commands only print the ending reminder.
    let (_, seed4, e4) = walks
        .iter()
        .find(|w| w.0 == "ending_4_quiet_rescue")
        .unwrap();
    let mut ended = Session::new(world(), *seed4);
    play_all(&mut ended, &a, e4);
    let after = ended.export_snapshot_json().unwrap();
    let post: Vec<String> = [
        "look",
        "north",
        "stamp",
        "talk",
        "conclude",
        "amend bridge to sound",
        "i",
    ]
    .map(str::to_owned)
    .to_vec();
    let mut resumed = Session::new(world(), *seed4);
    let out = play_all(
        &mut resumed,
        &a,
        &e4.iter().cloned().chain(post).collect::<Vec<_>>(),
    );
    assert_eq!(resumed.export_snapshot_json().unwrap(), after);
    assert!(out.contains("ENDING IV — THE QUIET RESCUE."), "{out}");
}

/// Save at every corpus step, restore into a fresh session, replay the rest: the final
/// snapshot and narrative equal the uninterrupted run; equal seeds replay identically.
#[test]
fn restore_at_every_step_then_replay_is_identical() {
    let a = adapter();
    for (name, seed, cmds) in walkthroughs() {
        let mut full = Session::new(world(), seed);
        let mut full_narr = Vec::new();
        for c in &cmds {
            full_narr.push(format!("{:?}", run(&mut full, &a, c)));
        }
        let final_snap = full.export_snapshot_json().unwrap();
        let mut again = Session::new(world(), seed);
        let again_narr: Vec<String> = cmds
            .iter()
            .map(|c| format!("{:?}", run(&mut again, &a, c)))
            .collect();
        assert_eq!(again_narr, full_narr, "{name}: replay differs");

        for k in 0..=cmds.len() {
            let mut first = Session::new(world(), seed);
            for c in &cmds[..k] {
                run(&mut first, &a, c);
            }
            let saved = first.export_snapshot_json().unwrap();
            let mut restored = Session::new(world(), seed ^ 0xdead_beef);
            restored.restore_snapshot_bytes(saved.as_bytes()).unwrap();
            assert_eq!(
                restored.observe().unwrap(),
                first.observe().unwrap(),
                "{name}@{k}"
            );
            let tail: Vec<String> = cmds[k..]
                .iter()
                .map(|c| format!("{:?}", run(&mut restored, &a, c)))
                .collect();
            assert_eq!(tail, full_narr[k..], "{name}@{k}: narrative after restore");
            assert_eq!(
                restored.export_snapshot_json().unwrap(),
                final_snap,
                "{name}@{k}"
            );
        }
    }
}

/// Deterministic 64-bit LCG (no dependency): Knuth's MMIX constants.
struct Lcg(u64);
impl Lcg {
    fn next(&mut self, n: usize) -> usize {
        self.0 = self
            .0
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        ((self.0 >> 33) as usize) % n
    }
}

fn vocabulary() -> Vec<String> {
    let mut v: Vec<String> = [
        "north",
        "south",
        "east",
        "west",
        "up",
        "down",
        "look",
        "talk",
        "inventory",
        "ledger",
        "diff",
        "notebook",
        "help",
        "stamp",
        "discard",
        "discard all",
        "unlock cabinet",
        "conclude",
        "take folio",
        "take seal",
        "take verdigris",
        "take map",
        "take memo",
        "take key",
        "take deed",
        "take scarf",
        "take lantern",
        "take rubbing",
        "drop folio",
        "drop seal",
        "drop verdigris",
        "drop map",
        "xref map bridge",
        "xref deed sluice",
        "xref folio bridge",
        "xref rubbing charter",
        "xref memo charter",
        "xref folio scarf",
        "talk to maren",
        "talk to tamsin",
        "talk to bramwell",
        "use key on cabinet",
    ]
    .map(str::to_owned)
    .to_vec();
    let values = [
        ("bridge", ["condemned", "sound", "redacted"].as_slice()),
        ("sluice", &["closed", "open", "redacted"]),
        ("lamps", &["dim", "bright", "redacted"]),
        ("corridor", &["walled off", "open", "redacted"]),
        (
            "charter",
            &[
                "alderman trust",
                "public commons",
                "clerk sovereign",
                "redacted",
            ],
        ),
    ];
    for (rec, vals) in values {
        for val in vals {
            v.push(format!("amend {rec} to {val}"));
        }
        for verb in ["redact", "restore", "discard", "stamp", "stamp"] {
            v.push(format!("{verb} {rec}"));
        }
    }
    v
}

/// Seeded random sessions: refusals roll back byte-for-byte; commits advance exactly one
/// step; pending never equals official; total commits equals the per-record revisions and
/// the journal's sequence.
#[test]
fn random_sessions_preserve_record_journal_and_rollback_invariants() {
    let a = adapter();
    let vocab = vocabulary();
    let (mut commits, mut refusals, mut displays) = (0, 0, 0);
    for seed in 0..40u64 {
        let mut rng = Lcg(seed.wrapping_add(0x5eed));
        let mut s = Session::new(world(), seed);
        for _ in 0..250 {
            let cmd = &vocab[rng.next(vocab.len())];
            let before = s.export_snapshot_json().unwrap();
            let step_before = serde_json::to_value(s.inspect_debug()).unwrap()["step"].clone();
            match run(&mut s, &a, cmd) {
                Some(StepOutcome::Refused(_)) => {
                    refusals += 1;
                    assert_eq!(s.export_snapshot_json().unwrap(), before, "{seed}: {cmd}");
                }
                Some(StepOutcome::Committed { step, .. }) => {
                    commits += 1;
                    // The debug view serialises steps as decimal strings.
                    assert_eq!(
                        serde_json::json!((step.0 - 1).to_string()),
                        step_before,
                        "{seed}: {cmd}"
                    );
                }
                Some(other) => panic!("{seed}: {cmd}: {other:?}"),
                None => {
                    displays += 1;
                    assert_eq!(s.export_snapshot_json().unwrap(), before, "{seed}: {cmd}");
                }
            }
            let p = props(&s);
            let mut revisions = 0;
            for r in RECORDS {
                let e = format!("{r}_record");
                let pending = prop(&p, &e, "pending");
                assert!(
                    pending == "none" || pending != prop(&p, &e, "official"),
                    "{seed}: {cmd}"
                );
                revisions += int(prop(&p, &e, "revisions"));
            }
            let total = int(prop(&p, "player", "total_commits"));
            assert_eq!(total, revisions, "{seed}: {cmd}");
            assert_eq!(int(prop(&p, "ledger_journal", "sequence")), total, "{seed}");
        }
    }
    assert!(
        commits > 2000 && refusals > 300 && displays > 1000,
        "{commits} {refusals} {displays}"
    );
}

/// Hidden actions are never advertised, and every listed item, character, scenery and exit
/// belongs to the player's room (items may also be carried) — on every corpus step and
/// every step of the random sessions.
#[test]
fn observations_never_disclose_hidden_state() {
    let a = adapter();
    let w: Value = serde_json::from_slice(WORLD).unwrap();
    let hidden: BTreeSet<&str> = w["actions"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|x| x["discover_when"] == serde_json::json!({"op": "false"}))
        .map(|x| x["id"].as_str().unwrap())
        .collect();
    assert!(hidden.len() >= 40);
    let kind: BTreeMap<&str, &str> = w["entities"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| (e["id"].as_str().unwrap(), e["kind"].as_str().unwrap()))
        .collect();
    let mut fixed: BTreeMap<(&str, &str), &str> = BTreeMap::new();
    for r in w["initial_relations"].as_array().unwrap() {
        let rel = r["rel"].as_str().unwrap();
        if ["character_at", "scenery_at", "exit_from"].contains(&rel) {
            fixed.insert(
                (rel, r["from"].as_str().unwrap()),
                r["to"].as_str().unwrap(),
            );
        }
    }
    let check = |s: &Session, label: &str| {
        let obs = s.observe().unwrap();
        let debug = serde_json::to_value(s.inspect_debug()).unwrap();
        let rels = &debug["mutable_rels"];
        let room = rels["located_in"][0][1].as_str().unwrap().to_owned();
        let holder: BTreeMap<String, String> = rels["contained_in"]
            .as_array()
            .unwrap()
            .iter()
            .map(|p| {
                (
                    p[0].as_str().unwrap().to_owned(),
                    p[1].as_str().unwrap().to_owned(),
                )
            })
            .collect();
        let o = serde_json::to_value(&obs).unwrap();
        for aff in o["affordances"].as_array().unwrap() {
            let id = aff["action_id"].as_str().unwrap();
            assert!(!hidden.contains(id), "{label}: advertised hidden {id}");
        }
        for view in o["views"].as_array().unwrap() {
            for sec in view["sections"].as_array().unwrap() {
                let Some(items) = sec["items"].as_array() else {
                    continue;
                };
                for it in items {
                    let id = it["entity_id"].as_str().unwrap();
                    let ok = match kind.get(id).copied().unwrap_or("") {
                        "Item" => {
                            let h = holder.get(id).map(String::as_str);
                            h == Some("player") || h == Some(room.as_str())
                        }
                        "Character" => fixed.get(&("character_at", id)) == Some(&room.as_str()),
                        "Scenery" => fixed.get(&("scenery_at", id)) == Some(&room.as_str()),
                        "Exit" => fixed.get(&("exit_from", id)) == Some(&room.as_str()),
                        _ => true, // evidence, records, desk: not room-scoped
                    };
                    assert!(
                        ok,
                        "{label}: {} lists {id} while the player is in {room}",
                        view["id"]
                    );
                }
            }
        }
    };
    let mut observations = 0;
    for (name, seed, cmds) in walkthroughs() {
        let mut s = Session::new(world(), seed);
        for (i, c) in cmds.iter().enumerate() {
            check(&s, &format!("{name}@{i}"));
            observations += 1;
            run(&mut s, &a, c);
        }
    }
    let vocab = vocabulary();
    for seed in 0..20u64 {
        let mut rng = Lcg(seed.wrapping_add(0xfeed));
        let mut s = Session::new(world(), seed);
        for i in 0..200 {
            check(&s, &format!("random {seed}@{i}"));
            observations += 1;
            run(&mut s, &a, &vocab[rng.next(vocab.len())]);
        }
    }
    assert!(observations > 4000);
}

/// T5 workload report (timings). Run in release mode:
/// `cargo test --release -p thinkbrain-cli --bin thinkbrain errata_workload -- --ignored --nocapture`
/// Prints one JSON object; numbers are wall-clock on the machine that runs it.
#[test]
#[ignore = "measurement, not a check; run in release with --ignored"]
fn errata_workload_report() {
    use std::time::Instant;
    const AUTHOR: &[u8] = include_bytes!("../../../../fixtures/errata/author.json");
    let reps = 50;
    let time = |f: &mut dyn FnMut()| {
        let mut v: Vec<f64> = (0..reps)
            .map(|_| {
                let t = Instant::now();
                f();
                t.elapsed().as_secs_f64() * 1e6
            })
            .collect();
        v.sort_by(f64::total_cmp);
        v[v.len() / 2]
    };
    let lower_us = time(&mut || {
        crate::author::emit_core(AUTHOR, &thinkbrain_core::Limits::default()).unwrap();
    });
    let compile_us = time(&mut || {
        world();
    });
    let sidecar_us = time(&mut || {
        adapter();
    });

    let a = adapter();
    let (mut observe, mut resolve, mut step, mut export, mut restore) =
        (Vec::new(), Vec::new(), Vec::new(), Vec::new(), Vec::new());
    let mut snapshot_bytes = Vec::new();
    let vocab = vocabulary();
    let mut sessions: Vec<(u64, Vec<String>)> =
        walkthroughs().into_iter().map(|(_, s, c)| (s, c)).collect();
    for seed in 0..20u64 {
        let mut rng = Lcg(seed.wrapping_add(0xbeef));
        sessions.push((
            seed,
            (0..250)
                .map(|_| vocab[rng.next(vocab.len())].clone())
                .collect(),
        ));
    }
    for (seed, cmds) in &sessions {
        let mut s = Session::new(world(), *seed);
        for c in cmds {
            let t = Instant::now();
            let obs = s.observe().unwrap();
            observe.push(t.elapsed().as_secs_f64() * 1e6);
            let t = Instant::now();
            let r = a.resolve(c, &obs);
            resolve.push(t.elapsed().as_secs_f64() * 1e6);
            if let Resolution::Event(e) = r {
                let t = Instant::now();
                s.step(e);
                step.push(t.elapsed().as_secs_f64() * 1e6);
            }
            let t = Instant::now();
            let snap = s.export_snapshot_json().unwrap();
            export.push(t.elapsed().as_secs_f64() * 1e6);
            snapshot_bytes.push(snap.len() as f64);
            let mut fresh = Session::new(world(), 0);
            let t = Instant::now();
            fresh.restore_snapshot_bytes(snap.as_bytes()).unwrap();
            restore.push(t.elapsed().as_secs_f64() * 1e6);
        }
    }
    let stats = |v: &mut Vec<f64>| {
        v.sort_by(f64::total_cmp);
        let p = |q: f64| v[((v.len() - 1) as f64 * q) as usize];
        serde_json::json!({"n": v.len(), "median": p(0.5), "p95": p(0.95), "p99": p(0.99), "max": p(1.0)})
    };
    println!(
        "WORKLOAD {}",
        serde_json::json!({
            "median_us": {"lower_author_to_core": lower_us, "compile_core": compile_us, "compile_sidecar": sidecar_us},
            "per_command_us": {"observe": stats(&mut observe), "resolve": stats(&mut resolve), "step": stats(&mut step),
                               "snapshot_export": stats(&mut export), "snapshot_restore": stats(&mut restore)},
            "snapshot_bytes": stats(&mut snapshot_bytes),
        })
    );
}
