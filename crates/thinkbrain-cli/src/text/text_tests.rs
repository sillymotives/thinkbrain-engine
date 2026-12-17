#[cfg(test)]
mod capacity_tests {
    use crate::text::*;
    use serde_json::{Value, json};
    use thinkbrain_core::{Event, Session};

    fn fixture_core() -> Vec<u8> {
        crate::author::emit_core(
            include_bytes!("../../../../fixtures/authoring/curiosity_workshop.json"),
            &thinkbrain_core::Limits::default(),
        )
        .unwrap()
    }

    fn route(phrase: &str, action_id: &str, target: &str) -> Value {
        json!({
            "phrase": phrase,
            "action_id": action_id,
            "bindings": {"target": target}
        })
    }

    fn sidecar(routes: Vec<Value>) -> Vec<u8> {
        serde_json::to_vec(&json!({
            "schema_version": "thinkbrain-text-exp-0",
            "world_id": "curiosity_workshop",
            "routes": routes
        }))
        .unwrap()
    }

    fn ordinary_routes(count: usize) -> Vec<Value> {
        (0..count)
            .map(|i| {
                route(
                    &format!("sample beekeeper {i}"),
                    "greet_beekeeper",
                    "beekeeper",
                )
            })
            .collect()
    }

    #[test]
    fn workshop_large_tier_raises_only_the_exact_route_cap() {
        let core = fixture_core();
        let large = thinkbrain_text::MAX_ROUTES_WORKSHOP_LARGE;
        let over_default = sidecar(ordinary_routes(MAX_ROUTES + 1));
        assert!(Adapter::compile(&core, &over_default).is_err());
        assert!(
            Adapter::compile_with_limits(&core, &over_default, TextAdmissionLimits::conservative())
                .is_err()
        );
        assert!(
            Adapter::compile_with_limits(
                &core,
                &over_default,
                TextAdmissionLimits::workshop_large(),
            )
            .is_ok()
        );
        let at_cap = sidecar(ordinary_routes(large));
        assert!(
            Adapter::compile_with_limits(&core, &at_cap, TextAdmissionLimits::workshop_large())
                .is_ok()
        );
        let over_cap = sidecar(ordinary_routes(large + 1));
        assert!(
            Adapter::compile_with_limits(&core, &over_cap, TextAdmissionLimits::workshop_large())
                .err()
                .unwrap()
                .contains("route count")
        );
        // The report tier label never overrides the typed admission limits.
        assert!(
            Adapter::compile_with_limits_and_report(
                &core,
                &over_default,
                TextAdmissionLimits::conservative(),
                "workshop-large",
            )
            .is_err()
        );
    }

    #[test]
    fn workshop_large_preserves_per_phrase_route_cap() {
        let core = fixture_core();
        let at_per_phrase_cap = sidecar(vec![
            route("dense", "greet_beekeeper", "beekeeper");
            MAX_ROUTES
        ]);
        assert!(
            Adapter::compile_with_limits(
                &core,
                &at_per_phrase_cap,
                TextAdmissionLimits::workshop_large(),
            )
            .is_ok()
        );
        let over_per_phrase_cap = sidecar(vec![
            route("dense", "greet_beekeeper", "beekeeper");
            MAX_ROUTES + 1
        ]);
        assert!(
            Adapter::compile_with_limits(
                &core,
                &over_per_phrase_cap,
                TextAdmissionLimits::workshop_large(),
            )
            .err()
            .unwrap()
            .contains("per-phrase route limit")
        );
    }

    #[test]
    fn trailing_question_and_exclamation_normalise_to_base_phrase() {
        let core = fixture_core();
        let bytes = sidecar(vec![route(
            "greet beekeeper",
            "greet_beekeeper",
            "beekeeper",
        )]);
        let adapter = Adapter::compile(&core, &bytes).unwrap();
        let world = thinkbrain_core::compile_world_bytes(&core).unwrap();
        let session = Session::new(world, 42);
        let observation = session.observe().unwrap();
        let expected = Resolution::Event(Event::PlayerAction {
            action_id: "greet_beekeeper".to_owned(),
            bindings: [("target".to_owned(), "beekeeper".to_owned())]
                .into_iter()
                .collect(),
        });
        for input in [
            "greet beekeeper",
            "greet beekeeper?",
            "greet beekeeper!",
            "Greet Beekeeper???",
            "greet beekeeper ? !",
        ] {
            assert_eq!(
                adapter.resolve(input, &observation),
                expected,
                "input={input:?}"
            );
        }
        for empty in ["?", "!!!", "  ? !  "] {
            assert_eq!(
                adapter.resolve(empty, &observation),
                Resolution::Unknown,
                "input={empty:?}"
            );
        }
    }

