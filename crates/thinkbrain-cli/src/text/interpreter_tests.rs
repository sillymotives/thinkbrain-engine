#[cfg(test)]
mod tests {
    use crate::text::{Adapter, Resolution, play};
    use serde_json::{Value, json};
    use std::collections::BTreeMap;
    use std::io::Cursor;
    use thinkbrain_core::{Event, Limits, Session, StepOutcome, compile_world_bytes};

    fn curiosity_core() -> Vec<u8> {
        crate::author::emit_core(
            include_bytes!("../../../../fixtures/authoring/curiosity_workshop.json"),
            &Limits::default(),
        )
        .unwrap()
    }

    #[test]
    fn interpreter_post_ending_reminder_and_non_disclosure_invariants() {
        let raw = curiosity_core();
        let sidecar = json!({
            "schema_version": "thinkbrain-text-exp-1",
            "world_id": "curiosity_workshop",
            "lexicon": [
                {"entity": "beekeeper", "phrases": ["beekeeper"]},
                {"entity": "hidden_item", "phrases": ["relic"]}
            ],
            "patterns": [
                {"template": "greet {target}", "action_id": "greet_beekeeper"}
            ],
            "diagnostics": [
                {
                    "template": "greet {who} with {*extra}",
                    "slots": {"who": {"allow": ["hidden_item"]}},
                    "lines": ["Hidden entity must never match {extra}."]
                },
                {
                    "template": "greet {*target}",
                    "lines": ["Nothing named '{target}' is greetable here."]
                }
            ],
            "presentation": {
                "ended_lines": ["Ended ({ending_id}): {ending_text}"]
            }
        });
        let adapter = Adapter::compile(&raw, &serde_json::to_vec(&sidecar).unwrap()).unwrap();
        let session = Session::new(compile_world_bytes(&raw).unwrap(), 42);
        let obs = session.observe().unwrap();

        // Hidden entity slot in diagnostic does NOT match; falls through identically to nonexistent!
        assert_eq!(
            adapter.resolve("greet relic with ice", &obs),
            Resolution::Display(vec![
                "Nothing named 'relic with ice' is greetable here.".to_owned()
            ])
        );
        assert_eq!(
            adapter.resolve("greet unicorn with ice", &obs),
            Resolution::Display(vec![
                "Nothing named 'unicorn with ice' is greetable here.".to_owned()
            ])
        );

        // Post-ending observation yields ended_lines cleanly without mutating anything.
        let mut ended_obs = obs.clone();
        ended_obs.ended = Some("completed".to_owned());
        let Resolution::Display(lines) = adapter.resolve("look", &ended_obs) else {
            panic!("expected ended display");
        };
        assert_eq!(lines.len(), 1);
        assert!(lines[0].starts_with("Ended (completed): "));
    }

    #[test]
    fn interpreter_malformed_declarations_fail_closed() {
        let raw = curiosity_core();
        let check_err = |doc: Value| {
            assert!(
                Adapter::compile(&raw, &serde_json::to_vec(&doc).unwrap()).is_err(),
                "expected compile error for {doc}"
            );
        };
        // Unknown ending in ended_by_id.
        check_err(json!({
            "schema_version": "thinkbrain-text-exp-1",
            "world_id": "curiosity_workshop",
            "presentation": {"ended_by_id": {"ghost_ending": ["Over."]}}
        }));
        // Selector with unknown view.
        check_err(json!({
            "schema_version": "thinkbrain-text-exp-1",
            "world_id": "curiosity_workshop",
            "selectors": [{
                "template": "go",
                "view": "missing",
                "cases": [{"label": "a", "inactive_values": ["none"], "display": "A", "action_id": "inspect_comb"}],
                "none_lines": ["none"],
                "many_lines": ["many"]
            }]
        }));
        // Selector case with both active_values and inactive_values.
        check_err(json!({
            "schema_version": "thinkbrain-text-exp-1",
            "world_id": "curiosity_workshop",
            "selectors": [{
                "template": "go",
                "view": "things",
                "cases": [{
                    "label": "a",
                    "active_values": ["x"],
                    "inactive_values": ["y"],
                    "display": "A",
                    "action_id": "inspect_comb"
                }],
                "none_lines": ["none"],
                "many_lines": ["many"]
            }]
        }));
        // Diagnostic with adjacent capture slots (no separator between them).
        check_err(json!({
            "schema_version": "thinkbrain-text-exp-1",
            "world_id": "curiosity_workshop",
            "diagnostics": [{"template": "give {*a} {*b}", "lines": ["bad"]}]
        }));
        // Diagnostic with empty lines.
        check_err(json!({
            "schema_version": "thinkbrain-text-exp-1",
            "world_id": "curiosity_workshop",
            "diagnostics": [{"template": "oops", "lines": []}]
        }));
        // Legacy exp-0 rejects presentation/selectors/diagnostics.
        for field in ["presentation", "selectors", "diagnostics"] {
            check_err(json!({
                "schema_version": "thinkbrain-text-exp-0",
                "world_id": "curiosity_workshop",
                "routes": [],
                field: if field == "presentation" { json!({}) } else { json!([]) }
            }));
        }
    }

