//! Optional creator-side text adapter. Exact phrases and bounded compositional grammar.
//! The player-facing resolver sees observations, never debug state.

use crate::presentation;
use serde::Deserialize;
use std::collections::{BTreeMap, BTreeSet};
use std::io::{self, BufRead, Read, Write};
use std::process::ExitCode;
use thinkbrain_core::{Event, Observation, ObservedSection, Session, parse_strict_json};

mod grammar;
mod interpreter;
mod scribe;

#[cfg(test)]
mod errata_t3_tests;
#[cfg(test)]
mod errata_t4_tests;
#[cfg(test)]
mod errata_t5_tests;

// Experimental creator-side admission bounds; not a qualified Reader policy.
pub(crate) const MAX_ALIAS_BYTES: usize = 512 * 1024;
const MAX_ALIAS_NODES: usize = 65_536;
const MAX_ROUTES: usize = 1024;
const MAX_INPUT_BYTES: usize = 256;
const MAX_REFERENCES: usize = 16;
const MAX_ROUTES_PER_PHRASE: usize = MAX_ROUTES;

#[derive(Deserialize)]
struct CoreWorldDecl {
    world_id: String,
    entities: Vec<CoreEntityDecl>,
    actions: Vec<CoreActionDecl>,
    #[serde(default)]
    views: Vec<CoreViewDecl>,
    #[serde(default)]
    endings: Vec<CoreEndingDecl>,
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
struct CoreViewDecl {
    id: String,
}

#[derive(Deserialize)]
struct CoreEndingDecl {
    id: String,
    #[serde(default)]
    text: String,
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
    pub(super) view_ids: BTreeSet<String>,
    pub(super) ending_texts: BTreeMap<String, String>,
    /// Position of each entity in the world's `entities` declaration, for presentation order.
    pub(super) entity_order: BTreeMap<String, usize>,
}

impl WorldDecl {
    fn parse(core: &[u8]) -> Result<Self, String> {
        let decl: CoreWorldDecl = serde_json::from_slice(core).map_err(|e| e.to_string())?;
        let entity_order = decl
            .entities
            .iter()
            .enumerate()
            .map(|(i, entity)| (entity.id.clone(), i))
            .collect();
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
        let view_ids = decl.views.into_iter().map(|v| v.id).collect();
        let ending_texts = decl.endings.into_iter().map(|e| (e.id, e.text)).collect();
        Ok(Self {
            world_id: decl.world_id,
            entity_kinds,
            action_params,
            view_ids,
            ending_texts,
            entity_order,
        })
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
#[serde(deny_unknown_fields)]
struct GrammarFile {
    schema_version: String,
    world_id: String,
    #[serde(default)]
    routes: Vec<RouteSource>,
    #[serde(default)]
    phrases: BTreeMap<String, Vec<String>>,
    #[serde(default)]
    lexicon: Vec<grammar::NounSource>,
    #[serde(default)]
    patterns: Vec<grammar::PatternSource>,
    #[serde(default)]
    reads: Vec<scribe::ReadSource>,
    #[serde(default)]
    selectors: Vec<interpreter::SelectorSource>,
    #[serde(default)]
    diagnostics: Vec<interpreter::DiagnosticSource>,
    #[serde(default)]
    presentation: interpreter::PresentationSource,
}

struct Route {
    event: Event,
    required: BTreeSet<String>,
}

pub(crate) struct Adapter {
    world_id: String,
    routes: BTreeMap<String, Vec<Route>>,
    grammar: Option<grammar::Grammar>,
    presentation: interpreter::PresentationConfig,
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Resolution {
    Unknown,
    Ambiguous,
    Event(Event),
    Display(Vec<String>),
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
    pub(crate) fn compile(core: &[u8], aliases: &[u8]) -> Result<Self, String> {
        let parsed = parse_strict_json(aliases, MAX_ALIAS_BYTES, 12, MAX_ALIAS_NODES)
            .map_err(|e| e.to_string())?;
        let compositional = parsed
            .as_obj()
            .and_then(|obj| obj.get("schema_version"))
            .and_then(|value| value.as_str())
            == Some("thinkbrain-text-exp-1");
        drop(parsed);
        let world = WorldDecl::parse(core)?;
        let (world_id, source_routes, grammar_source, presentation_cfg) = if compositional {
            let source: GrammarFile = serde_json::from_slice(aliases).map_err(|e| e.to_string())?;
            if source.schema_version != "thinkbrain-text-exp-1" {
                return Err("invalid alias schema".to_owned());
            }
            let pres = interpreter::PresentationConfig::compile(source.presentation, &world)?;
            (
                source.world_id,
                source.routes,
                Some((
                    source.phrases,
                    source.lexicon,
                    source.patterns,
                    source.reads,
                    source.selectors,
                    source.diagnostics,
                )),
                pres,
            )
        } else {
            let source: AliasFile = serde_json::from_slice(aliases).map_err(|e| e.to_string())?;
            if source.schema_version != "thinkbrain-text-exp-0" {
                return Err("invalid alias schema".to_owned());
            }
            (
                source.world_id,
                source.routes,
                None,
                interpreter::PresentationConfig::default_for(&world),
            )
        };
        if world.world_id != world_id || source_routes.len() > MAX_ROUTES {
            return Err("invalid alias schema, world identity or route count".to_owned());
        }
        let grammar = grammar_source
            .map(
                |(phrases, lexicon, patterns, reads, selectors, diagnostics)| {
                    grammar::Grammar::compile(
                        &world,
                        phrases,
                        lexicon,
                        patterns,
                        reads,
                        selectors,
                        diagnostics,
                    )
                },
            )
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
            presentation: presentation_cfg,
        })
    }

    pub(crate) fn resolve(&self, input: &str, observation: &Observation) -> Resolution {
        if observation.world_id != self.world_id {
            return Resolution::Unknown;
        }
        if let Some(ending_id) = &observation.ended {
            return if self.presentation.has_ended_response() {
                Resolution::Display(self.presentation.render_ended(ending_id))
            } else {
                Resolution::Unknown
            };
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
            grammar.resolve(&phrase, observation, &visible, found.cloned())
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
    let mut printed_opening = false;
    loop {
        let Ok(obs) = session.observe() else {
            writeln!(out, "Observation could not be displayed.")?;
            return Ok(ExitCode::FAILURE);
        };
        presentation::observation(out, &obs)?;
        if !printed_opening && obs.step.0 == 0 && !adapter.presentation.opening_lines().is_empty() {
            for line in adapter.presentation.opening_lines() {
                writeln!(out, "{}", presentation::plain(line))?;
            }
        }
        printed_opening = true;
        if obs.ended.is_some() && !adapter.presentation.has_ended_response() {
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
                writeln!(
                    out,
                    "{}",
                    presentation::plain(adapter.presentation.unknown_message())
                )?;
                continue;
            };
            let choice = line.trim();
            if choice.eq_ignore_ascii_case("q") || choice.eq_ignore_ascii_case("quit") {
                writeln!(out, "Leaving the adventure.")?;
                return Ok(ExitCode::SUCCESS);
            }
            let resolved = if let Some(ending_id) = &obs.ended {
                Resolution::Display(adapter.presentation.render_ended(ending_id))
            } else if let Ok(number) = choice.parse::<usize>() {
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
                Resolution::Unknown => writeln!(
                    out,
                    "{}",
                    presentation::plain(adapter.presentation.unknown_message())
                )?,
                Resolution::Ambiguous => writeln!(
                    out,
                    "{}",
                    presentation::plain(adapter.presentation.ambiguous_message())
                )?,
                Resolution::Display(lines) => {
                    for display_line in lines {
                        writeln!(out, "{}", presentation::plain(&display_line))?;
                    }
                }
                Resolution::Event(event) => {
                    presentation::outcome_with_refusal_prefix(
                        out,
                        &session.step(event),
                        adapter.presentation.refusal_prefix(),
                    )?;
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