    #[test]
    fn expanded_route_boundary_and_last_phrase_resolution() {
        let core = fixture_core();
        let bytes = sidecar(ordinary_routes(MAX_ROUTES));
        assert!(bytes.len() > 64 * 1024);
        let adapter = Adapter::compile(&core, &bytes).unwrap();
        let world = thinkbrain_core::compile_world_bytes(&core).unwrap();
        let session = Session::new(world, 42);
        let observation = session.observe().unwrap();
        for index in [0, 127, 128, MAX_ROUTES - 1] {
            assert_eq!(
                adapter.resolve(&format!("sample beekeeper {index}"), &observation),
                Resolution::Event(Event::PlayerAction {
                    action_id: "greet_beekeeper".to_owned(),
                    bindings: [("target".to_owned(), "beekeeper".to_owned())]
                        .into_iter()
                        .collect(),
                })
            );
        }
        assert_eq!(
            adapter.resolve(&format!("sample beekeeper {MAX_ROUTES}"), &observation),
            Resolution::Unknown
        );
        let over = sidecar(ordinary_routes(MAX_ROUTES + 1));
        assert!(
            Adapter::compile(&core, &over)
                .err()
                .unwrap()
                .contains("route count")
        );
    }

    #[test]
    fn dense_same_phrase_deduplicates_and_never_reveals_hidden_targets() {
        let core = fixture_core();
        let world = thinkbrain_core::compile_world_bytes(&core).unwrap();
        let session = Session::new(world, 42);
        let observation = session.observe().unwrap();
        let mut routes = vec![route("dense", "greet_beekeeper", "beekeeper"); MAX_ROUTES - 1];
        routes.push(route("dense", "look_hidden", "hidden_item"));
        let adapter = Adapter::compile(&core, &sidecar(routes.clone())).unwrap();
        assert!(matches!(
            adapter.resolve("dense", &observation),
            Resolution::Event(Event::PlayerAction { action_id, .. }) if action_id == "greet_beekeeper"
        ));
        routes[MAX_ROUTES - 1] = route("dense", "tend_hive", "hive");
        let adapter = Adapter::compile(&core, &sidecar(routes)).unwrap();
        assert_eq!(
            adapter.resolve("dense", &observation),
            Resolution::Ambiguous
        );
        let hidden = vec![route("dense", "look_hidden", "hidden_item"); MAX_ROUTES];
        let adapter = Adapter::compile(&core, &sidecar(hidden)).unwrap();
        assert_eq!(adapter.resolve("dense", &observation), Resolution::Unknown);
    }

    #[test]
    fn expanded_admission_still_fails_closed_on_bytes_and_nodes() {
        let core = fixture_core();
        let mut bytes = sidecar(ordinary_routes(1));
        bytes.resize(MAX_ALIAS_BYTES, b' ');
        assert!(Adapter::compile(&core, &bytes).is_ok());
        bytes.push(b' ');
        assert!(
            Adapter::compile(&core, &bytes)
                .err()
                .unwrap()
                .contains("JSON payload size")
        );

        let bytes = serde_json::to_vec(&json!({
            "schema_version": "thinkbrain-text-exp-0",
            "world_id": "curiosity_workshop",
            "routes": [],
            "invalid": vec![0; MAX_ALIAS_NODES + 1]
        }))
        .unwrap();
        assert!(bytes.len() < MAX_ALIAS_BYTES);
        assert!(
            Adapter::compile(&core, &bytes)
                .err()
                .unwrap()
                .contains("JSON node count")
        );
    }
}

#[cfg(test)]
mod lantern_tests {
    use crate::text::*;
    use serde_json::{Value, json};

    fn fixture_core() -> Vec<u8> {
        let raw = include_bytes!("../../../../fixtures/authoring/curiosity_workshop.json");
        crate::author::emit_core(raw, &thinkbrain_core::Limits::conservative()).unwrap()
    }

    fn compile_err(core: &[u8], doc: Value) -> TextCompileError {
        let bytes = serde_json::to_vec(&doc).unwrap();
        Adapter::compile_with_limits_and_report(
            core,
            &bytes,
            TextAdmissionLimits::conservative(),
            "conservative",
        )
        .err()
        .expect("expected compilation error")
    }