    fn two_ending_world() -> Vec<u8> {
        serde_json::to_vec(&json!({
            "schema_version": "thinkbrain-core-exp-1",
            "world_id": "two_endings",
            "kinds": {
                "Actor": {
                    "properties": {
                        "state": {"type": "text", "max_bytes": 16, "default": "open"},
                        "pinged": {"type": "bool", "default": false}
                    }
                }
            },
            "relations": {},
            "entities": [{"id": "player", "kind": "Actor"}],
            "initial_relations": [],
            "actions": [
                {
                    "id": "ping",
                    "label": "Ping",
                    "params": {},
                    "allow_when": {"op": "true"},
                    "discover_when": {"op": "true"},
                    "rules": [{
                        "effects": [
                            {"op": "set_prop", "entity": "player", "prop": "pinged", "value": true},
                            {"op": "emit", "text": "PING_DISPATCHED"}
                        ]
                    }]
                },
                {
                    "id": "finish_a",
                    "label": "Finish A",
                    "params": {},
                    "allow_when": {"op": "true"},
                    "discover_when": {"op": "true"},
                    "rules": [{
                        "effects": [
                            {"op": "set_prop", "entity": "player", "prop": "state", "value": "a"},
                            {"op": "emit", "text": "Reached A."}
                        ]
                    }]
                },
                {
                    "id": "finish_b",
                    "label": "Finish B",
                    "params": {},
                    "allow_when": {"op": "true"},
                    "discover_when": {"op": "true"},
                    "rules": [{
                        "effects": [
                            {"op": "set_prop", "entity": "player", "prop": "state", "value": "b"},
                            {"op": "emit", "text": "Reached B."}
                        ]
                    }]
                }
            ],
            "views": [{
                "id": "status",
                "title": "Status",
                "sections": [{"kind": "text", "fallback": "State: {player.state}"}]
            }],
            "endings": [
                {
                    "id": "ending_a",
                    "when": {"op": "prop_eq", "entity": "player", "prop": "state", "value": "a"},
                    "text": "You chose path A."
                },
                {
                    "id": "ending_b",
                    "when": {"op": "prop_eq", "entity": "player", "prop": "state", "value": "b"},
                    "text": "You chose path B."
                }
            ]
        }))
        .unwrap()
    }

    fn two_ending_adapter(raw: &[u8], presentation: Value) -> Adapter {
        let sidecar = json!({
            "schema_version": "thinkbrain-text-exp-1",
            "world_id": "two_endings",
            "routes": [
                {"phrase": "ping", "action_id": "ping"},
                {"phrase": "finish a", "action_id": "finish_a"},
                {"phrase": "finish b", "action_id": "finish_b"}
            ],
            "presentation": presentation
        });
        Adapter::compile(raw, &serde_json::to_vec(&sidecar).unwrap()).unwrap()
    }

    #[test]
    fn sentinel_silent_ending_loop_and_post_ending_invariants() {
        let raw = two_ending_world();

        // 1. Unconfigured ending in ended_by_id (with empty ended_lines) must exit immediately
        //    rather than entering a silent prompt loop; resolve() returns Unknown.
        let partial = two_ending_adapter(
            &raw,
            json!({"ended_by_id": {"ending_a": ["Over ({ending_id}): {ending_text}"]}}),
        );
        {
            let mut session = Session::new(compile_world_bytes(&raw).unwrap(), 1);
            // Trailing commands would loop forever or print silent prompts if play() did not exit.
            let mut input = Cursor::new(b"finish b\nping\n1\nping\n".as_slice());
            let mut out = Vec::new();
            let code = play(&mut input, &mut out, &mut session, &partial).unwrap();
            assert_eq!(code, std::process::ExitCode::SUCCESS);
            let text = String::from_utf8(out).unwrap();
            assert_eq!(
                text.matches("Type a command, an advertised number, or q: ")
                    .count(),
                1
            );
            assert!(text.contains("You chose path B."));
            assert!(text.contains("The adventure has ended."));
            assert!(!text.contains("PING_DISPATCHED"));
            assert_eq!(session.observe().unwrap().step.0, 1);
            assert_eq!(
                partial.resolve("ping", &session.observe().unwrap()),
                Resolution::Unknown
            );
        }

        // 2. Configured ending prints reminder on repeated commands (phrases + numbered affordance),
        //    never dispatches another world action, and exits cleanly on `q`.
        {
            let mut session = Session::new(compile_world_bytes(&raw).unwrap(), 1);
            let mut input = Cursor::new(b"finish a\nping\n1\nunknown cmd\nq\n".as_slice());
            let mut out = Vec::new();
            let code = play(&mut input, &mut out, &mut session, &partial).unwrap();
            assert_eq!(code, std::process::ExitCode::SUCCESS);
            let text = String::from_utf8(out).unwrap();
            assert_eq!(
                text.matches("Over (ending_a): You chose path A.").count(),
                3
            );
            assert!(text.contains("Leaving the adventure."));
            assert!(!text.contains("PING_DISPATCHED"));
            assert_eq!(session.observe().unwrap().step.0, 1);
            let mut control = Session::new(compile_world_bytes(&raw).unwrap(), 1);
            let _ = control.step(Event::PlayerAction {
                action_id: "finish_a".to_owned(),
                bindings: BTreeMap::new(),
            });
            assert_eq!(
                session.export_snapshot_json().unwrap(),
                control.export_snapshot_json().unwrap()
            );
            assert_eq!(session.inspect_debug(), control.inspect_debug());
        }

        // 3. Configured ending handles EOF cleanly without dispatching any action.
        {
            let mut session = Session::new(compile_world_bytes(&raw).unwrap(), 1);
            let mut input = Cursor::new(b"finish a\nping\n".as_slice());
            let mut out = Vec::new();
            let code = play(&mut input, &mut out, &mut session, &partial).unwrap();
            assert_eq!(code, std::process::ExitCode::SUCCESS);
            let text = String::from_utf8(out).unwrap();
            assert_eq!(
                text.matches("Over (ending_a): You chose path A.").count(),
                1
            );
            assert!(text.contains("End of input."));
            assert!(!text.contains("PING_DISPATCHED"));
            assert_eq!(session.observe().unwrap().step.0, 1);
        }

        // 4. Explicit empty response in ended_by_id (both with and without default ended_lines)
        //    terminates cleanly instead of silently looping, while other endings keep default.
        let empty_override = two_ending_adapter(
            &raw,
            json!({
                "ended_lines": ["Default end: {ending_id}"],
                "ended_by_id": {"ending_a": []}
            }),
        );
        {
            let mut session = Session::new(compile_world_bytes(&raw).unwrap(), 1);
            let mut input = Cursor::new(b"finish a\nping\n".as_slice());
            let mut out = Vec::new();
            let code = play(&mut input, &mut out, &mut session, &empty_override).unwrap();
            assert_eq!(code, std::process::ExitCode::SUCCESS);
            let text = String::from_utf8(out).unwrap();
            assert_eq!(
                text.matches("Type a command, an advertised number, or q: ")
                    .count(),
                1
            );
            assert!(!text.contains("Default end:"));
            assert!(!text.contains("PING_DISPATCHED"));
            assert_eq!(
                empty_override.resolve("ping", &session.observe().unwrap()),
                Resolution::Unknown
            );
        }
        {
            let mut session = Session::new(compile_world_bytes(&raw).unwrap(), 1);
            let mut input = Cursor::new(b"finish b\nping\nq\n".as_slice());
            let mut out = Vec::new();
            let code = play(&mut input, &mut out, &mut session, &empty_override).unwrap();
            assert_eq!(code, std::process::ExitCode::SUCCESS);
            let text = String::from_utf8(out).unwrap();
            assert_eq!(text.matches("Default end: ending_b").count(), 1);
            assert!(!text.contains("PING_DISPATCHED"));
            assert_eq!(session.observe().unwrap().step.0, 1);
        }

        // 5. Ordinary termination (no ended_lines or ended_by_id) is preserved.
        let ordinary = two_ending_adapter(&raw, json!({}));
        {
            let mut session = Session::new(compile_world_bytes(&raw).unwrap(), 1);
            let mut input = Cursor::new(b"finish a\nping\n".as_slice());
            let mut out = Vec::new();
            let code = play(&mut input, &mut out, &mut session, &ordinary).unwrap();
            assert_eq!(code, std::process::ExitCode::SUCCESS);
            let text = String::from_utf8(out).unwrap();
            assert_eq!(
                text.matches("Type a command, an advertised number, or q: ")
                    .count(),
                1
            );
            assert!(!text.contains("PING_DISPATCHED"));
            assert_eq!(session.observe().unwrap().step.0, 1);
        }
    }

