#[cfg(test)]
mod tests {
    use crate::text::Adapter;
    use crate::text::*;
    use serde_json::{Value, json};
    use std::collections::{BTreeMap, BTreeSet};
    use thinkbrain_core::{Limits, Session, StepOutcome, compile_world_bytes};

    fn world() -> Vec<u8> {
        let raw = crate::author::emit_core(
            include_bytes!("../../../../fixtures/authoring/curiosity_workshop.json"),
            &Limits::default(),
        )
        .unwrap();
        let mut world: Value = serde_json::from_slice(&raw).unwrap();
        for n in 0..40 {
            world["entities"].as_array_mut().unwrap().push(json!({
                "id": format!("doc_{n:02}"),
                "kind": "Object",
                "props": {"name": format!("Document {n}"), "visible": true}
            }));
        }
        world["actions"].as_array_mut().unwrap().push(json!({
            "id": "compare",
            "label": "Compare documents",
            "params": {"a": "Object", "b": "Object"},
            "discover_when": {"op": "false"},
            "allow_when": {"op": "true"},
            "rules": [{"effects": [{"op": "emit", "text": "Compared."}]}]
        }));
        world["actions"].as_array_mut().unwrap().push(json!({
            "id": "special_pair",
            "label": "Special pair",
            "params": {},
            "discover_when": {"op": "false"},
            "allow_when": {"op": "true"},
            "rules": [{"effects": [{"op": "emit", "text": "Special."}]}]
        }));
        serde_json::to_vec(&world).unwrap()
    }

    fn sidecar() -> Value {
        let mut nouns: Vec<Value> = (0..40)
            .map(|n| json!({"phrase": format!("document {n}"), "entity": format!("doc_{n:02}")}))
            .collect();
        nouns.extend([
            json!({"phrase": "beekeeper", "entity": "beekeeper"}),
            json!({"phrase": "hive", "entity": "hive"}),
            json!({"phrase": "beekeeper", "entity": "hidden_item"}),
            json!({"phrase": "secret", "entity": "hidden_item"}),
        ]);
        json!({
            "schema_version": "thinkbrain-text-exp-1",
            "world_id": "curiosity_workshop",
            "lexicon": nouns,
            "patterns": [
                {"template": "compare {a} with {b}", "action_id": "compare"},
                {"template": "xref {a} {b}", "action_id": "compare"},
                {"template": "greet {target}", "action_id": "greet_beekeeper"}
            ],
            "routes": [{"phrase": "greet beekeeper", "action_id": "greet_beekeeper",
                        "bindings": {"target": "beekeeper"}}]
        })
    }

    fn compile(raw: &[u8], sidecar: &Value) -> Adapter {
        Adapter::compile(raw, &serde_json::to_vec(sidecar).unwrap()).unwrap()
    }

    #[test]
    fn one_grammar_replaces_cartesian_aliases_and_executes_typed_events() {
        let raw = world();
        let adapter = compile(&raw, &sidecar());
        let mut session = Session::new(compile_world_bytes(&raw).unwrap(), 42);
        let obs = session.observe().unwrap();
        for a in 0..40 {
            for b in 0..40 {
                let expected = Resolution::Event(Event::PlayerAction {
                    action_id: "compare".to_owned(),
                    bindings: [
                        ("a".to_owned(), format!("doc_{a:02}")),
                        ("b".to_owned(), format!("doc_{b:02}")),
                    ]
                    .into_iter()
                    .collect(),
                });
                for command in [
                    format!("  COMPARE document {a} WITH document {b}  "),
                    format!("xref document {a} document {b}"),
                ] {
                    assert_eq!(adapter.resolve(&command, &obs), expected);
                }
            }
        }
        let Resolution::Event(event) = adapter.resolve("compare document 39 with document 0", &obs)
        else {
            panic!("expected typed event");
        };
        assert!(matches!(
            session.step(event),
            StepOutcome::Committed { narrative, .. } if narrative == ["Compared."]
        ));
    }

