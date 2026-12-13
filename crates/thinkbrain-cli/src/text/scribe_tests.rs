#[cfg(test)]
mod tests {
    use crate::text::{Adapter, Resolution, play};
    use serde_json::{Value, json};
    use std::io::Cursor;
    use thinkbrain_core::{Limits, Session, compile_world_bytes};

    fn curiosity_core() -> Vec<u8> {
        crate::author::emit_core(
            include_bytes!("../../../../fixtures/authoring/curiosity_workshop.json"),
            &Limits::default(),
        )
        .unwrap()
    }

    #[test]
    fn scribe_enforces_visibility_precedence_ambiguity_and_sanitization() {
        let raw = curiosity_core();
        let mut session = Session::new(compile_world_bytes(&raw).unwrap(), 42);
        let obs = session.observe().unwrap();
        let sidecar = json!({
            "schema_version": "thinkbrain-text-exp-1",
            "world_id": "curiosity_workshop",
            "lexicon": [
                {"entity": "beekeeper", "phrases": ["beekeeper"]},
                {"entity": "hidden_item", "phrases": ["secret"]}
            ],
            "patterns": [
                {"template": "check {target}", "action_id": "greet_beekeeper"}
            ],
            "reads": [
                {
                    "template": "peek {who}",
                    "slots": {"who": {"allow": ["beekeeper", "hidden_item"]}},
                    "lines": ["Visible target card\u{1b}[31m."]
                },
                {
                    "template": "check {who}",
                    "slots": {"who": {"allow": ["beekeeper"]}},
                    "lines": ["Primary read conflicts with primary action."]
                },
                {
                    "template": "status",
                    "lines": ["Primary status (hidden gate)."],
                    "requires_visible": ["hidden_item"]
                },
                {
                    "template": "status",
                    "lines": ["Fallback status."],
                    "fallback": true
                }
            ]
        });
        let adapter = Adapter::compile(&raw, &serde_json::to_vec(&sidecar).unwrap()).unwrap();
        // Hidden entity never resolves in slotted read.
        assert_eq!(adapter.resolve("peek secret", &obs), Resolution::Unknown);
        assert_eq!(
            adapter.resolve("peek beekeeper", &obs),
            Resolution::Display(vec!["Visible target card\u{1b}[31m.".to_owned()])
        );
        // Primary read + primary action -> explicit ambiguity.
        assert_eq!(
            adapter.resolve("check beekeeper", &obs),
            Resolution::Ambiguous
        );
        // Hidden primary read never shadows visible fallback read.
        assert_eq!(
            adapter.resolve("status", &obs),
            Resolution::Display(vec!["Fallback status.".to_owned()])
        );
        // Terminal escape sequences are neutralized when printed in text::play.
        let mut input = Cursor::new(b"peek beekeeper\nq\n".as_slice());
        let mut out = Vec::new();
        let _ = play(&mut input, &mut out, &mut session, &adapter).unwrap();
        let rendered = String::from_utf8(out).unwrap();
        assert!(rendered.contains("Visible target card"));
        assert!(!rendered.contains('\u{1b}'));
    }

    #[test]
    fn scribe_malformed_declarations_and_bounds_fail_closed() {
        let raw = curiosity_core();
        let check_err = |doc: Value| {
            assert!(
                Adapter::compile(&raw, &serde_json::to_vec(&doc).unwrap()).is_err(),
                "expected compile error for {doc}"
            );
        };
        // Unknown view ID.
        check_err(json!({
            "schema_version": "thinkbrain-text-exp-1",
            "world_id": "curiosity_workshop",
            "reads": [{"template": "ledger", "view": "nonexistent_view"}]
        }));
        // Empty output (no view, lines, or header).
        check_err(json!({
            "schema_version": "thinkbrain-text-exp-1",
            "world_id": "curiosity_workshop",
            "reads": [{"template": "empty"}]
        }));
        // Read slot missing allowlist.
        check_err(json!({
            "schema_version": "thinkbrain-text-exp-1",
            "world_id": "curiosity_workshop",
            "reads": [{"template": "peek {who}", "lines": ["hi"]}]
        }));
        // Read slot with unknown entity.
        check_err(json!({
            "schema_version": "thinkbrain-text-exp-1",
            "world_id": "curiosity_workshop",
            "reads": [{
                "template": "peek {who}",
                "slots": {"who": {"allow": ["ghost_entity"]}},
                "lines": ["hi"]
            }]
        }));
        // Oversized line.
        check_err(json!({
            "schema_version": "thinkbrain-text-exp-1",
            "world_id": "curiosity_workshop",
            "reads": [{"template": "big", "lines": ["x".repeat(513)]}]
        }));
        // Legacy exp-0 rejects reads field.
        check_err(json!({
            "schema_version": "thinkbrain-text-exp-0",
            "world_id": "curiosity_workshop",
            "routes": [],
            "reads": []
        }));
    }