    #[test]
    fn scribe_selector_bounds_duplicate_labels_and_entry_metering() {
        use crate::text::MAX_SECTION_FILTERS;
        use thinkbrain_core::{ObservedPropertyEntry, ObservedSection};

        let raw = curiosity_core();
        let make_selector = |section_titles: Vec<String>, cases: Vec<Value>| {
            let doc = json!({
                "schema_version": "thinkbrain-text-exp-1",
                "world_id": "curiosity_workshop",
                "selectors": [{
                    "template": "act",
                    "view": "things",
                    "section_titles": section_titles,
                    "cases": cases,
                    "none_lines": ["None."],
                    "many_lines": ["Many: {matches}"]
                }]
            });
            Adapter::compile(&raw, &serde_json::to_vec(&doc).unwrap())
        };
        let case = |label: &str, action_id: &str| {
            json!({
                "label": label,
                "active_values": ["yes"],
                "display": label,
                "action_id": action_id
            })
        };

        // Exact section_titles boundary: 32 accepted, 33 rejected.
        let at_limit: Vec<String> = (0..MAX_SECTION_FILTERS).map(|i| format!("s{i}")).collect();
        assert!(make_selector(at_limit, vec![case("flag", "inspect_comb")]).is_ok());
        let over_limit: Vec<String> = (0..=MAX_SECTION_FILTERS).map(|i| format!("s{i}")).collect();
        let err = make_selector(over_limit, vec![case("flag", "inspect_comb")])
            .err()
            .unwrap();
        assert!(
            err.contains("section filter limit"),
            "unexpected err: {err}"
        );

        // Duplicate selector case labels rejected at compile time.
        let dup_err = make_selector(
            vec!["Flags".to_owned()],
            vec![case("flag", "inspect_comb"), case("flag", "count_petals")],
        )
        .err()
        .unwrap();
        assert!(
            dup_err.contains("duplicate case label"),
            "unexpected err: {dup_err}"
        );

        // Distinct case labels accepted; selector entries are metered against MAX_MATCH_WORK.
        let adapter = make_selector(
            vec!["Flags".to_owned()],
            vec![
                case("flag_a", "inspect_comb"),
                case("flag_b", "count_petals"),
            ],
        )
        .unwrap();
        let session = Session::new(compile_world_bytes(&raw).unwrap(), 42);
        let before_snap = session.export_snapshot_json().unwrap();
        let base_obs = session.observe().unwrap();

        let mut ok_obs = base_obs.clone();
        ok_obs.views[0]
            .sections
            .push(ObservedSection::PropertyList {
                title: "Flags".to_owned(),
                entries: vec![ObservedPropertyEntry {
                    label: "flag_a".to_owned(),
                    value: "yes".to_owned(),
                }],
            });
        assert_eq!(
            adapter.resolve("act", &ok_obs),
            Resolution::Event(Event::PlayerAction {
                action_id: "inspect_comb".to_owned(),
                bindings: BTreeMap::new(),
            })
        );

        // Exact MAX_MATCH_WORK (16_384) boundary for a 1-case selector on a 1-section view:
        // existing section (2) + Flags section (2) + exact selector (1) + case (1) +
        // entries + none_lines (1) = entries + 7 -> 16_377 succeeds, 16_378 aborts.
        let single = make_selector(
            vec!["Flags".to_owned()],
            vec![case("flag_a", "inspect_comb")],
        )
        .unwrap();
        let make_prop_obs = |count: usize| {
            let mut obs = base_obs.clone();
            obs.views[0].sections.push(ObservedSection::PropertyList {
                title: "Flags".to_owned(),
                entries: (0..count)
                    .map(|i| ObservedPropertyEntry {
                        label: format!("other_{i}"),
                        value: "no".to_owned(),
                    })
                    .collect(),
            });
            obs
        };
        assert_eq!(
            single.resolve("act", &make_prop_obs(16_377)),
            Resolution::Display(vec!["None.".to_owned()])
        );
        assert_eq!(
            single.resolve("act", &make_prop_obs(16_378)),
            Resolution::Unknown
        );
        assert_eq!(
            adapter.resolve("act", &make_prop_obs(16_378)),
            Resolution::Unknown
        );
        assert_eq!(session.export_snapshot_json().unwrap(), before_snap);
    }