    #[test]
    fn only_observation_visible_ids_participate_and_ambiguity_is_explicit() {
        let raw = world();
        let session = Session::new(compile_world_bytes(&raw).unwrap(), 42);
        let obs = session.observe().unwrap();
        let mut source = sidecar();
        let adapter = compile(&raw, &source);
        assert_eq!(adapter.resolve("greet secret", &obs), Resolution::Unknown);
        assert!(matches!(
            adapter.resolve("greet beekeeper", &obs),
            Resolution::Event(Event::PlayerAction { action_id, bindings })
                if action_id == "greet_beekeeper" && bindings["target"] == "beekeeper"
        ));
        source["lexicon"]
            .as_array_mut()
            .unwrap()
            .push(json!({"phrase": "beekeeper", "entity": "hive"}));
        let adapter = compile(&raw, &source);
        assert_eq!(
            adapter.resolve("greet beekeeper", &obs),
            Resolution::Ambiguous
        );
        // Unknown or ambiguous parsing never enters Session::step.
        assert_eq!(session.observe().unwrap(), obs);

        // Adjacent slots can be ambiguous even when every noun has a single ID.
        let mut source = sidecar();
        source["lexicon"].as_array_mut().unwrap().extend([
            json!({"phrase": "red", "entity": "doc_00"}),
            json!({"phrase": "blue green", "entity": "doc_01"}),
            json!({"phrase": "red blue", "entity": "doc_02"}),
            json!({"phrase": "green", "entity": "doc_03"}),
        ]);
        let adapter = compile(&raw, &source);
        assert_eq!(
            adapter.resolve("xref red blue green", &obs),
            Resolution::Ambiguous
        );
    }

    #[test]
    fn invalid_patterns_and_exhausted_search_refuse_without_partial_choice() {
        let raw = world();
        let session = Session::new(compile_world_bytes(&raw).unwrap(), 42);
        let obs = session.observe().unwrap();
        for bad in [
            "compare {a} with {a}",
            "{a} compare {b}",
            "compare {a} with {missing}",
            "compare {a} with {b} {extra}",
            "compare {a}",
            "compare {a}with {b}",
        ] {
            let mut source = sidecar();
            source["patterns"][0]["template"] = json!(bad);
            assert!(Adapter::compile(&raw, &serde_json::to_vec(&source).unwrap()).is_err());
        }
        let mut source = sidecar();
        source["patterns"] = json!(vec![
            json!({"template": "greet {target}", "action_id": "greet_beekeeper"});
            1_000
        ]);
        let adapter = compile(&raw, &source);
        assert_eq!(
            adapter.resolve("greet beekeeper", &obs),
            Resolution::Unknown
        );
    }

    #[test]
    fn required_visibility_is_checked_at_compile_and_resolution() {
        let raw = world();
        let session = Session::new(compile_world_bytes(&raw).unwrap(), 42);
        let obs = session.observe().unwrap();
        let mut source = sidecar();
        source["patterns"] = json!([{
            "template": "sip {target}", "action_id": "greet_beekeeper",
            "requires_visible": ["hive"]
        }]);
        assert!(matches!(
            compile(&raw, &source).resolve("sip beekeeper", &obs),
            Resolution::Event(_)
        ));
        source["patterns"][0]["requires_visible"] = json!(["hidden_item"]);
        assert_eq!(
            compile(&raw, &source).resolve("sip beekeeper", &obs),
            Resolution::Unknown
        );
        source["patterns"][0]["requires_visible"] = json!(["absent_entity"]);
        assert!(Adapter::compile(&raw, &serde_json::to_vec(&source).unwrap()).is_err());
        source["patterns"][0]["requires_visible"] =
            json!((0..16).map(|n| format!("doc_{n:02}")).collect::<Vec<_>>());
        assert!(Adapter::compile(&raw, &serde_json::to_vec(&source).unwrap()).is_err());
    }

    #[test]
    fn exact_and_grammar_events_compete_without_priority() {
        let raw = world();
        let session = Session::new(compile_world_bytes(&raw).unwrap(), 42);
        let obs = session.observe().unwrap();
        let mut source = sidecar();
        source["routes"][0]["action_id"] = json!("flare_beekeeper");
        assert_eq!(
            compile(&raw, &source).resolve("greet beekeeper", &obs),
            Resolution::Ambiguous
        );
    }

