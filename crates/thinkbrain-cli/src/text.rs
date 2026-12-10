//! Optional creator-side text adapter. Exact phrases and bounded compositional grammar.
//! The player-facing resolver sees observations, never debug state.

use crate::presentation;
use serde::Deserialize;
use std::collections::{BTreeMap, BTreeSet};
use std::io::{self, BufRead, Read, Write};
use std::process::ExitCode;
use thinkbrain_core::{
    AdmissionLimits, Event, Observation, ObservedSection, Session, parse_strict_json,
};

mod grammar;

// Experimental creator-side admission bounds; not a qualified Reader policy.
const MAX_ALIAS_BYTES: usize = 512 * 1024;
const MAX_ALIAS_NODES: usize = 65_536;
const MAX_ROUTES: usize = 1024;
const MAX_INPUT_BYTES: usize = 256;
const MAX_REFERENCES: usize = 16;
// Preserve the former worst-case exact-phrase lookup work independently of total routes.
const MAX_ROUTES_PER_PHRASE: usize = MAX_ROUTES;

#[derive(Clone, Copy)]
pub(crate) struct AliasLimits {
    pub(crate) max_bytes: usize,
    max_nodes: usize,
    max_routes: usize,
}

impl AliasLimits {
    fn conservative() -> Self {
        Self {
            max_bytes: MAX_ALIAS_BYTES,
            max_nodes: MAX_ALIAS_NODES,
            max_routes: MAX_ROUTES,
        }
    }