    #[test]
    fn lexicographer_slot_spelling_interpolation_and_section_scopes() {
        let raw = include_bytes!("../../../../fixtures/scenarios/locked_door.json");
        let sidecar = json!({
            "schema_version": "thinkbrain-text-exp-1",
            "world_id": "locked_door",
            "lexicon": [
                {"entity": "brass_key", "phrases": ["key", "brass key", "shiny key"]},
                {"entity": "iron_door", "phrases": ["door", "iron door", "bolted door"]},
                {"entity": "secret_hatch", "phrases": ["hatch"]}
            ],
            "patterns": [
                {"template": "take {item}", "action_id": "take_item"},
                {
                    "template": "unlock {door} with {key}",
                    "action_id": "unlock_door",
                    "slots": {
                        "key": {"scope": {"view": "carried", "section": "Holding"}}
                    }
                }
            ],
            "reads": [
                {
                    "template": "inspect carried {tool}",
                    "slots": {
                        "tool": {
                            "allow": ["brass_key"],
                            "scope": {"view": "carried", "section": "Holding"}
                        }
                    },
                    "lines": ["You turn the carried key over in your palm."]
                }
            ],
            "diagnostics": [
                // 1. Carried key + visible door -> echoes player-typed spellings (single-pass!).
                {
                    "template": "use {tool} on {target}",
                    "slots": {
                        "tool": {
                            "allow": ["brass_key"],
                            "scope": {"view": "carried", "section": "Holding"}
                        },
                        "target": {"allow": ["iron_door", "secret_hatch"]}
                    },
                    "lines": ["Nothing happens when you use {tool} on {target}."]
                },
                // 2. Visible-but-not-carried key -> distinct refusal!
                {
                    "template": "use {tool} on {target}",
                    "slots": {
                        "tool": {"allow": ["brass_key"]},
                        "target": {"allow": ["iron_door", "secret_hatch"]}
                    },
                    "lines": ["You need to take {tool} first before using it on {target}."]
                },
                // 3. Uncarried unlock fallback.
                {
                    "template": "unlock {door} with {*tool}",
                    "slots": {"door": {"allow": ["iron_door"]}},
                    "lines": ["You are not carrying {tool} to unlock {door}."]
                }
            ]
        });
        let adapter = Adapter::compile(raw, &serde_json::to_vec(&sidecar).unwrap()).unwrap();
        let mut session = Session::new(compile_world_bytes(raw).unwrap(), 42);
        let obs0 = session.observe().unwrap();

        // Key is visible in Anteroom (`scene` / `Items Here`), NOT carried (`carried` / `Holding`):
        // - `unlock bolted door with brass key` skips carried-scoped pattern and hits diagnostic.
        assert_eq!(
            adapter.resolve("unlock bolted door with brass key", &obs0),
            Resolution::Display(vec![
                "You are not carrying brass key to unlock bolted door.".to_owned()
            ])
        );
        // - `inspect carried key` does not match carried-scoped read.
        assert_eq!(
            adapter.resolve("inspect carried key", &obs0),
            Resolution::Unknown
        );
        // - `use shiny key on bolted door` hits uncarried diagnostic, echoing typed spellings.
        assert_eq!(
            adapter.resolve("use shiny key on bolted door", &obs0),
            Resolution::Display(vec![
                "You need to take shiny key first before using it on bolted door.".to_owned()
            ])
        );
        // - Hidden `secret_hatch` never matches either diagnostic.
        assert_eq!(
            adapter.resolve("use key on hatch", &obs0),
            Resolution::Unknown
        );

        // Take brass key -> now in `carried` / `Holding`!
        let Resolution::Event(take_ev) = adapter.resolve("take key", &obs0) else {
            panic!("expected take_item(brass_key)");
        };
        assert!(matches!(
            session.step(take_ev),
            StepOutcome::Committed { .. }
        ));
        let obs1 = session.observe().unwrap();

        assert_eq!(
            adapter.resolve("unlock bolted door with brass key", &obs1),
            Resolution::Event(Event::PlayerAction {
                action_id: "unlock_door".to_owned(),
                bindings: [
                    ("door".to_owned(), "iron_door".to_owned()),
                    ("key".to_owned(), "brass_key".to_owned()),
                ]
                .into_iter()
                .collect(),
            })
        );
        assert_eq!(
            adapter.resolve("inspect carried key", &obs1),
            Resolution::Display(vec![
                "You turn the carried key over in your palm.".to_owned()
            ])
        );
        assert_eq!(
            adapter.resolve("use shiny key on bolted door", &obs1),
            Resolution::Display(vec![
                "Nothing happens when you use shiny key on bolted door.".to_owned()
            ])
        );
        // Single-pass substitution: a player typing `{door}` for {*tool} is NEVER re-expanded!
        assert_eq!(
            adapter.resolve("unlock iron door with {door}", &obs0),
            Resolution::Display(vec![
                "You are not carrying {door} to unlock iron door.".to_owned()
            ])
        );

        // Compile-time validation rejects unknown scope views and empty/oversized sections.
        for bad_scope in [
            json!({"view": "missing_view", "section": "Holding"}),
            json!({"view": "carried", "section": ""}),
            json!({"view": "carried", "section": "x".repeat(257)}),
        ] {
            let bad = json!({
                "schema_version": "thinkbrain-text-exp-1",
                "world_id": "locked_door",
                "patterns": [{
                    "template": "take {item}",
                    "action_id": "take_item",
                    "slots": {"item": {"scope": bad_scope}}
                }]
            });
            assert!(Adapter::compile(raw, &serde_json::to_vec(&bad).unwrap()).is_err());
        }
    }