    #[test]
    fn suffix_literals_and_visible_wrong_kind_nouns() {
        let mut w: Value = serde_json::from_slice(&world()).unwrap();
        w["kinds"]["Marker"] = json!({});
        w["entities"].as_array_mut().unwrap().push(json!({
            "id": "marker", "kind": "Marker"
        }));
        w["views"].as_array_mut().unwrap().push(json!({
            "id": "markers", "title": "Markers",
            "sections": [{
                "kind": "entity_list", "title": "Markers",
                "entity_kind": "Marker", "filter": {"op": "true"}, "label": "Marker"
            }]
        }));
        let raw = serde_json::to_vec(&w).unwrap();
        let session = Session::new(compile_world_bytes(&raw).unwrap(), 42);
        let obs = session.observe().unwrap();
        assert!(
            obs.views
                .iter()
                .any(|view| view.sections.iter().any(|section| {
                    matches!(section, thinkbrain_core::ObservedSection::EntityList { items, .. }
                if items.iter().any(|item| item.entity_id == "marker"))
                }))
        );
        let mut source = sidecar();
        source["patterns"] = json!([{
            "template": "greet {target} slowly", "action_id": "greet_beekeeper"
        }]);
        source["lexicon"].as_array_mut().unwrap().extend([
            json!({"phrase": "beekeeper", "entity": "marker"}),
            json!({"phrase": "marker", "entity": "marker"}),
        ]);
        let adapter = compile(&raw, &source);
        assert!(matches!(
            adapter.resolve("greet beekeeper slowly", &obs),
            Resolution::Event(Event::PlayerAction { bindings, .. })
                if bindings["target"] == "beekeeper"
        ));
        assert_eq!(
            adapter.resolve("greet marker slowly", &obs),
            Resolution::Unknown
        );
        assert_eq!(
            adapter.resolve("greet beekeeper quickly", &obs),
            Resolution::Unknown
        );
    }

    #[test]
    fn exact_exp0_stays_strict_and_exp1_requires_matching_world() {
        let raw = world();
        let session = Session::new(compile_world_bytes(&raw).unwrap(), 42);
        let obs = session.observe().unwrap();
        let mut source = json!({
            "schema_version": "thinkbrain-text-exp-0",
            "world_id": "curiosity_workshop",
            "routes": sidecar()["routes"]
        });
        assert!(matches!(
            compile(&raw, &source).resolve("greet beekeeper", &obs),
            Resolution::Event(_)
        ));
        for field in ["lexicon", "patterns", "phrases"] {
            source[field] = json!([]);
            assert!(Adapter::compile(&raw, &serde_json::to_vec(&source).unwrap()).is_err());
            source.as_object_mut().unwrap().remove(field);
        }
        let mut source = sidecar();
        source["world_id"] = json!("different_world");
        assert!(Adapter::compile(&raw, &serde_json::to_vec(&source).unwrap()).is_err());
    }

    #[test]
    fn phrase_groups_optionals_compact_lexicon_and_match_only_slots() {
        let raw = world();
        let session = Session::new(compile_world_bytes(&raw).unwrap(), 42);
        let obs = session.observe().unwrap();
        let source = json!({
            "schema_version": "thinkbrain-text-exp-1",
            "world_id": "curiosity_workshop",
            "phrases": {
                "inspect": ["inspect", "examine", "look at"],
                "salute": ["salute", "hail"]
            },
            "lexicon": [
                {"entity": "beekeeper", "phrases": ["beekeeper", "barkeep"]},
                {"entity": "hive", "phrases": ["hive", "stone hive"]},
                {"entity": "hidden_item", "phrases": ["relic", "hidden relic"]}
            ],
            "patterns": [
                {
                    "template": "@inspect [the] {target}",
                    "action_id": "greet_beekeeper",
                    "slots": {"target": {"allow": ["beekeeper"]}}
                },
                {
                    "templates": ["@salute [the] {who}", "wave at [the] {who}"],
                    "action_id": "special_pair",
                    "slots": {"who": {"allow": ["beekeeper", "hidden_item"]}}
                },
                {
                    "template": "@salute [the] room",
                    "action_id": "special_pair",
                    "requires_any_visible": ["hidden_item", "hive"]
                }
            ]
        });
        let adapter = compile(&raw, &source);
        let expected_greet = Resolution::Event(Event::PlayerAction {
            action_id: "greet_beekeeper".to_owned(),
            bindings: [("target".to_owned(), "beekeeper".to_owned())]
                .into_iter()
                .collect(),
        });
        for cmd in [
            "inspect beekeeper",
            "examine the barkeep",
            "look at the beekeeper",
            "look at barkeep",
        ] {
            assert_eq!(adapter.resolve(cmd, &obs), expected_greet, "{cmd}");
        }
        // Hive is visible and in lexicon, but excluded by `target` allowlist.
        assert_eq!(adapter.resolve("inspect hive", &obs), Resolution::Unknown);

        // Zero-parameter action via match-only slot and 0-slot phrase group.
        let expected_special = Resolution::Event(Event::PlayerAction {
            action_id: "special_pair".to_owned(),
            bindings: BTreeMap::new(),
        });
        for cmd in [
            "salute beekeeper",
            "hail the barkeep",
            "wave at beekeeper",
            "salute room",
            "hail the room",
        ] {
            assert_eq!(adapter.resolve(cmd, &obs), expected_special, "{cmd}");
        }
        // Hidden entity in match-only slot never resolves.
        assert_eq!(adapter.resolve("salute relic", &obs), Resolution::Unknown);
    }