    #[test]
    fn lantern_reports_exact_json_paths_across_all_sidecar_sections() {
        let core = fixture_core();

        // 1. Unknown schema_version (including exp-1 shaped sidecars with lexicon/patterns)
        let err = compile_err(
            &core,
            json!({ "schema_version": "thinkbrain-text-exp-99", "world_id": "curiosity_workshop", "routes": [] }),
        );
        assert_eq!(err.path, "$.schema_version");
        let err = compile_err(
            &core,
            json!({
                "schema_version": "thinkbrain-text-exp-99",
                "world_id": "curiosity_workshop",
                "lexicon": [{ "phrase": "beekeeper", "entity": "beekeeper" }],
                "patterns": []
            }),
        );
        assert_eq!(err.path, "$.schema_version");
        assert!(err.message.contains("invalid alias schema"));
        assert!(!err.message.contains("lexicon"));

        // 2. World mismatch
        let err = compile_err(
            &core,
            json!({ "schema_version": "thinkbrain-text-exp-1", "world_id": "other_world" }),
        );
        assert_eq!(err.path, "$.world_id");

        // 3. Exact route unknown action points author to compile --list-actions
        let err = compile_err(
            &core,
            json!({
                "schema_version": "thinkbrain-text-exp-1",
                "world_id": "curiosity_workshop",
                "routes": [{ "phrase": "hi", "action_id": "no_such_action" }]
            }),
        );
        assert_eq!(err.path, "$.routes[0].action_id");
        assert!(err.message.contains("--list-actions"));

        // 4. Route unknown binding param
        let err = compile_err(
            &core,
            json!({
                "schema_version": "thinkbrain-text-exp-1",
                "world_id": "curiosity_workshop",
                "routes": [{
                    "phrase": "greet",
                    "action_id": "greet_beekeeper",
                    "bindings": { "wrong": "beekeeper" }
                }]
            }),
        );
        assert_eq!(err.path, "$.routes[0].bindings.wrong");

        // 5. Route requires_visible unknown entity
        let err = compile_err(
            &core,
            json!({
                "schema_version": "thinkbrain-text-exp-1",
                "world_id": "curiosity_workshop",
                "routes": [{
                    "phrase": "greet",
                    "action_id": "greet_beekeeper",
                    "bindings": { "target": "beekeeper" },
                    "requires_visible": ["beekeeper", "ghost_entity"]
                }]
            }),
        );
        assert_eq!(err.path, "$.routes[0].requires_visible[1]");

        // 6. Phrase group variant error
        let err = compile_err(
            &core,
            json!({
                "schema_version": "thinkbrain-text-exp-1",
                "world_id": "curiosity_workshop",
                "phrases": { "verbs": ["ok", "bad {slot}"] }
            }),
        );
        assert_eq!(err.path, "$.phrases.verbs[1]");

        // 7. Lexicon unknown entity
        let err = compile_err(
            &core,
            json!({
                "schema_version": "thinkbrain-text-exp-1",
                "world_id": "curiosity_workshop",
                "lexicon": [{ "phrase": "ghost", "entity": "no_such_entity" }]
            }),
        );
        assert_eq!(err.path, "$.lexicon[0].entity");

        // 8. Pattern unknown action, unknown group, bad slot scope view, bad allow_pairs
        let err = compile_err(
            &core,
            json!({
                "schema_version": "thinkbrain-text-exp-1",
                "world_id": "curiosity_workshop",
                "patterns": [{ "template": "do {target}", "action_id": "missing_act" }]
            }),
        );
        assert_eq!(err.path, "$.patterns[0].action_id");
        assert!(err.message.contains("--list-actions"));

        let err = compile_err(
            &core,
            json!({
                "schema_version": "thinkbrain-text-exp-1",
                "world_id": "curiosity_workshop",
                "patterns": [{
                    "templates": ["greet {target}", "@missing {target}"],
                    "action_id": "greet_beekeeper"
                }]
            }),
        );
        assert_eq!(err.path, "$.patterns[0].templates[1]");

        let err = compile_err(
            &core,
            json!({
                "schema_version": "thinkbrain-text-exp-1",
                "world_id": "curiosity_workshop",
                "patterns": [{
                    "template": "greet {target}",
                    "action_id": "greet_beekeeper",
                    "slots": {
                        "target": { "scope": { "view": "no_such_view", "section": "People" } }
                    }
                }]
            }),
        );
        assert_eq!(err.path, "$.patterns[0].slots.target.scope.view");

        // 9. Read unknown view
        let err = compile_err(
            &core,
            json!({
                "schema_version": "thinkbrain-text-exp-1",
                "world_id": "curiosity_workshop",
                "reads": [{
                    "template": "status",
                    "view": "missing_view"
                }]
            }),
        );
        assert_eq!(err.path, "$.reads[0].view");

        // 10. Selector duplicate case label
        let err = compile_err(
            &core,
            json!({
                "schema_version": "thinkbrain-text-exp-1",
                "world_id": "curiosity_workshop",
                "selectors": [{
                    "template": "go",
                    "view": "things",
                    "cases": [
                        {
                            "label": "Room",
                            "active_values": ["A"],
                            "display": "A",
                            "action_id": "greet_beekeeper",
                            "bindings": { "target": "beekeeper" }
                        },
                        {
                            "label": "Room",
                            "active_values": ["B"],
                            "display": "B",
                            "action_id": "greet_beekeeper",
                            "bindings": { "target": "beekeeper" }
                        }
                    ],
                    "none_lines": ["None."],
                    "many_lines": ["Many: {options}"]
                }]
            }),
        );
        assert_eq!(err.path, "$.selectors[0].cases[1].label");

        // 11. Diagnostic empty lines and bad slot scope view
        let err = compile_err(
            &core,
            json!({
                "schema_version": "thinkbrain-text-exp-1",
                "world_id": "curiosity_workshop",
                "diagnostics": [{
                    "template": "poke {*item}",
                    "lines": []
                }]
            }),
        );
        assert_eq!(err.path, "$.diagnostics[0].lines");

        let err = compile_err(
            &core,
            json!({
                "schema_version": "thinkbrain-text-exp-1",
                "world_id": "curiosity_workshop",
                "diagnostics": [{
                    "template": "poke {item}",
                    "slots": {
                        "item": {
                            "allow": ["beekeeper"],
                            "scope": { "view": "no_such_view", "section": "Visible objects" }
                        }
                    },
                    "lines": ["You cannot poke {item}."]
                }]
            }),
        );
        assert_eq!(err.path, "$.diagnostics[0].slots.item.scope.view");

        // 12. Presentation unknown ending ID
        let err = compile_err(
            &core,
            json!({
                "schema_version": "thinkbrain-text-exp-1",
                "world_id": "curiosity_workshop",
                "presentation": {
                    "ended_by_id": { "not_an_ending": ["Bye."] }
                }
            }),
        );
        assert_eq!(err.path, "$.presentation.ended_by_id.not_an_ending");
    }