    #[test]
    fn interpreter_capture_first_and_compact_phrase_group_diagnostics_bounds() {
        let raw = curiosity_core();
        let sidecar = json!({
            "schema_version": "thinkbrain-text-exp-1",
            "world_id": "curiosity_workshop",
            "phrases": {
                "odile": ["odile", "cartographer", "odile voss"],
                "verbs": (0..64).map(|i| format!("verb{i}")).collect::<Vec<_>>()
            },
            "lexicon": [
                {"entity": "beekeeper", "phrases": ["beekeeper", "publican"]},
                {"entity": "hidden_item", "phrases": ["relic"]}
            ],
            "patterns": [
                {"template": "greet {target}", "action_id": "greet_beekeeper"}
            ],
            "diagnostics": [
                // Capture-first declared BEFORE literal-first to verify literal-first still wins!
                {
                    "template": "{*verb} {who}",
                    "slots": {"who": {"allow": ["beekeeper", "hidden_item"]}},
                    "lines": ["Nothing happens when you {verb} {who}."]
                },
                {
                    "template": "{*verb} @odile",
                    "lines": ["There is no Odile here (tried '{verb}')."]
                },
                {
                    "template": "greet @odile",
                    "lines": ["Literal-first greeting beat capture-first."]
                },
                {
                    "template": "@verbs {who}",
                    "slots": {"who": {"allow": ["beekeeper"]}},
                    "lines": ["Compact group matched {who}."]
                },
                {
                    "template": "use {*tool} on {*target}",
                    "lines": ["There is no {tool} here (for {target})."]
                }
            ]
        });
        let adapter = Adapter::compile(&raw, &serde_json::to_vec(&sidecar).unwrap()).unwrap();
        let session = Session::new(compile_world_bytes(&raw).unwrap(), 42);
        let obs = session.observe().unwrap();

        // 0. Separated two-capture diagnostic works cleanly for two-operand absent commands.
        assert_eq!(
            adapter.resolve("use loupe on rubbing", &obs),
            Resolution::Display(vec!["There is no loupe here (for rubbing).".to_owned()])
        );

        // 1. Valid action still beats capture-first diagnostic!
        assert!(matches!(
            adapter.resolve("greet beekeeper", &obs),
            Resolution::Event(Event::PlayerAction { action_id, .. }) if action_id == "greet_beekeeper"
        ));
        // 2. Literal-first diagnostic beats capture-first diagnostic even when declared later!
        assert_eq!(
            adapter.resolve("greet odile voss", &obs),
            Resolution::Display(vec![
                "Literal-first greeting beat capture-first.".to_owned()
            ])
        );
        // 3. Capture-first with phrase-group anchor matches any verb!
        assert_eq!(
            adapter.resolve("kick the cartographer", &obs),
            Resolution::Display(vec![
                "There is no Odile here (tried 'kick the').".to_owned()
            ])
        );
        // 4. Capture-first with visible entity slot echoes both verb and entity spelling.
        assert_eq!(
            adapter.resolve("poke publican", &obs),
            Resolution::Display(vec!["Nothing happens when you poke publican.".to_owned()])
        );
        // 5. Hidden entity NEVER matches capture-first entity slot!
        assert_eq!(adapter.resolve("poke relic", &obs), Resolution::Unknown);
        // 6. Compact @group diagnostic matches any of the 64 variants without expanding to 64 rules!
        assert_eq!(
            adapter.resolve("verb63 beekeeper", &obs),
            Resolution::Display(vec!["Compact group matched beekeeper.".to_owned()])
        );

        // 7. Compact representation fits 20 * 64 = 1,280 effective variants into 20 rules
        //    (well under MAX_COMPILED_DIAGNOSTICS = 512) when they share one first-word prefix.
        let compact_many = json!({
            "schema_version": "thinkbrain-text-exp-1",
            "world_id": "curiosity_workshop",
            "phrases": {"tail": (0..64).map(|i| format!("t{i}")).collect::<Vec<_>>()},
            "diagnostics": (0..20)
                .map(|i| json!({"template": format!("cmd{i} @tail"), "lines": [format!("ok {i}")]}))
                .collect::<Vec<_>>()
        });
        let compact_adapter =
            Adapter::compile(&raw, &serde_json::to_vec(&compact_many).unwrap()).unwrap();
        assert_eq!(
            compact_adapter.resolve("cmd19 t63", &obs),
            Resolution::Display(vec!["ok 19".to_owned()])
        );

        // 8. Cannot circumvent MAX_EXPANDED_PER_DIAGNOSTIC (16 * 16 = 256 > 128 rejected!).
        let exp_bomb = json!({
            "schema_version": "thinkbrain-text-exp-1",
            "world_id": "curiosity_workshop",
            "phrases": {
                "a": (0..16).map(|i| format!("a{i}")).collect::<Vec<_>>(),
                "b": (0..16).map(|i| format!("b{i}")).collect::<Vec<_>>()
            },
            "diagnostics": [{"template": "@a @b", "lines": ["bomb"]}]
        });
        assert!(Adapter::compile(&raw, &serde_json::to_vec(&exp_bomb).unwrap()).is_err());

        // 9. Unanchored bare {*anything} and leading entity slot {who} rejected!
        for bad_tpl in ["{*anything}", "{who} here"] {
            let bad = json!({
                "schema_version": "thinkbrain-text-exp-1",
                "world_id": "curiosity_workshop",
                "diagnostics": [{
                    "template": bad_tpl,
                    "slots": if bad_tpl.contains("{who}") {
                        json!({"who": {"allow": ["beekeeper"]}})
                    } else {
                        json!({})
                    },
                    "lines": ["bad"]
                }]
            });
            assert!(
                Adapter::compile(&raw, &serde_json::to_vec(&bad).unwrap()).is_err(),
                "expected error for {bad_tpl}"
            );
        }

        // 10. Exact MAX_CAPTURE_FIRST_DIAGNOSTICS (64) boundary: 64 accepted, 65 rejected.
        let make_cap_first = |n: usize| {
            json!({
                "schema_version": "thinkbrain-text-exp-1",
                "world_id": "curiosity_workshop",
                "diagnostics": (0..n)
                    .map(|i| json!({"template": format!("{{*v}} anchor{i}"), "lines": ["ok"]}))
                    .collect::<Vec<_>>()
            })
        };
        assert!(Adapter::compile(&raw, &serde_json::to_vec(&make_cap_first(64)).unwrap()).is_ok());
        assert!(Adapter::compile(&raw, &serde_json::to_vec(&make_cap_first(65)).unwrap()).is_err());

        // 11. Index fan-out bound (65 rules * 64 distinct first words = 4,160 > 4,096 rejected!).
        let fanout = json!({
            "schema_version": "thinkbrain-text-exp-1",
            "world_id": "curiosity_workshop",
            "phrases": {"g": (0..64).map(|i| format!("w{i}")).collect::<Vec<_>>()},
            "diagnostics": (0..65)
                .map(|i| json!({"template": format!("@g end{i}"), "lines": ["ok"]}))
                .collect::<Vec<_>>()
        });
        assert!(Adapter::compile(&raw, &serde_json::to_vec(&fanout).unwrap()).is_err());

        // 12. Runtime MAX_MATCH_WORK (16_384) still bounds compact group matching!
        //     300 rules under "probe" * 64 group variants = 19,200 > 16,384 -> aborts cleanly.
        let runtime_bomb = json!({
            "schema_version": "thinkbrain-text-exp-1",
            "world_id": "curiosity_workshop",
            "phrases": {"g": (0..64).map(|i| format!("v{i}")).collect::<Vec<_>>()},
            "diagnostics": (0..300)
                .map(|_| json!({"template": "probe @g", "lines": ["hit"]}))
                .collect::<Vec<_>>()
        });
        let bomb_adapter =
            Adapter::compile(&raw, &serde_json::to_vec(&runtime_bomb).unwrap()).unwrap();
        assert_eq!(
            bomb_adapter.resolve("probe nope", &obs),
            Resolution::Unknown
        );
    }