    #[test]
    fn pair_restrictions_fixed_bindings_and_explicit_fallback_precedence() {
        let raw = world();
        let session = Session::new(compile_world_bytes(&raw).unwrap(), 42);
        let obs = session.observe().unwrap();
        let source = json!({
            "schema_version": "thinkbrain-text-exp-1",
            "world_id": "curiosity_workshop",
            "lexicon": [
                {"entity": "doc_00", "phrases": ["alpha"]},
                {"entity": "doc_01", "phrases": ["beta"]},
                {"entity": "doc_02", "phrases": ["gamma"]},
                {"entity": "hidden_item", "phrases": ["ghost"]},
                {"entity": "beekeeper", "phrases": ["beekeeper"]},
                {"entity": "hive", "phrases": ["hive"]}
            ],
            "patterns": [
                {
                    "template": "pair {x} with {y}",
                    "action_id": "special_pair",
                    "slots": {
                        "x": {"allow": ["doc_00"]},
                        "y": {"allow": ["doc_01"]}
                    }
                },
                {
                    "template": "pair {a} with {b}",
                    "action_id": "compare",
                    "exclude_pairs": [["doc_02", "doc_02"]],
                    "fallback": true
                },
                {
                    "template": "check {a} against {b}",
                    "action_id": "compare",
                    "allow_pairs": [["doc_00", "doc_01"], ["doc_01", "doc_02"]]
                },
                {
                    "template": "poke {who}",
                    "action_id": "flare_beekeeper",
                    "bindings": {"target": "beekeeper"},
                    "slots": {"who": {"allow": ["beekeeper"]}},
                    "requires_visible": ["hidden_item"]
                },
                {
                    "template": "poke {target}",
                    "action_id": "greet_beekeeper",
                    "fallback": true
                }
            ]
        });
        let adapter = compile(&raw, &source);

        // Primary special_pair wins over fallback compare for (doc_00, doc_01).
        assert_eq!(
            adapter.resolve("pair alpha with beta", &obs),
            Resolution::Event(Event::PlayerAction {
                action_id: "special_pair".to_owned(),
                bindings: BTreeMap::new(),
            })
        );
        // General fallback handles other pairs cleanly.
        assert_eq!(
            adapter.resolve("pair beta with gamma", &obs),
            Resolution::Event(Event::PlayerAction {
                action_id: "compare".to_owned(),
                bindings: [
                    ("a".to_owned(), "doc_01".to_owned()),
                    ("b".to_owned(), "doc_02".to_owned()),
                ]
                .into_iter()
                .collect(),
            })
        );
        // Excluded pair is refused atomically.
        assert_eq!(
            adapter.resolve("pair gamma with gamma", &obs),
            Resolution::Unknown
        );
        // allow_pairs admits listed pairs and rejects unlisted ones.
        assert!(matches!(
            adapter.resolve("check alpha against beta", &obs),
            Resolution::Event(Event::PlayerAction { action_id, .. }) if action_id == "compare"
        ));
        assert_eq!(
            adapter.resolve("check alpha against gamma", &obs),
            Resolution::Unknown
        );
        // Hidden primary (requires hidden_item) never shadows visible fallback or leaks existence.
        assert_eq!(
            adapter.resolve("poke beekeeper", &obs),
            Resolution::Event(Event::PlayerAction {
                action_id: "greet_beekeeper".to_owned(),
                bindings: [("target".to_owned(), "beekeeper".to_owned())]
                    .into_iter()
                    .collect(),
            })
        );

        // Two distinct visible fallback patterns still yield explicit ambiguity.
        let ambig_fallback = json!({
            "schema_version": "thinkbrain-text-exp-1",
            "world_id": "curiosity_workshop",
            "lexicon": [{"entity": "beekeeper", "phrases": ["beekeeper"]}],
            "patterns": [
                {"template": "tap {target}", "action_id": "greet_beekeeper", "fallback": true},
                {"template": "tap {target}", "action_id": "flare_beekeeper", "fallback": true}
            ]
        });
        assert_eq!(
            compile(&raw, &ambig_fallback).resolve("tap beekeeper", &obs),
            Resolution::Ambiguous
        );
    }

