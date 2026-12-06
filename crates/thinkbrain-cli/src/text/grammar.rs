//! Bounded creator-side compositional grammar. No Core or debug-state dependency.
use super::{MAX_REFERENCES, Resolution, normalise};
use serde::Deserialize;
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use thinkbrain_core::Event;

// Count pattern trials, token comparisons, visible lookup candidates and bindings.
// Token length and string comparisons are additionally bounded by MAX_INPUT_BYTES.
// Exhaustion refuses the entire command rather than selecting a partial result.
const MAX_MATCH_WORK: usize = 16_384;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct NounSource {
    phrase: String,
    entity: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct PatternSource {
    template: String,
    action_id: String,
    #[serde(default)]
    requires_visible: Vec<String>,
}

struct Slot {
    name: String,
    kind: String,
}

struct Pattern {
    action_id: String,
    slots: Vec<Slot>,
    // Literal token segments before, between and after slots.
    literals: Vec<Vec<String>>,
    required: BTreeSet<String>,
}

pub(super) struct Grammar {
    // Normalized noun -> entity ID -> validated kind.
    nouns: BTreeMap<String, BTreeMap<String, String>>,
    // Index by the first literal token, never enumerate global patterns at runtime.
    patterns: BTreeMap<String, Vec<Pattern>>,
}

fn charge(work: &mut usize, amount: usize) -> Result<(), ()> {
    *work = work.checked_add(amount).ok_or(())?;
    if *work > MAX_MATCH_WORK {
        return Err(());
    }
    Ok(())
}

fn same_tokens(words: &[&str], literal: &[String]) -> bool {
    words.len() == literal.len() && words.iter().zip(literal).all(|(a, b)| *a == b.as_str())
}

fn token_slice_matches(words: &[&str], start: usize, literal: &[String]) -> bool {
    words
        .get(start..start + literal.len())
        .is_some_and(|slice| same_tokens(slice, literal))
}

impl Grammar {
    pub(super) fn compile(
        world: &Value,
        nouns: Vec<NounSource>,
        patterns: Vec<PatternSource>,
    ) -> Result<Self, String> {
        let kinds: BTreeMap<&str, &str> = world["entities"]
            .as_array()
            .ok_or("missing world entities")?
            .iter()
            .filter_map(|e| Some((e["id"].as_str()?, e["kind"].as_str()?)))
            .collect();
        let actions: BTreeMap<&str, &Value> = world["actions"]
            .as_array()
            .ok_or("missing world actions")?
            .iter()
            .filter_map(|a| Some((a["id"].as_str()?, a)))
            .collect();
        let mut compiled = Self {
            nouns: BTreeMap::new(),
            patterns: BTreeMap::new(),
        };
        for noun in nouns {
            let phrase = normalise(&noun.phrase)
                .filter(|p| !p.contains(['{', '}']))
                .ok_or("invalid noun phrase")?;
            let kind = kinds
                .get(noun.entity.as_str())
                .ok_or("noun references unknown entity")?;
            compiled
                .nouns
                .entry(phrase)
                .or_default()
                .insert(noun.entity, (*kind).to_owned());
        }
        for source in patterns {
            let action = actions
                .get(source.action_id.as_str())
                .ok_or("pattern references unknown action")?;
            let params = action
                .get("params")
                .and_then(Value::as_object)
                .ok_or("pattern action has no parameter map")?;
            let template = normalise(&source.template).ok_or("invalid pattern template")?;
            let mut literals: Vec<Vec<String>> = vec![Vec::new()];
            let mut slots = Vec::new();
            let mut seen = BTreeSet::new();
            for word in template.split_whitespace() {
                if let Some(name) = word.strip_prefix('{').and_then(|s| s.strip_suffix('}')) {
                    if slots.len() == 2 || !seen.insert(name) {
                        return Err("pattern must use one or two distinct slots".to_owned());
                    }
                    let definition = params.get(name).ok_or("unknown pattern slot")?;
                    let kind = definition
                        .as_str()
                        .or_else(|| definition.get("kind").and_then(Value::as_str))
                        .ok_or("invalid pattern slot kind")?;
                    slots.push(Slot {
                        name: name.to_owned(),
                        kind: kind.to_owned(),
                    });
                    literals.push(Vec::new());
                } else {
                    if word.contains(['{', '}']) {
                        return Err("slots must be whole tokens".to_owned());
                    }
                    literals.last_mut().unwrap().push(word.to_owned());
                }
            }
            if slots.is_empty() || slots.len() != params.len() || literals[0].is_empty() {
                return Err("pattern must begin with a literal and bind all parameters".to_owned());
            }
            let first = &literals[0][0];
            if first == "q" || first == "quit" || first.bytes().all(|b| b.is_ascii_digit()) {
                return Err("reserved pattern prefix".to_owned());
            }
            let required: BTreeSet<String> = source.requires_visible.into_iter().collect();
            if required.len() + slots.len() > MAX_REFERENCES
                || required.iter().any(|id| !kinds.contains_key(id.as_str()))
            {
                return Err("invalid pattern visibility references".to_owned());
            }
            compiled
                .patterns
                .entry(first.clone())
                .or_default()
                .push(Pattern {
                    action_id: source.action_id,
                    slots,
                    literals,
                    required,
                });
        }
        Ok(compiled)
    }

    // Only observation-visible IDs participate, even in work accounting. Hidden
    // dictionary entries cannot create ambiguity or exhaust a candidate budget.
    fn candidates<'a>(
        &'a self,
        words: &[&str],
        kind: &str,
        visible: &BTreeSet<&str>,
        work: &mut usize,
    ) -> Result<Vec<&'a str>, ()> {
        charge(work, visible.len() + 1)?;
        let phrase = words.join(" ");
        let Some(entries) = self.nouns.get(&phrase) else {
            return Ok(Vec::new());
        };
        Ok(visible
            .iter()
            .filter_map(|id| entries.get_key_value(*id))
            .filter(|(_, k)| k.as_str() == kind)
            .map(|(id, _)| id.as_str())
            .collect())
    }

    // Return true once two distinct visible events have been found.
    fn add(
        found: &mut Option<Event>,
        action_id: &str,
        bindings: BTreeMap<String, String>,
        work: &mut usize,
    ) -> Result<bool, ()> {
        charge(work, 1)?;
        let candidate = Event::PlayerAction {
            action_id: action_id.to_owned(),
            bindings,
        };
        match found {
            Some(previous) => Ok(previous != &candidate),
            None => {
                *found = Some(candidate);
                Ok(false)
            }
        }
    }

    fn match_pattern(
        &self,
        pattern: &Pattern,
        words: &[&str],
        visible: &BTreeSet<&str>,
        found: &mut Option<Event>,
        work: &mut usize,
    ) -> Result<bool, ()> {
        charge(work, 1 + words.len())?;
        let prefix = &pattern.literals[0];
        let suffix = pattern.literals.last().unwrap();
        let Some(end) = words.len().checked_sub(suffix.len()) else {
            return Ok(false);
        };
        if end <= prefix.len()
            || !token_slice_matches(words, 0, prefix)
            || !token_slice_matches(words, end, suffix)
            || !pattern
                .required
                .iter()
                .all(|id| visible.contains(id.as_str()))
        {
            return Ok(false);
        }
        let middle = &words[prefix.len()..end];
        let first = &pattern.slots[0];
        if pattern.slots.len() == 1 {
            for id in self.candidates(middle, &first.kind, visible, work)? {
                if Self::add(
                    found,
                    &pattern.action_id,
                    [(first.name.clone(), id.to_owned())].into_iter().collect(),
                    work,
                )? {
                    return Ok(true);
                }
            }
            return Ok(false);
        }
        let second = &pattern.slots[1];
        let between = &pattern.literals[1];
        // Enumerate token boundaries, not a precompiled Cartesian product of nouns.
        // Adjacent slots are allowed; all possible splits compete for uniqueness.
        for split in 1..middle.len() {
            charge(work, 1 + between.len())?;
            let next = split + between.len();
            if next >= middle.len() || !token_slice_matches(middle, split, between) {
                continue;
            }
            let left = self.candidates(&middle[..split], &first.kind, visible, work)?;
            if left.is_empty() {
                continue;
            }
            let right = self.candidates(&middle[next..], &second.kind, visible, work)?;
            for a in &left {
                for b in &right {
                    if Self::add(
                        found,
                        &pattern.action_id,
                        [
                            (first.name.clone(), (*a).to_owned()),
                            (second.name.clone(), (*b).to_owned()),
                        ]
                        .into_iter()
                        .collect(),
                        work,
                    )? {
                        return Ok(true);
                    }
                }
            }
        }
        Ok(false)
    }

    pub(super) fn resolve(
        &self,
        phrase: &str,
        visible: &BTreeSet<&str>,
        mut found: Option<Event>,
    ) -> Resolution {
        let words: Vec<&str> = phrase.split_whitespace().collect();
        let mut work = 0;
        if let Some(patterns) = words.first().and_then(|w| self.patterns.get(*w)) {
            for pattern in patterns {
                match self.match_pattern(pattern, &words, visible, &mut found, &mut work) {
                    Ok(true) => return Resolution::Ambiguous,
                    Ok(false) => {}
                    Err(()) => return Resolution::Unknown,
                }
            }
        }
        found.map_or(Resolution::Unknown, Resolution::Event)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::text::Adapter;
    use serde_json::json;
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
        serde_json::to_vec(&world).unwrap()
    }

    fn sidecar() -> Value {
        let mut nouns: Vec<Value> = (0..40)
            .map(|n| json!({"phrase": format!("document {n}"), "entity": format!("doc_{n:02}")}))
            .collect();
        nouns.extend([
            json!({"phrase": "bartender", "entity": "bartender"}),
            json!({"phrase": "wall", "entity": "wall"}),
            json!({"phrase": "bartender", "entity": "hidden_item"}),
            json!({"phrase": "secret", "entity": "hidden_item"}),
        ]);
        json!({
            "schema_version": "thinkbrain-text-exp-1",
            "world_id": "curiosity_workshop",
            "lexicon": nouns,
            "patterns": [
                {"template": "compare {a} with {b}", "action_id": "compare"},
                {"template": "xref {a} {b}", "action_id": "compare"},
                {"template": "drink {target}", "action_id": "drink_bartender"}
            ],
            "routes": [{"phrase": "drink bartender", "action_id": "drink_bartender",
                        "bindings": {"target": "bartender"}}]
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
        assert_eq!(adapter.resolve("drink secret", &obs), Resolution::Unknown);
        assert!(matches!(
            adapter.resolve("drink bartender", &obs),
            Resolution::Event(Event::PlayerAction { action_id, bindings })
                if action_id == "drink_bartender" && bindings["target"] == "bartender"
        ));
        source["lexicon"]
            .as_array_mut()
            .unwrap()
            .push(json!({"phrase": "bartender", "entity": "wall"}));
        let adapter = compile(&raw, &source);
        assert_eq!(
            adapter.resolve("drink bartender", &obs),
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
            json!({"template": "drink {target}", "action_id": "drink_bartender"});
            1_000
        ]);
        let adapter = compile(&raw, &source);
        assert_eq!(
            adapter.resolve("drink bartender", &obs),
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
            "template": "sip {target}", "action_id": "drink_bartender",
            "requires_visible": ["wall"]
        }]);
        assert!(matches!(
            compile(&raw, &source).resolve("sip bartender", &obs),
            Resolution::Event(_)
        ));
        source["patterns"][0]["requires_visible"] = json!(["hidden_item"]);
        assert_eq!(
            compile(&raw, &source).resolve("sip bartender", &obs),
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
        source["routes"][0]["action_id"] = json!("torch_bartender");
        assert_eq!(
            compile(&raw, &source).resolve("drink bartender", &obs),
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
            "template": "drink {target} slowly", "action_id": "drink_bartender"
        }]);
        source["lexicon"].as_array_mut().unwrap().extend([
            json!({"phrase": "bartender", "entity": "marker"}),
            json!({"phrase": "marker", "entity": "marker"}),
        ]);
        let adapter = compile(&raw, &source);
        assert!(matches!(
            adapter.resolve("drink bartender slowly", &obs),
            Resolution::Event(Event::PlayerAction { bindings, .. })
                if bindings["target"] == "bartender"
        ));
        assert_eq!(
            adapter.resolve("drink marker slowly", &obs),
            Resolution::Unknown
        );
        assert_eq!(
            adapter.resolve("drink bartender quickly", &obs),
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
            compile(&raw, &source).resolve("drink bartender", &obs),
            Resolution::Event(_)
        ));
        for field in ["lexicon", "patterns"] {
            source[field] = json!([]);
            assert!(Adapter::compile(&raw, &serde_json::to_vec(&source).unwrap()).is_err());
            source.as_object_mut().unwrap().remove(field);
        }
        let mut source = sidecar();
        source["world_id"] = json!("different_world");
        assert!(Adapter::compile(&raw, &serde_json::to_vec(&source).unwrap()).is_err());
    }

    #[test]
    fn errata_factored_grammar_preserves_observed_resolution() {
        let raw = include_bytes!("../../../../fixtures/errata/world.json");
        let aliases = include_bytes!("../../../../fixtures/errata/aliases.json");
        let grammar = include_bytes!("../../../../fixtures/errata/grammar.json");
        let exact = Adapter::compile(raw, aliases).unwrap();
        let factored = Adapter::compile(raw, grammar).unwrap();
        let source: Value = serde_json::from_slice(aliases).unwrap();
        let phrases: BTreeSet<&str> = source["routes"]
            .as_array()
            .unwrap()
            .iter()
            .map(|r| r["phrase"].as_str().unwrap())
            .collect();
        let oracle: Value =
            serde_json::from_slice(include_bytes!("../../../../fixtures/errata/oracle.json"))
                .unwrap();
        let world = compile_world_bytes(raw).unwrap();
        let mut checkpoints = 0;
        for walk in oracle["walkthroughs"].as_array().unwrap() {
            let mut session = Session::new(world.clone(), walk["seed"].as_u64().unwrap());
            for row in walk["steps"].as_array().unwrap() {
                let before = session.export_snapshot_json().unwrap();
                let obs = session.observe().unwrap();
                for phrase in &phrases {
                    assert_eq!(
                        exact.resolve(phrase, &obs),
                        factored.resolve(phrase, &obs),
                        "{} checkpoint {checkpoints}: {phrase}",
                        walk["name"]
                    );
                }
                assert_eq!(session.export_snapshot_json().unwrap(), before);
                if let Some(id) = row["event"]["action_id"].as_str() {
                    let event = Event::PlayerAction {
                        action_id: id.to_owned(),
                        bindings: serde_json::from_value(row["event"]["bindings"].clone())
                            .unwrap(),
                    };
                    assert!(matches!(
                        session.step(event),
                        StepOutcome::Committed { .. } | StepOutcome::Refused(_)
                    ));
                }
                checkpoints += 1;
            }
        }
        assert_eq!(checkpoints, 124);
    }
}