    #[test]
    fn scribe_meters_inline_lists_and_text_lines_without_mutating_state() {
        use thinkbrain_core::{ObservedEntityItem, ObservedSection};

        let raw = curiosity_core();
        let sidecar = json!({
            "schema_version": "thinkbrain-text-exp-1",
            "world_id": "curiosity_workshop",
            "reads": [
                {
                    "template": "inline",
                    "view": "things",
                    "section_titles": ["Crowd"],
                    "inline_lists": true,
                    "show_view_title": false
                },
                {
                    "template": "prose",
                    "view": "things",
                    "section_titles": ["Notes"],
                    "show_view_title": false
                }
            ]
        });
        let adapter = Adapter::compile(&raw, &serde_json::to_vec(&sidecar).unwrap()).unwrap();
        let session = Session::new(compile_world_bytes(&raw).unwrap(), 42);
        let before_snap = session.export_snapshot_json().unwrap();
        let before_debug = session.inspect_debug();
        let base_obs = session.observe().unwrap();

        // Within MAX_MATCH_WORK (16_384): inline list of 16 items renders cleanly.
        let mut small_obs = base_obs.clone();
        small_obs.views[0]
            .sections
            .push(ObservedSection::EntityList {
                title: "Crowd".to_owned(),
                items: (0..16)
                    .map(|i| ObservedEntityItem {
                        entity_id: format!("e{i}"),
                        label: format!("Item {i}"),
                    })
                    .collect(),
            });
        let Resolution::Display(lines) = adapter.resolve("inline", &small_obs) else {
            panic!("expected inline display within budget");
        };
        assert_eq!(lines.len(), 1);
        assert!(lines[0].starts_with("Crowd: Item 0, Item 1, "));

        // Exact MAX_MATCH_WORK (16_384) boundary:
        // 1 (exact read check) + 1 (section) + 16_382 (inline items) = 16_384 succeeds;
        // 16_383 inline items = 16_385 aborts atomically to Unknown.
        let mut at_budget = base_obs.clone();
        at_budget.views[0]
            .sections
            .push(ObservedSection::EntityList {
                title: "Crowd".to_owned(),
                items: (0..16_382)
                    .map(|i| ObservedEntityItem {
                        entity_id: format!("e{i}"),
                        label: format!("Item {i}"),
                    })
                    .collect(),
            });
        assert!(matches!(
            adapter.resolve("inline", &at_budget),
            Resolution::Display(ref lines) if lines.len() == 1
        ));

        let mut over_budget = base_obs.clone();
        over_budget.views[0]
            .sections
            .push(ObservedSection::EntityList {
                title: "Crowd".to_owned(),
                items: (0..16_383)
                    .map(|i| ObservedEntityItem {
                        entity_id: format!("e{i}"),
                        label: format!("Item {i}"),
                    })
                    .collect(),
            });
        assert_eq!(adapter.resolve("inline", &over_budget), Resolution::Unknown);

        // Exceeding MAX_MATCH_WORK via text lines also aborts atomically.
        let mut huge_text = base_obs;
        huge_text.views[0].sections.push(ObservedSection::Text {
            title: Some("Notes".to_owned()),
            text: "line\n".repeat(16_385),
        });
        assert_eq!(adapter.resolve("prose", &huge_text), Resolution::Unknown);

        // Read-only purity: session state and debug state are untouched.
        assert_eq!(session.export_snapshot_json().unwrap(), before_snap);
        assert_eq!(session.inspect_debug(), before_debug);
    }