    #[test]
    fn grammarian_one_word_capture_p3_semantics_bounds_and_rejections() {
        let raw = crate::author::emit_core(
            include_bytes!("../../../../fixtures/authoring/curiosity_workshop.json"),
            &thinkbrain_core::Limits::default(),
        )
        .unwrap();
        let world = thinkbrain_core::compile_world_bytes(&raw).unwrap();
        let session = Session::new(world, 42);
        let obs = session.observe().unwrap();

        let sidecar = json!({
            "schema_version": "thinkbrain-text-exp-1",
            "world_id": "curiosity_workshop",
            "phrases": {
                "xref": ["xref", "compare"],
                "conn": ["with", "and"]
            },
            "lexicon": [
                {"entity": "beekeeper", "phrases": ["beekeeper"]},
                {"entity": "hidden_item", "phrases": ["secret"]}
            ],
            "patterns": [
                {"template": "greet {target}", "action_id": "greet_beekeeper"}
            ],
            "diagnostics": [
                {"template": "@xref {*only:word}", "lines": ["Usage: xref A B (got '{only}')."]},
                {"template": "@xref {*lhs} @conn {*rhs}", "lines": ["Connector unknown '{lhs}' vs '{rhs}'."]},
                {"template": "@xref {*lhs:word} {*rest}", "lines": ["Unknown left '{lhs}' before '{rest}'."]},
                {"template": "pair {*a:word} {*b:word}", "lines": ["Two words: {a} | {b}"]},
                {"template": "tail {*lead} {*last:word}", "lines": ["Lead '{lead}' + last '{last}'"]},
                {"template": "{*verb:word} {who}", "slots": {"who": {"allow": ["beekeeper", "hidden_item"]}}, "lines": ["One-word verb '{verb}' on {who}."]}
            ]
        });
        let adapter = Adapter::compile(&raw, &serde_json::to_vec(&sidecar).unwrap()).unwrap();

        // 1. Exact one-word capture matches 1 word (`xref zzz`), never 2 words (`xref zzz folio`).
        assert_eq!(
            adapter.resolve("xref zzz", &obs),
            Resolution::Display(vec!["Usage: xref A B (got 'zzz').".to_owned()])
        );
        assert_eq!(
            adapter.resolve("compare zzz", &obs),
            Resolution::Display(vec!["Usage: xref A B (got 'zzz').".to_owned()])
        );

        // 2. Adjacent {*lhs:word} {*rest} splits unambiguously at token 1 (`xref zzz folio` and `xref zzz a b`).
        assert_eq!(
            adapter.resolve("xref zzz folio", &obs),
            Resolution::Display(vec!["Unknown left 'zzz' before 'folio'.".to_owned()])
        );
        assert_eq!(
            adapter.resolve("xref zzz old map", &obs),
            Resolution::Display(vec!["Unknown left 'zzz' before 'old map'.".to_owned()])
        );
        // Connector rule precedes bare split when connector is present.
        assert_eq!(
            adapter.resolve("xref two words with folio", &obs),
            Resolution::Display(vec!["Connector unknown 'two words' vs 'folio'.".to_owned()])
        );

        // 3. Exact-one + exact-one and multi + exact-one split unambiguously.
        assert_eq!(
            adapter.resolve("pair alpha beta", &obs),
            Resolution::Display(vec!["Two words: alpha | beta".to_owned()])
        );
        assert_eq!(
            adapter.resolve("pair alpha beta gamma", &obs),
            Resolution::Unknown
        );
        assert_eq!(
            adapter.resolve("tail one two three", &obs),
            Resolution::Display(vec!["Lead 'one two' + last 'three'".to_owned()])
        );

        // 4. Anchored capture-first {*verb:word} {who}: matches 1-word verb on visible entity,
        //    never matches 2-word verb, never shadows valid action, never discloses hidden entity.
        assert_eq!(
            adapter.resolve("poke beekeeper", &obs),
            Resolution::Display(vec!["One-word verb 'poke' on beekeeper.".to_owned()])
        );
        assert_eq!(
            adapter.resolve("gently poke beekeeper", &obs),
            Resolution::Unknown
        );
        assert!(matches!(
            adapter.resolve("greet beekeeper", &obs),
            Resolution::Event(_)
        ));
        assert_eq!(adapter.resolve("poke secret", &obs), Resolution::Unknown);

        // 5. Single-pass interpolation: typed "{rest}" in lhs is never re-expanded.
        assert_eq!(
            adapter.resolve("xref {rest} folio", &obs),
            Resolution::Display(vec!["Unknown left '{rest}' before 'folio'.".to_owned()])
        );

        // 6. Malformed modifiers, unanchored capture-first (including capture-only pairs),
        //    adjacent unbounded captures, duplicate base names, and mixed arities are rejected.
        for bad_tpl in [
            "xref {*a:two}",
            "xref {*a:}",
            "xref {*:word}",
            "xref {*a:word:word}",
            "xref {who:word}",
            "xref {*a} {*b}",
            "xref {*a:word} {*a}",
            "{*only:word}",
            "{*a:word} {*b}",
            "{*a:word} {*b:word}",
        ] {
            let bad = json!({
                "schema_version": "thinkbrain-text-exp-1",
                "world_id": "curiosity_workshop",
                "diagnostics": [{
                    "template": bad_tpl,
                    "slots": if bad_tpl.contains("{who") {
                        json!({"who": {"allow": ["beekeeper"]}})
                    } else {
                        json!({})
                    },
                    "lines": ["bad"]
                }]
            });
            assert!(
                Adapter::compile(&raw, &serde_json::to_vec(&bad).unwrap()).is_err(),
                "expected rejection for {bad_tpl}"
            );
        }

        // Mixed arity across templates in a single diagnostic must be rejected.
        let mixed = json!({
            "schema_version": "thinkbrain-text-exp-1",
            "world_id": "curiosity_workshop",
            "diagnostics": [{
                "templates": ["xref {*a:word}", "xref {*a}"],
                "lines": ["bad"]
            }]
        });
        assert!(Adapter::compile(&raw, &serde_json::to_vec(&mixed).unwrap()).is_err());
    }