    #[test]
    fn babel_grammar_bounds_and_malformed_declarations_fail_closed() {
        let raw = world();
        let check_err = |doc: Value| {
            assert!(
                Adapter::compile(&raw, &serde_json::to_vec(&doc).unwrap()).is_err(),
                "expected compile error for {doc}"
            );
        };
        // Both phrase and phrases in lexicon.
        check_err(json!({
            "schema_version": "thinkbrain-text-exp-1",
            "world_id": "curiosity_workshop",
            "lexicon": [{"phrase": "a", "phrases": ["b"], "entity": "beekeeper"}],
            "patterns": []
        }));
        // Unknown phrase group.
        check_err(json!({
            "schema_version": "thinkbrain-text-exp-1",
            "world_id": "curiosity_workshop",
            "lexicon": [],
            "patterns": [{"template": "@missing {target}", "action_id": "greet_beekeeper"}]
        }));
        // Recursive phrase group (@ inside phrases).
        check_err(json!({
            "schema_version": "thinkbrain-text-exp-1",
            "world_id": "curiosity_workshop",
            "phrases": {"a": ["@b"], "b": ["greet"]},
            "lexicon": [],
            "patterns": [{"template": "@a {target}", "action_id": "greet_beekeeper"}]
        }));
        // Expansion limit overflow (64 * 64 = 4096 > 128 per pattern).
        let big: Vec<String> = (0..64).map(|i| format!("w{i}")).collect();
        check_err(json!({
            "schema_version": "thinkbrain-text-exp-1",
            "world_id": "curiosity_workshop",
            "phrases": {"a": big, "b": (0..64).map(|i| format!("x{i}")).collect::<Vec<_>>()},
            "lexicon": [],
            "patterns": [{"template": "@a @b {target}", "action_id": "greet_beekeeper"}]
        }));
        // Both allow and exclude on same slot.
        check_err(json!({
            "schema_version": "thinkbrain-text-exp-1",
            "world_id": "curiosity_workshop",
            "lexicon": [],
            "patterns": [{
                "template": "greet {target}",
                "action_id": "greet_beekeeper",
                "slots": {"target": {"allow": ["beekeeper"], "exclude": ["hive"]}}
            }]
        }));
        // Both allow_pairs and exclude_pairs.
        check_err(json!({
            "schema_version": "thinkbrain-text-exp-1",
            "world_id": "curiosity_workshop",
            "lexicon": [],
            "patterns": [{
                "template": "compare {a} with {b}",
                "action_id": "compare",
                "allow_pairs": [["doc_00", "doc_01"]],
                "exclude_pairs": [["doc_01", "doc_00"]]
            }]
        }));
        // Pair rule on 1-slot pattern.
        check_err(json!({
            "schema_version": "thinkbrain-text-exp-1",
            "world_id": "curiosity_workshop",
            "lexicon": [],
            "patterns": [{
                "template": "greet {target}",
                "action_id": "greet_beekeeper",
                "allow_pairs": [["beekeeper", "beekeeper"]]
            }]
        }));
        // Unused slot spec key.
        check_err(json!({
            "schema_version": "thinkbrain-text-exp-1",
            "world_id": "curiosity_workshop",
            "lexicon": [],
            "patterns": [{
                "template": "greet {target}",
                "action_id": "greet_beekeeper",
                "slots": {"typo": {"allow": ["beekeeper"]}}
            }]
        }));
        // Slot duplicating a fixed binding.
        check_err(json!({
            "schema_version": "thinkbrain-text-exp-1",
            "world_id": "curiosity_workshop",
            "lexicon": [],
            "patterns": [{
                "template": "greet {target}",
                "action_id": "greet_beekeeper",
                "bindings": {"target": "beekeeper"}
            }]
        }));
    }