    #[test]
    fn typesetter_inline_lists_honour_show_section_titles_false_and_preserve_defaults() {
        let raw = include_bytes!("../../../../fixtures/scenarios/locked_door.json");
        let make_adapter = |extra: Value| {
            let mut route = json!({
                "template": "inv",
                "view": "scene",
                "section_titles": ["Items Here", "Passages"],
                "inline_lists": true,
                "show_view_title": false
            });
            for (k, v) in extra.as_object().unwrap() {
                route[k] = v.clone();
            }
            Adapter::compile(
                raw,
                &serde_json::to_vec(&json!({
                    "schema_version": "thinkbrain-text-exp-1",
                    "world_id": "locked_door",
                    "reads": [route]
                }))
                .unwrap(),
            )
            .unwrap()
        };
        let session = Session::new(compile_world_bytes(raw).unwrap(), 42);
        let obs = session.observe().unwrap();

        // 1. Default (show_section_titles omitted) preserves "Title: item" inline format.
        assert_eq!(
            make_adapter(json!({})).resolve("inv", &obs),
            Resolution::Display(vec![
                "Items Here: brass key".to_owned(),
                "Passages: iron door".to_owned(),
            ])
        );
        // 2. Explicit show_section_titles: true keeps "Title: item" (and section_labels rename).
        assert_eq!(
            make_adapter(json!({
                "show_section_titles": true,
                "section_labels": {"Items Here": "Floor"}
            }))
            .resolve("inv", &obs),
            Resolution::Display(vec![
                "Floor: brass key".to_owned(),
                "Passages: iron door".to_owned(),
            ])
        );
        // 3. Explicit show_section_titles: false omits "Title: " while preserving separator & order.
        assert_eq!(
            make_adapter(json!({
                "show_section_titles": false,
                "list_separator": "\n"
            }))
            .resolve("inv", &obs),
            Resolution::Display(vec!["brass key".to_owned(), "iron door".to_owned()])
        );
    }

    #[test]
    fn scribe_renders_representative_readonly_views_without_mutating_state_synthetic() {
        let raw = include_bytes!("../../../../fixtures/synthetic/seed_vault/world.json");
        let sidecar = json!({
            "schema_version": "thinkbrain-text-exp-1",
            "world_id": "seed_vault",
            "phrases": {
                "inspect": ["inspect", "examine"]
            },
            "lexicon": [],
            "patterns": [],
            "reads": [
                {
                    "template": "ledger",
                    "view": "ledger",
                    "header": ["=== VAULT LEDGER ==="],
                    "footer": ["Tip: amend <record> to <value>."]
                },
                {
                    "template": "diff",
                    "view": "diff",
                    "header": ["=== SHIFT DIFF ==="],
                    "empty": ["No active differences."]
                },
                {
                    "template": "notebook",
                    "view": "notebook",
                    "header": ["=== NOTEBOOK ==="],
                    "empty": ["No study insights logged yet."]
                },
                {
                    "template": "history",
                    "view": "ledger",
                    "section_titles": ["Revisions"],
                    "empty": ["Nothing interesting happens."]
                },
                {
                    "templates": ["@inspect rye", "@inspect lot-1"],
                    "view": "records",
                    "section_titles": ["LOT-1"],
                    "show_view_title": false
                },
                {
                    "template": "help",
                    "view": "scene",
                    "section_titles": ["Exits", "Objects", "Nearby"],
                    "section_labels": {"Objects": "Visible here", "Nearby": "Present"},
                    "inline_lists": true,
                    "list_separator": "; ",
                    "header": ["Help"],
                    "footer": ["Commands: look | help"]
                }
            ]
        });
        let adapter = Adapter::compile(raw, &serde_json::to_vec(&sidecar).unwrap()).unwrap();
        let mut session = Session::new(compile_world_bytes(raw).unwrap(), 101);
        let before_snap = session.export_snapshot_json().unwrap();
        let before_debug = session.inspect_debug();
        let obs = session.observe().unwrap();

        // 1. ledger
        let Resolution::Display(ledger) = adapter.resolve("ledger", &obs) else {
            panic!("expected read display for ledger");
        };
        assert_eq!(ledger[0], "=== VAULT LEDGER ===");
        assert!(ledger.iter().any(|l| l.contains("LOT-1")));
        assert_eq!(ledger.last().unwrap(), "Tip: amend <record> to <value>.");

        // 2. diff (empty at initial state -> authored empty block)
        let Resolution::Display(diff) = adapter.resolve("diff", &obs) else {
            panic!("expected read display for diff");
        };
        assert_eq!(diff, vec!["=== SHIFT DIFF ===", "No active differences."]);

        // 3. notebook (empty initially)
        let Resolution::Display(notebook) = adapter.resolve("notebook", &obs) else {
            panic!("expected read display for notebook");
        };
        assert_eq!(
            notebook,
            vec!["=== NOTEBOOK ===", "No study insights logged yet."]
        );

        // 4. history
        let Resolution::Display(history) = adapter.resolve("history", &obs) else {
            panic!("expected read display for history");
        };
        assert!(!history.is_empty());

        // 5. inspect rye / examine lot-1
        let Resolution::Display(insp) = adapter.resolve("examine lot-1", &obs) else {
            panic!("expected read display for inspect record");
        };
        assert_eq!(insp[0], "LOT-1 — Rye Germination");
        assert!(insp.iter().any(|l| l.starts_with("LOT-1")));
        assert!(!insp.iter().any(|l| l.starts_with("LOT-2")));

        // 6. help (inline lists + section label mapping, zero raw entity IDs)
        let Resolution::Display(help) = adapter.resolve("help", &obs) else {
            panic!("expected read display for help");
        };
        assert_eq!(help[0], "Help");
        assert!(help.iter().any(|l| l.starts_with("Exits: ")));
        assert!(help.iter().any(|l| l.starts_with("Visible here: ")));
        assert!(help.iter().any(|l| l.starts_with("Present: ")));
        assert_eq!(help.last().unwrap(), "Commands: look | help");
        assert!(!help.iter().any(|l| l.contains("keeper_seal")));

        // Run through text::play loop and confirm zero step, RNG, or state mutation.
        let mut input = Cursor::new(b"ledger\ndiff\nnotebook\nhelp\nq\n".as_slice());
        let mut out = Vec::new();
        let code = play(&mut input, &mut out, &mut session, &adapter).unwrap();
        assert_eq!(code, std::process::ExitCode::SUCCESS);
        assert_eq!(session.export_snapshot_json().unwrap(), before_snap);
        assert_eq!(session.inspect_debug(), before_debug);
    }