    pub(crate) fn for_admission(admission: AdmissionLimits) -> Self {
        if admission == AdmissionLimits::workshop_open_horizon() {
            Self {
                max_bytes: 4 * 1024 * 1024,
                max_nodes: 524_288,
                max_routes: 8_192,
            }
        } else if admission == AdmissionLimits::expanded() {
            Self {
                max_bytes: 1024 * 1024,
                max_nodes: 131_072,
                max_routes: 4_096,
            }
        } else {
            Self::conservative()
        }
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct AliasFile {
    schema_version: String,
    world_id: String,
    routes: Vec<RouteSource>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RouteSource {
    phrase: String,
    action_id: String,
    #[serde(default)]
    bindings: BTreeMap<String, String>,
    #[serde(default)]
    requires_visible: Vec<String>,
}

#[derive(Deserialize)]
struct CoreWorldDecl {
    world_id: String,
    entities: Vec<CoreEntityDecl>,
    actions: Vec<CoreActionDecl>,
}

#[derive(Deserialize)]
struct CoreEntityDecl {
    id: String,
    kind: String,
}

#[derive(Deserialize)]
struct CoreActionDecl {
    id: String,
    #[serde(default)]
    params: BTreeMap<String, CoreParamDecl>,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum CoreParamDecl {
    Kind(String),
    Scoped { kind: String },
}

impl CoreParamDecl {
    fn kind(&self) -> &str {
        match self {
            Self::Kind(k) | Self::Scoped { kind: k } => k.as_str(),
        }
    }
}

pub(super) struct WorldDecl {
    pub(super) world_id: String,
    pub(super) entity_kinds: BTreeMap<String, String>,
    pub(super) action_params: BTreeMap<String, BTreeMap<String, String>>,
}

impl WorldDecl {
    fn parse(core: &[u8]) -> Result<Self, String> {
        let decl: CoreWorldDecl = serde_json::from_slice(core).map_err(|e| e.to_string())?;
        let entity_kinds = decl
            .entities
            .into_iter()
            .map(|entity| (entity.id, entity.kind))
            .collect();
        let action_params = decl
            .actions
            .into_iter()
            .map(|action| {
                let params = action
                    .params
                    .into_iter()
                    .map(|(name, def)| (name, def.kind().to_owned()))
                    .collect();
                (action.id, params)
            })
            .collect();
        Ok(Self {
            world_id: decl.world_id,
            entity_kinds,
            action_params,
        })
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct GrammarFile {
    schema_version: String,
    world_id: String,
    #[serde(default)]
    routes: Vec<RouteSource>,
    #[serde(default)]
    phrases: BTreeMap<String, Vec<String>>,
    lexicon: Vec<grammar::NounSource>,
    patterns: Vec<grammar::PatternSource>,
}

struct Route {
    event: Event,
    required: BTreeSet<String>,
}

pub(crate) struct Adapter {
    world_id: String,
    routes: BTreeMap<String, Vec<Route>>,
    grammar: Option<grammar::Grammar>,
}

#[derive(Debug, PartialEq, Eq)]
enum Resolution {
    Unknown,
    Ambiguous,
    Event(Event),
}

fn normalise(text: &str) -> Option<String> {
    if text.len() > MAX_INPUT_BYTES || text.chars().any(|c| c.is_control() && c != '\t') {
        return None;
    }
    let result = text
        .split_whitespace()
        .map(str::to_lowercase)
        .collect::<Vec<_>>()
        .join(" ");
    if result.is_empty() || result.len() > MAX_INPUT_BYTES {
        None
    } else {
        Some(result)
    }
}

impl Adapter {
    // Called only with already compiled, strictly validated Core JSON.
    // Raw declarations are used for creator validation, not runtime resolution.
    #[cfg(test)]
    pub(crate) fn compile(core: &[u8], aliases: &[u8]) -> Result<Self, String> {
        // Keep existing legacy-boundary and grammar tests explicit.
        Self::compile_with_limits(core, aliases, AliasLimits::conservative())
    }

    pub(crate) fn compile_with_limits(
        core: &[u8],
        aliases: &[u8],
        limits: AliasLimits,
    ) -> Result<Self, String> {
        let parsed = parse_strict_json(aliases, limits.max_bytes, 12, limits.max_nodes)
            .map_err(|e| e.to_string())?;
        let compositional = parsed
            .as_obj()
            .and_then(|obj| obj.get("schema_version"))
            .and_then(|value| value.as_str())
            == Some("thinkbrain-text-exp-1");
        drop(parsed);
        let world = WorldDecl::parse(core)?;
        let (world_id, source_routes, grammar_source) = if compositional {
            let source: GrammarFile = serde_json::from_slice(aliases).map_err(|e| e.to_string())?;
            if source.schema_version != "thinkbrain-text-exp-1" {
                return Err("invalid alias schema".to_owned());
            }
            (
                source.world_id,
                source.routes,
                Some((source.phrases, source.lexicon, source.patterns)),
            )
        } else {
            let source: AliasFile = serde_json::from_slice(aliases).map_err(|e| e.to_string())?;
            if source.schema_version != "thinkbrain-text-exp-0" {
                return Err("invalid alias schema".to_owned());
            }
            (source.world_id, source.routes, None)
        };
        if world.world_id != world_id || source_routes.len() > limits.max_routes {
            return Err("invalid alias schema, world identity or route count".to_owned());
        }
        let grammar = grammar_source
            .map(|(phrases, lexicon, patterns)| {
                grammar::Grammar::compile(&world, phrases, lexicon, patterns)
            })
            .transpose()?;

        let mut routes: BTreeMap<String, Vec<Route>> = BTreeMap::new();
        for route in source_routes {
            let phrase = normalise(&route.phrase)
                .filter(|p| p != "q" && p != "quit" && !p.bytes().all(|b| b.is_ascii_digit()))
                .ok_or_else(|| "invalid or reserved alias phrase".to_owned())?;
            let params = world
                .action_params
                .get(route.action_id.as_str())
                .ok_or_else(|| "alias references an unknown action".to_owned())?;
            if route.bindings.len() > MAX_REFERENCES
                || route.requires_visible.len() > MAX_REFERENCES
                || route.bindings.len() != params.len()
            {
                return Err("alias binding count mismatch or limit".to_owned());
            }
            let mut required = BTreeSet::new();
            for (param, entity) in &route.bindings {
                let expected = params
                    .get(param)
                    .ok_or_else(|| "unknown alias parameter".to_owned())?;
                if world.entity_kinds.get(entity.as_str()) != Some(expected) {
                    return Err("alias binding kind mismatch".to_owned());
                }
                required.insert(entity.clone());
            }
            for entity in route.requires_visible {
                if !world.entity_kinds.contains_key(entity.as_str()) {
                    return Err("alias visibility reference is unknown".to_owned());
                }
                required.insert(entity);
            }
            if required.len() > MAX_REFERENCES {
                return Err("alias visibility reference limit exceeded".to_owned());
            }
            let bucket = routes.entry(phrase).or_default();
            if bucket.len() >= MAX_ROUTES_PER_PHRASE {
                return Err("alias per-phrase route limit exceeded".to_owned());
            }
            bucket.push(Route {
                event: Event::PlayerAction {
                    action_id: route.action_id,
                    bindings: route.bindings,
                },
                required,
            });
        }
        Ok(Self {
            world_id,
            routes,
            grammar,
        })
    }

    fn resolve(&self, input: &str, observation: &Observation) -> Resolution {
        if observation.ended.is_some() || observation.world_id != self.world_id {
            return Resolution::Unknown;
        }
        let Some(phrase) = normalise(input) else {
            return Resolution::Unknown;
        };
        let routes = self.routes.get(&phrase).map_or(&[][..], Vec::as_slice);
        let mut visible = BTreeSet::new();
        for affordance in &observation.affordances {
            visible.extend(affordance.bindings.values().map(String::as_str));
        }
        for view in &observation.views {
            for section in &view.sections {
                if let ObservedSection::EntityList { items, .. } = section {
                    visible.extend(items.iter().map(|item| item.entity_id.as_str()));
                }
            }
        }
        let mut found: Option<&Event> = None;
        for route in routes {
            if !route
                .required
                .iter()
                .all(|id| visible.contains(id.as_str()))
            {
                continue;
            }
            if let Some(previous) = found {
                if previous != &route.event {
                    return Resolution::Ambiguous;
                }
            } else {
                found = Some(&route.event);
            }
        }
        if let Some(grammar) = &self.grammar {
            grammar.resolve(&phrase, &visible, found.cloned())
        } else {
            found.map_or(Resolution::Unknown, |event| {
                Resolution::Event(event.clone())
            })
        }
    }
}

pub(crate) fn play(
    input: &mut impl BufRead,
    out: &mut impl Write,
    session: &mut Session,
    adapter: &Adapter,
) -> io::Result<ExitCode> {
    loop {
        let Ok(obs) = session.observe() else {
            writeln!(out, "Observation could not be displayed.")?;
            return Ok(ExitCode::FAILURE);
        };
        presentation::observation(out, &obs)?;
        if obs.ended.is_some() {
            return Ok(ExitCode::SUCCESS);
        }
        loop {
            write!(out, "Type a command, an advertised number, or q: ")?;
            out.flush()?;
            // Bound allocation before reading. End this playtest on an oversized
            // line, rather than treating its unread suffix as a second command.
            let mut bytes = Vec::new();
            if (&mut *input)
                .take((MAX_INPUT_BYTES + 2) as u64)
                .read_until(b'\n', &mut bytes)?
                == 0
            {
                writeln!(out, "\nEnd of input.")?;
                return Ok(ExitCode::SUCCESS);
            }
            if bytes.last() == Some(&b'\n') {
                bytes.pop();
                if bytes.last() == Some(&b'\r') {
                    bytes.pop();
                }
            }
            if bytes.len() > MAX_INPUT_BYTES {
                writeln!(out, "Command too long. Leaving the playtest.")?;
                return Ok(ExitCode::FAILURE);
            }
            let Ok(line) = std::str::from_utf8(&bytes) else {
                writeln!(out, "Command not understood.")?;
                continue;
            };
            let choice = line.trim();
            if choice.eq_ignore_ascii_case("q") || choice.eq_ignore_ascii_case("quit") {
                writeln!(out, "Leaving the adventure.")?;
                return Ok(ExitCode::SUCCESS);
            }
            let resolved = if let Ok(number) = choice.parse::<usize>() {
                number
                    .checked_sub(1)
                    .and_then(|index| obs.affordances.get(index))
                    .map_or(Resolution::Unknown, |affordance| {
                        Resolution::Event(Event::PlayerAction {
                            action_id: affordance.action_id.clone(),
                            bindings: affordance.bindings.clone(),
                        })
                    })
            } else {
                adapter.resolve(line, &obs)
            };
            match resolved {
                Resolution::Unknown => writeln!(out, "Command not understood.")?,
                Resolution::Ambiguous => writeln!(out, "Be more specific.")?,
                Resolution::Event(event) => {
                    presentation::outcome(out, &session.step(event))?;
                    break;
                }
            }
        }
    }
}

#[cfg(test)]
mod capacity_tests {
    use super::*;
    use serde_json::{Value, json};

    fn fixture_core() -> Vec<u8> {
        crate::author::emit_core(
            include_bytes!("../../../fixtures/authoring/curiosity_workshop.json"),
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
                    &format!("sample bartender {i}"),
                    "drink_bartender",
                    "bartender",
                )
            })
            .collect()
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
                adapter.resolve(&format!("sample bartender {index}"), &observation),
                Resolution::Event(Event::PlayerAction {
                    action_id: "drink_bartender".to_owned(),
                    bindings: [("target".to_owned(), "bartender".to_owned())]
                        .into_iter()
                        .collect(),
                })
            );
        }
        assert_eq!(
            adapter.resolve(&format!("sample bartender {MAX_ROUTES}"), &observation),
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
        let mut routes = vec![route("dense", "drink_bartender", "bartender"); MAX_ROUTES - 1];
        routes.push(route("dense", "look_hidden", "hidden_item"));
        let adapter = Adapter::compile(&core, &sidecar(routes.clone())).unwrap();
        assert!(matches!(
            adapter.resolve("dense", &observation),
            Resolution::Event(Event::PlayerAction { action_id, .. }) if action_id == "drink_bartender"
        ));
        routes[MAX_ROUTES - 1] = route("dense", "lick_wall", "wall");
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
    fn selected_expanded_and_horizon_route_limits_are_bounded() {
        let core = fixture_core();
        let conservative = AliasLimits::for_admission(AdmissionLimits::conservative());
        assert_eq!(conservative.max_bytes, MAX_ALIAS_BYTES);
        assert_eq!(conservative.max_nodes, MAX_ALIAS_NODES);
        assert_eq!(conservative.max_routes, MAX_ROUTES);

        let conservative_world = thinkbrain_core::compile_world_bytes(&core).unwrap();
        let expanded_world = thinkbrain_core::compile_world_bytes_with_limits(
            &core,
            thinkbrain_core::Limits::expanded(),
        )
        .unwrap();
        assert_eq!(
            conservative_world.world_digest(),
            expanded_world.world_digest()
        );
        assert_eq!(
            conservative_world.execution_profile_id(),
            expanded_world.execution_profile_id()
        );

        for (admission, count, expected_bytes, expected_nodes) in [
            (AdmissionLimits::expanded(), 4_096, 1024 * 1024, 131_072),
            (
                AdmissionLimits::workshop_open_horizon(),
                8_192,
                4 * 1024 * 1024,
                524_288,
            ),
        ] {
            let limits = AliasLimits::for_admission(admission);
            assert_eq!(limits.max_routes, count);
            assert_eq!(limits.max_bytes, expected_bytes);
            assert_eq!(limits.max_nodes, expected_nodes);
            let bytes = sidecar(ordinary_routes(count));
            assert!(bytes.len() <= limits.max_bytes);
            let adapter = Adapter::compile_with_limits(&core, &bytes, limits).unwrap();
            let session = Session::new(expanded_world.clone(), 42);
            let obs = session.observe().unwrap();
            for index in [0, count / 2, count - 1] {
                assert_eq!(
                    adapter.resolve(&format!("sample bartender {index}"), &obs),
                    Resolution::Event(Event::PlayerAction {
                        action_id: "drink_bartender".to_owned(),
                        bindings: [("target".to_owned(), "bartender".to_owned())]
                            .into_iter()
                            .collect(),
                    })
                );
            }
            assert_eq!(
                adapter.resolve(&format!("sample bartender {count}"), &obs),
                Resolution::Unknown
            );
            // Conservative default still refuses expanded route counts.
            assert!(Adapter::compile(&core, &bytes).is_err());
            assert!(
                Adapter::compile_with_limits(&core, &sidecar(ordinary_routes(count + 1)), limits)
                    .err()
                    .unwrap()
                    .contains("route count")
            );
            let flood = sidecar(vec![
                route("dense", "drink_bartender", "bartender");
                MAX_ROUTES_PER_PHRASE + 1
            ]);
            assert!(
                Adapter::compile_with_limits(&core, &flood, limits)
                    .err()
                    .unwrap()
                    .contains("per-phrase")
            );
            let mut padded = sidecar(ordinary_routes(1));
            padded.resize(limits.max_bytes, b' ');
            assert!(Adapter::compile_with_limits(&core, &padded, limits).is_ok());
            padded.push(b' ');
            assert!(
                Adapter::compile_with_limits(&core, &padded, limits)
                    .err()
                    .unwrap()
                    .contains("JSON payload size")
            );
            let over_nodes = serde_json::to_vec(&json!({
                "schema_version": "thinkbrain-text-exp-0",
                "world_id": "curiosity_workshop",
                "routes": [],
                "invalid": vec![0; limits.max_nodes + 1]
            }))
            .unwrap();
            assert!(over_nodes.len() <= limits.max_bytes);
            assert!(
                Adapter::compile_with_limits(&core, &over_nodes, limits)
                    .err()
                    .unwrap()
                    .contains("JSON node count")
            );
        }

        // Compositional exp-1 sidecars obey the same expanded exact-route ceiling.
        let expanded_limits = AliasLimits::for_admission(AdmissionLimits::expanded());
        let grammar_at_cap = serde_json::to_vec(&json!({
            "schema_version": "thinkbrain-text-exp-1",
            "world_id": "curiosity_workshop",
            "lexicon": [{"phrase": "bartender", "entity": "bartender"}],
            "patterns": [{"template": "sip {target}", "action_id": "drink_bartender"}],
            "routes": ordinary_routes(4_096)
        }))
        .unwrap();
        assert!(Adapter::compile_with_limits(&core, &grammar_at_cap, expanded_limits).is_ok());
        assert!(Adapter::compile(&core, &grammar_at_cap).is_err());
        let grammar_over_cap = serde_json::to_vec(&json!({
            "schema_version": "thinkbrain-text-exp-1",
            "world_id": "curiosity_workshop",
            "lexicon": [{"phrase": "bartender", "entity": "bartender"}],
            "patterns": [{"template": "sip {target}", "action_id": "drink_bartender"}],
            "routes": ordinary_routes(4_097)
        }))
        .unwrap();
        assert!(
            Adapter::compile_with_limits(&core, &grammar_over_cap, expanded_limits)
                .err()
                .unwrap()
                .contains("route count")
        );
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