    #[test]
    fn lantern_sanitizes_terminal_control_sequences_in_diagnostics() {
        let core = fixture_core();
        let err = compile_err(
            &core,
            json!({
                "schema_version": "thinkbrain-text-exp-1",
                "world_id": "curiosity_workshop",
                "routes": [{
                    "phrase": "hi",
                    "action_id": "bad\u{1b}[31maction"
                }]
            }),
        );
        let plain = err.format_plain();
        assert!(!plain.contains('\u{1b}'));
        assert!(plain.contains("$.routes[0].action_id"));
    }

    #[test]
    fn budget_report_measures_compile_utilisation_and_runtime_ceilings() {
        let core = fixture_core();
        let bytes = serde_json::to_vec(&json!({
            "schema_version": "thinkbrain-text-exp-1",
            "world_id": "curiosity_workshop",
            "routes": [{
                "phrase": "sip",
                "action_id": "greet_beekeeper",
                "bindings": { "target": "beekeeper" }
            }],
            "phrases": {
                "verbs": ["greet", "taste"],
                "poke": ["poke", "prod", "tap"]
            },
            "lexicon": [{ "phrases": ["beekeeper", "keeper"], "entity": "beekeeper" }],
            "patterns": [{
                "template": "@verbs {target}",
                "action_id": "greet_beekeeper"
            }],
            "reads": [{
                "template": "help",
                "lines": ["Type greet beekeeper."]
            }],
            "diagnostics": [{
                "template": "@poke {*item}",
                "lines": ["Nothing happens to {item}."]
            }, {
                "template": "{*item} please",
                "lines": ["No {item} here."]
            }]
        }))
        .unwrap();

        let (_, report) = Adapter::compile_with_limits_and_report(
            &core,
            &bytes,
            TextAdmissionLimits::conservative(),
            "conservative",
        )
        .unwrap();
        assert!(report.valid);
        assert_eq!(report.world_id, "curiosity_workshop");
        assert_eq!(report.schema_version, "thinkbrain-text-exp-1");
        assert_eq!(report.admission_tier, "conservative");
        assert_eq!(report.source_bytes.used, bytes.len());
        assert!(report.source_nodes.used > 0);
        assert_eq!(report.exact_routes.used, 1);
        assert_eq!(report.phrase_groups.used, 2);
        assert_eq!(report.max_variants_per_group.used, 3);
        assert_eq!(report.lexicon_entries.used, 2);
        assert_eq!(report.compiled_patterns.used, 2);
        assert_eq!(report.compiled_patterns_zero_slot, 0);
        assert_eq!(report.compiled_patterns_slotted, 2);
        assert_eq!(report.max_expansion_per_pattern.used, 2);
        assert_eq!(report.compiled_reads.used, 1);
        assert_eq!(report.compiled_diagnostics.used, 2);
        assert_eq!(report.capture_first_diagnostics.used, 1);
        assert_eq!(report.total_effective_diagnostic_variants, 4);
        assert_eq!(report.max_effective_expansion_per_diagnostic.used, 3);
        assert_eq!(report.runtime_ceilings.max_match_work_per_command, 16_384);
        assert_eq!(report.runtime_ceilings.max_references_per_rule, 16);
    }
}