    #[test]
    fn scribe_declared_order_and_section_separators_are_presentation_only_synthetic() {
        let raw = include_bytes!("../../../../fixtures/synthetic/seed_vault/world.json");
        let read = |extra: serde_json::Value| {
            let mut route = json!({
                "template": "help", "view": "help", "section_titles": ["Exits"],
                "inline_lists": true, "show_view_title": false
            });
            for (k, v) in extra.as_object().unwrap() {
                route[k] = v.clone();
            }
            Adapter::compile(
                raw,
                &serde_json::to_vec(&json!({
                    "schema_version": "thinkbrain-text-exp-1",
                    "world_id": "seed_vault",
                    "lexicon": [], "patterns": [], "reads": [route]
                }))
                .unwrap(),
            )
        };
        let session = Session::new(compile_world_bytes(raw).unwrap(), 101);
        let obs = session.observe().unwrap();
        let show = |extra| match read(extra).unwrap().resolve("help", &obs) {
            Resolution::Display(lines) => lines,
            other => panic!("expected display: {other:?}"),
        };
        // Core keeps ID order; declared order and the per-section separator are opt-in.
        assert_eq!(show(json!({})), ["Exits: east, north, south, west"]);
        assert_eq!(
            show(json!({"declared_order": true, "section_separators": {"Exits": "; "}})),
            ["Exits: north; west; east; south"]
        );
        assert_eq!(
            show(json!({"list_separator": " / ", "section_separators": {"Other": "; "}})),
            ["Exits: east / north / south / west"]
        );
        // Bounded like every other Scribe option.
        assert!(read(json!({"section_separators": {"Exits": "x".repeat(17)}})).is_err());
        let many: serde_json::Map<String, serde_json::Value> =
            (0..33).map(|i| (format!("s{i}"), json!(", "))).collect();
        assert!(read(json!({"section_separators": many})).is_err());
        assert!(read(json!({"declared_order": "yes"})).is_err());
    }
}