    #[test]
    fn interpreter_selectors_and_diagnostics_cover_g5_g6_g7_on_synthetic_records() {
        let raw = include_bytes!("../../../../fixtures/synthetic/seed_vault/world.json");
        let sidecar = json!({
            "schema_version": "thinkbrain-text-exp-1",
            "world_id": "seed_vault",
            "phrases": {
                "rye": ["rye", "lot-1"]
            },
            "lexicon": [
                {"entity": "keeper_seal", "phrases": ["seal", "keeper's seal"]}
            ],
            "patterns": [
                {"template": "take {item}", "action_id": "take"}
            ],
            "routes": [
                {"phrase": "amend rye to viable", "action_id": "lot1_draft_viable"},
                {"phrase": "amend door to vented", "action_id": "lot2_draft_vented"},
                {"phrase": "stamp rye", "action_id": "lot1_commit"},
                {"phrase": "stamp door", "action_id": "lot2_commit"}
            ],
            "selectors": [
                {
                    "template": "stamp",
                    "view": "pending",
                    "section_titles": ["Pending drafts"],
                    "cases": [
                        {
                            "label": "LOT-1",
                            "inactive_values": ["none", ""],
                            "display": "LOT-1",
                            "action_id": "lot1_commit"
                        },
                        {
                            "label": "LOT-2",
                            "inactive_values": ["none", ""],
                            "display": "LOT-2",
                            "action_id": "lot2_commit"
                        }
                    ],
                    "none_lines": ["There are no pending drafts to stamp."],
                    "many_lines": [
                        "Several cards are waiting. Say which, e.g. 'stamp rye'.",
                        "Pending drafts: {matches}."
                    ]
                }
            ],
            "diagnostics": [
                {
                    "template": "amend @rye to {*value}",
                    "lines": ["'{value}' cannot be filed on LOT-1 (Rye Germination). Choose DORMANT, VIABLE or SPOILED."]
                },
                {
                    "template": "amend",
                    "lines": ["Amend which record? Try 'amend <record> to <value>'."]
                },
                {
                    "template": "take {*target}",
                    "lines": ["There is no {target} here."]
                }
            ],
            "presentation": {
                "opening_lines": ["=== THE SEED VAULT ===", "Welcome to the vault."],
                "ended_by_id": {
                    "spoiled": [
                        "ENDING — SPOILED.",
                        "The shift is already over."
                    ]
                },
                "ended_lines": ["{ending_id}: {ending_text}"],
                "refusal_prefix": ""
            }
        });

        let adapter = Adapter::compile(raw, &serde_json::to_vec(&sidecar).unwrap()).unwrap();
        let mut session = Session::new(compile_world_bytes(raw).unwrap(), 101);
        let obs0 = session.observe().unwrap();

        // 0 drafts -> none_lines (zero state mutation).
        assert_eq!(
            adapter.resolve("stamp", &obs0),
            Resolution::Display(vec!["There are no pending drafts to stamp.".to_owned()])
        );
        // Invalid authored value diagnostic.
        assert_eq!(
            adapter.resolve("amend rye to purple", &obs0),
            Resolution::Display(vec![
                "'purple' cannot be filed on LOT-1 (Rye Germination). Choose DORMANT, VIABLE or SPOILED.".to_owned()
            ])
        );
        // Incomplete command diagnostic.
        assert_eq!(
            adapter.resolve("amend", &obs0),
            Resolution::Display(vec![
                "Amend which record? Try 'amend <record> to <value>'.".to_owned()
            ])
        );
        // Unknown target diagnostic (while visible `take seal` still resolves to real action!).
        assert!(matches!(
            adapter.resolve("take seal", &obs0),
            Resolution::Event(Event::PlayerAction { action_id, .. }) if action_id == "take"
        ));
        assert_eq!(
            adapter.resolve("take notebook", &obs0),
            Resolution::Display(vec!["There is no notebook here.".to_owned()])
        );

        // 1 pending draft -> bare `stamp` dispatches `lot1_commit`!
        let Resolution::Event(ev1) = adapter.resolve("amend rye to viable", &obs0) else {
            panic!("expected lot1_draft_viable");
        };
        assert!(matches!(session.step(ev1), StepOutcome::Committed { .. }));
        let obs1 = session.observe().unwrap();
        assert_eq!(
            adapter.resolve("stamp", &obs1),
            Resolution::Event(Event::PlayerAction {
                action_id: "lot1_commit".to_owned(),
                bindings: BTreeMap::new(),
            })
        );

        // 2 pending drafts -> bare `stamp` returns clarification listing both observed drafts!
        let Resolution::Event(ev2) = adapter.resolve("amend door to vented", &obs1) else {
            panic!("expected lot2_draft_vented");
        };
        assert!(matches!(session.step(ev2), StepOutcome::Committed { .. }));
        let obs2 = session.observe().unwrap();
        assert_eq!(
            adapter.resolve("stamp", &obs2),
            Resolution::Display(vec![
                "Several cards are waiting. Say which, e.g. 'stamp rye'.".to_owned(),
                "Pending drafts: LOT-1, LOT-2.".to_owned(),
            ])
        );

        // G6 opening lines + G7 bare refusal prefix in play() loop!
        let mut s_play = Session::new(compile_world_bytes(raw).unwrap(), 101);
        let mut input = Cursor::new(b"stamp rye\nq\n".as_slice());
        let mut out = Vec::new();
        let code = play(&mut input, &mut out, &mut s_play, &adapter).unwrap();
        assert_eq!(code, std::process::ExitCode::SUCCESS);
        let rendered = String::from_utf8(out).unwrap();
        assert!(rendered.contains("=== THE SEED VAULT ==="));
        assert!(rendered.contains("Welcome to the vault."));
        assert!(!rendered.contains("Not completed: "));
    }
}