    #[test]
    fn interpreter_primary_precedence_before_fallback_rendering_and_work_accounting() {
        use thinkbrain_core::{ObservedEntityItem, ObservedPropertyEntry, ObservedSection};

        let raw = crate::author::emit_core(
            include_bytes!("../../../../fixtures/authoring/curiosity_workshop.json"),
            &Limits::default(),
        )
        .unwrap();
        let sidecar = json!({
            "schema_version": "thinkbrain-text-exp-1",
            "world_id": "curiosity_workshop",
            "lexicon": [
                {"entity": "beekeeper", "phrases": ["beekeeper"]},
                {"entity": "hidden_item", "phrases": ["relic"]}
            ],
            "patterns": [
                {"template": "greet {target}", "action_id": "greet_beekeeper"},
                {
                    "template": "touch {who}",
                    "action_id": "inspect_comb",
                    "slots": {"who": {"allow": ["hidden_item"]}}
                }
            ],
            "reads": [
                // Adversarial ordering: budget-exhausting fallback read declared BEFORE
                // exact primary read and overlapping primary slotted action!
                {
                    "template": "status",
                    "view": "things",
                    "section_titles": ["HugeList"],
                    "inline_lists": true,
                    "show_view_title": false,
                    "fallback": true
                },
                {
                    "template": "status",
                    "lines": ["Primary status wins."]
                },
                {
                    "template": "greet beekeeper",
                    "view": "things",
                    "section_titles": ["HugeList"],
                    "inline_lists": true,
                    "show_view_title": false,
                    "fallback": true
                },
                // Fallback for hidden-only action still works when within budget.
                {
                    "template": "touch relic",
                    "lines": ["Fallback touch."],
                    "fallback": true
                },
                // Ambiguous primaries with an exhausting fallback ordered ahead of them.
                {
                    "template": "clash",
                    "view": "things",
                    "section_titles": ["HugeList"],
                    "inline_lists": true,
                    "show_view_title": false,
                    "fallback": true
                },
                {
                    "template": "clash",
                    "lines": ["Primary read A."]
                },
                {
                    "template": "clash",
                    "lines": ["Primary read B."]
                },
                // Ambiguous fallbacks across exact read + exact selector.
                {
                    "template": "fallclash",
                    "lines": ["Fallback read."],
                    "fallback": true
                }
            ],
            "selectors": [
                // Budget-exhausting fallback selector declared BEFORE primary selector
                // and overlapping primary slotted action!
                {
                    "template": "pick",
                    "view": "things",
                    "section_titles": ["HugeProps"],
                    "cases": [{
                        "label": "flag",
                        "active_values": ["yes"],
                        "display": "Flag",
                        "action_id": "count_petals"
                    }],
                    "none_lines": ["Fallback none."],
                    "many_lines": ["Fallback many: {matches}"],
                    "fallback": true
                },
                {
                    "template": "pick",
                    "view": "things",
                    "section_titles": ["SmallProps"],
                    "cases": [{
                        "label": "flag",
                        "active_values": ["yes"],
                        "display": "Flag",
                        "action_id": "inspect_comb"
                    }],
                    "none_lines": ["Primary none."],
                    "many_lines": ["Primary many: {matches}"]
                },
                {
                    "template": "greet beekeeper",
                    "view": "things",
                    "section_titles": ["HugeProps"],
                    "cases": [{
                        "label": "flag",
                        "active_values": ["yes"],
                        "display": "Flag",
                        "action_id": "count_petals"
                    }],
                    "none_lines": ["Fallback selector."],
                    "many_lines": ["Fallback many: {matches}"],
                    "fallback": true
                },
                {
                    "template": "fallclash",
                    "view": "things",
                    "section_titles": ["SmallProps"],
                    "cases": [{
                        "label": "flag",
                        "active_values": ["yes"],
                        "display": "Flag",
                        "action_id": "inspect_comb"
                    }],
                    "none_lines": ["Fallback selector none."],
                    "many_lines": ["Fallback selector many: {matches}"],
                    "fallback": true
                }
            ],
            "diagnostics": [
                {"template": "greet {*x}", "lines": ["Diagnostic: no {x}"]}
            ]
        });
        let adapter = Adapter::compile(&raw, &serde_json::to_vec(&sidecar).unwrap()).unwrap();
        let session = Session::new(compile_world_bytes(&raw).unwrap(), 42);
        let mut obs = session.observe().unwrap();
        obs.views[0].sections.push(ObservedSection::EntityList {
            title: "HugeList".to_owned(),
            items: (0..16_385)
                .map(|i| ObservedEntityItem {
                    entity_id: "beekeeper".to_owned(),
                    label: format!("Item {i}"),
                })
                .collect(),
        });
        obs.views[0].sections.push(ObservedSection::PropertyList {
            title: "HugeProps".to_owned(),
            entries: (0..16_385)
                .map(|i| ObservedPropertyEntry {
                    label: format!("p{i}"),
                    value: "no".to_owned(),
                })
                .collect(),
        });
        obs.views[0].sections.push(ObservedSection::PropertyList {
            title: "SmallProps".to_owned(),
            entries: vec![ObservedPropertyEntry {
                label: "flag".to_owned(),
                value: "yes".to_owned(),
            }],
        });

        // 1. Primary exact read wins without rendering the exhausting fallback read.
        assert_eq!(
            adapter.resolve("status", &obs),
            Resolution::Display(vec!["Primary status wins.".to_owned()])
        );
        // 2. Primary exact selector wins without evaluating the exhausting fallback selector.
        assert_eq!(
            adapter.resolve("pick", &obs),
            Resolution::Event(Event::PlayerAction {
                action_id: "inspect_comb".to_owned(),
                bindings: BTreeMap::new(),
            })
        );
        // 3. Primary slotted action wins without rendering exact fallback read OR evaluating
        //    exact fallback selector, and diagnostic never shadows it.
        assert_eq!(
            adapter.resolve("greet beekeeper", &obs),
            Resolution::Event(Event::PlayerAction {
                action_id: "greet_beekeeper".to_owned(),
                bindings: [("target".to_owned(), "beekeeper".to_owned())]
                    .into_iter()
                    .collect(),
            })
        );
        // 4. Hidden target never triggers primary slotted pattern; fallback read handles it.
        assert_eq!(
            adapter.resolve("touch relic", &obs),
            Resolution::Display(vec!["Fallback touch.".to_owned()])
        );
        // 5. Diagnostic handles genuinely unknown target without shadowing valid actions.
        assert_eq!(
            adapter.resolve("greet phantom", &obs),
            Resolution::Display(vec!["Diagnostic: no phantom".to_owned()])
        );
        // 6. Intentional ambiguity preserved across primaries (despite exhausting fallback ahead)
        //    and across fallbacks (exact read + exact selector).
        assert_eq!(adapter.resolve("clash", &obs), Resolution::Ambiguous);
        assert_eq!(adapter.resolve("fallclash", &obs), Resolution::Ambiguous);
    }

    #[test]
    fn gatekeeper_requires_advertised_distinguishes_visible_eligible_and_advertised() {
        // 1. Visible target vs advertised affordance on locked_door:
        //    brass_key is visible in Anteroom, but unlock_door is only advertised once carried.
        let door_raw = include_bytes!("../../../../fixtures/scenarios/locked_door.json");
        let door_sidecar = json!({
            "schema_version": "thinkbrain-text-exp-1",
            "world_id": "locked_door",
            "lexicon": [
                {"entity": "brass_key", "phrases": ["key", "brass key"]},
                {"entity": "iron_door", "phrases": ["door", "iron door"]}
            ],
            "patterns": [
                {"template": "take {item}", "action_id": "take_item", "requires_advertised": true},
                {
                    "template": "unlock {door} with {key}",
                    "action_id": "unlock_door",
                    "requires_advertised": true
                },
                {
                    "template": "quick unlock",
                    "action_id": "unlock_door",
                    "bindings": {"door": "iron_door", "key": "brass_key"},
                    "requires_advertised": true
                }
            ],
            "diagnostics": [
                {
                    "template": "unlock {door} with {key}",
                    "slots": {
                        "door": {"allow": ["iron_door"]},
                        "key": {"allow": ["brass_key"]}
                    },
                    "lines": ["You cannot unlock {door} with {key} right now."]
                },
                {
                    "template": "quick unlock",
                    "lines": ["Quick unlock is not advertised yet."]
                }
            ]
        });
        let door_adapter =
            Adapter::compile(door_raw, &serde_json::to_vec(&door_sidecar).unwrap()).unwrap();
        let mut door_session = Session::new(compile_world_bytes(door_raw).unwrap(), 42);
        let obs0 = door_session.observe().unwrap();

        // Not yet carried -> unlock_door not advertised -> falls through cleanly to diagnostics.
        assert_eq!(
            door_adapter.resolve("unlock iron door with brass key", &obs0),
            Resolution::Display(vec![
                "You cannot unlock iron door with brass key right now.".to_owned()
            ])
        );
        assert_eq!(
            door_adapter.resolve("quick unlock", &obs0),
            Resolution::Display(vec!["Quick unlock is not advertised yet.".to_owned()])
        );

        // Take key (advertised) -> now unlock_door IS advertised -> resolves and commits!
        let Resolution::Event(take_ev) = door_adapter.resolve("take brass key", &obs0) else {
            panic!("expected advertised take_item");
        };
        assert!(matches!(
            door_session.step(take_ev),
            StepOutcome::Committed { .. }
        ));
        let obs1 = door_session.observe().unwrap();
        assert_eq!(
            door_adapter.resolve("unlock iron door with brass key", &obs1),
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
            door_adapter.resolve("quick unlock", &obs1),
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

        // 2. Core-eligible (allow_when: true) vs advertised (discover_when: false):
        //    greet_beekeeper is eligible in Core, NOT in observation.affordances!
        let workshop_raw = crate::author::emit_core(
            include_bytes!("../../../../fixtures/authoring/curiosity_workshop.json"),
            &Limits::default(),
        )
        .unwrap();
        let workshop_sidecar = json!({
            "schema_version": "thinkbrain-text-exp-1",
            "world_id": "curiosity_workshop",
            "lexicon": [{"entity": "beekeeper", "phrases": ["beekeeper"]}],
            "patterns": [
                {
                    "template": "greet {target}",
                    "action_id": "greet_beekeeper"
                },
                {
                    "template": "advertised greet {target}",
                    "action_id": "greet_beekeeper",
                    "requires_advertised": true
                }
            ],
            "diagnostics": [
                {
                    "template": "advertised greet {*who}",
                    "lines": ["Not advertised for {who}."]
                }
            ]
        });
        let workshop_adapter = Adapter::compile(
            &workshop_raw,
            &serde_json::to_vec(&workshop_sidecar).unwrap(),
        )
        .unwrap();
        let mut workshop_session = Session::new(compile_world_bytes(&workshop_raw).unwrap(), 42);
        let wobs = workshop_session.observe().unwrap();

        // Unadvertised eligible action still works with default requires_advertised: false.
        let Resolution::Event(ev) = workshop_adapter.resolve("greet beekeeper", &wobs) else {
            panic!("expected unadvertised eligible greet_beekeeper");
        };
        assert!(matches!(
            workshop_session.step(ev),
            StepOutcome::Committed { .. }
        ));
        // With requires_advertised: true, adapter checks ONLY observation.affordances (never
        // re-evaluates Core allow_when), so it cleanly falls through to the diagnostic!
        assert_eq!(
            workshop_adapter.resolve("advertised greet beekeeper", &wobs),
            Resolution::Display(vec!["Not advertised for beekeeper.".to_owned()])
        );
    }

    #[test]
    fn factored_grammar_preserves_flat_resolution_on_synthetic_records() {
        // Public counterpart of the private Errata factoring check: every flat exp-0 phrase of the
        // synthetic seed vault resolves identically through the factored exp-1 routing layer at every
        // checkpoint of a walkthrough, and the full sidecar's presentation layer never changes an
        // event the flat oracle resolves.
        let raw = include_bytes!("../../../../fixtures/synthetic/seed_vault/world.json");
        let aliases = include_bytes!("../../../../fixtures/synthetic/seed_vault/aliases.json");
        let grammar = include_bytes!("../../../../fixtures/synthetic/seed_vault/grammar.json");
        let exact = Adapter::compile(raw, aliases).unwrap();
        let mut routing: Value = serde_json::from_slice(grammar).unwrap();
        for key in ["reads", "selectors", "diagnostics", "presentation"] {
            routing.as_object_mut().unwrap().remove(key);
        }
        let factored = Adapter::compile(raw, &serde_json::to_vec(&routing).unwrap()).unwrap();
        let full = Adapter::compile(raw, grammar).unwrap();
        let source: Value = serde_json::from_slice(aliases).unwrap();
        let phrases: BTreeSet<&str> = source["routes"]
            .as_array()
            .unwrap()
            .iter()
            .map(|r| r["phrase"].as_str().unwrap())
            .collect();
        let walk = [
            "talk to ines",
            "compare card with log",
            "take seal",
            "amend rye to viable",
            "stamp rye",
            "go north",
            "take tray",
            "amend door to vented",
            "stamp door",
        ];
        let mut session = Session::new(compile_world_bytes(raw).unwrap(), 7);
        let mut events = 0;
        for (checkpoint, command) in walk.iter().enumerate() {
            let before = session.export_snapshot_json().unwrap();
            let obs = session.observe().unwrap();
            for phrase in &phrases {
                let expected = exact.resolve(phrase, &obs);
                assert_eq!(
                    expected,
                    factored.resolve(phrase, &obs),
                    "{checkpoint}: {phrase}"
                );
                if matches!(expected, Resolution::Event(_)) {
                    events += 1;
                    assert_eq!(
                        expected,
                        full.resolve(phrase, &obs),
                        "{checkpoint}: {phrase}"
                    );
                }
            }
            assert_eq!(
                session.export_snapshot_json().unwrap(),
                before,
                "resolution is read-only"
            );
            let Resolution::Event(event) = exact.resolve(command, &obs) else {
                panic!("walkthrough step {checkpoint} '{command}' must resolve");
            };
            assert!(
                matches!(session.step(event), StepOutcome::Committed { .. }),
                "{command}"
            );
        }
        assert!(
            events > walk.len(),
            "the walk exercises more than its own commands"
        );
        assert!(
            session.ended().is_some(),
            "the walkthrough reaches the morning-truck ending"
        );
    }
}
