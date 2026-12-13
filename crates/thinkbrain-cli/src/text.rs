//! Optional creator-side text adapter. Exact phrases and bounded compositional grammar.
//! The player-facing resolver sees observations, never debug state.

use crate::presentation;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::io::{self, BufRead, Read, Write};
use std::process::ExitCode;
use thinkbrain_core::{Event, JsonVal, Observation, Session, parse_strict_json};

mod grammar;
mod interpreter;
mod scribe;

#[cfg(test)]
mod errata_homecoming_tests;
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

/// Actionable creator-facing compilation diagnostic with JSON path and field context.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub(crate) struct TextCompileError {
    pub(crate) path: String,
    pub(crate) message: String,
}

impl TextCompileError {
    pub(super) fn at(path: impl Into<String>, message: impl Into<String>) -> Self {
        Self {
            path: path.into(),
            message: message.into(),
        }
    }

    pub(crate) fn format_plain(&self) -> String {
        format!(
            "{}: {}",
            presentation::plain(&self.path),
            presentation::plain(&self.message)
        )
    }
}

impl fmt::Display for TextCompileError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.path, self.message)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub(crate) struct LimitUsage {
    pub(crate) used: usize,
    pub(crate) limit: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub(crate) struct TextRuntimeCeilings {
    pub(crate) max_input_bytes: usize,
    pub(crate) max_references_per_rule: usize,
    pub(crate) max_match_work_per_command: usize,
    pub(crate) max_section_filters: usize,
    pub(crate) max_authored_lines: usize,
    pub(crate) max_authored_line_bytes: usize,
    pub(crate) max_group_refs_per_template: usize,
    pub(crate) max_optionals_per_template: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub(crate) struct TextBudgetReport {
    pub(crate) valid: bool,
    pub(crate) world_id: String,
    pub(crate) schema_version: String,
    pub(crate) admission_tier: String,
    pub(crate) source_bytes: LimitUsage,
    pub(crate) source_nodes: LimitUsage,
    pub(crate) exact_routes: LimitUsage,
    pub(crate) max_routes_per_phrase: LimitUsage,
    pub(crate) phrase_groups: LimitUsage,
    pub(crate) max_variants_per_group: LimitUsage,
    pub(crate) lexicon_entries: LimitUsage,
    pub(crate) compiled_patterns: LimitUsage,
    pub(crate) compiled_patterns_zero_slot: usize,
    pub(crate) compiled_patterns_slotted: usize,
    pub(crate) max_expansion_per_pattern: LimitUsage,
    pub(crate) compiled_reads: LimitUsage,
    pub(crate) max_expansion_per_read: LimitUsage,
    pub(crate) compiled_selectors: LimitUsage,
    pub(crate) max_cases_per_selector: LimitUsage,
    pub(crate) compiled_diagnostics: LimitUsage,
    pub(crate) capture_first_diagnostics: LimitUsage,
    pub(crate) diagnostic_index_refs: LimitUsage,
    pub(crate) max_effective_expansion_per_diagnostic: LimitUsage,
    pub(crate) total_effective_diagnostic_variants: usize,
    pub(crate) runtime_ceilings: TextRuntimeCeilings,
}

fn count_json_nodes(val: &JsonVal) -> usize {
    match val {
        JsonVal::Arr(items) => 1 + items.iter().map(count_json_nodes).sum::<usize>(),
        JsonVal::Obj(obj) => 1 + obj.values().map(count_json_nodes).sum::<usize>(),
        _ => 1,
    }
}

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
        Self::compile_with_report(core, aliases, "conservative")
            .map(|(adapter, _)| adapter)
            .map_err(|err| err.to_string())
    }

    pub(crate) fn compile_with_report(
        core: &[u8],
        aliases: &[u8],
        admission_tier: &str,
    ) -> Result<(Self, TextBudgetReport), TextCompileError> {
        let parsed = parse_strict_json(aliases, MAX_ALIAS_BYTES, 12, MAX_ALIAS_NODES)
            .map_err(|e| TextCompileError::at("$", e.to_string()))?;
        let source_nodes = count_json_nodes(&parsed);
        let root_obj = parsed
            .as_obj()
            .ok_or_else(|| TextCompileError::at("$", "sidecar document must be a JSON object"))?;
        let schema_str = root_obj
            .get("schema_version")
            .and_then(|value| value.as_str())
            .ok_or_else(|| {
                TextCompileError::at(
                    "$.schema_version",
                    "missing or non-string schema_version (expected \"thinkbrain-text-exp-0\" or \"thinkbrain-text-exp-1\")",
                )
            })?;
        let compositional = match schema_str {
            "thinkbrain-text-exp-1" => true,
            "thinkbrain-text-exp-0" => false,
            other => {
                return Err(TextCompileError::at(
                    "$.schema_version",
                    format!(
                        "invalid alias schema {other:?} (expected \"thinkbrain-text-exp-0\" or \"thinkbrain-text-exp-1\")"
                    ),
                ));
            }
        };
        drop(parsed);

        let world = WorldDecl::parse(core)
            .map_err(|e| TextCompileError::at("$.world", format!("invalid core world: {e}")))?;
        let (schema_version, world_id, source_routes, grammar_source, presentation_cfg) =
            if compositional {
                let source: GrammarFile = serde_json::from_slice(aliases)
                    .map_err(|e| TextCompileError::at("$", format!("invalid sidecar JSON: {e}")))?;
                if source.schema_version != "thinkbrain-text-exp-1" {
                    return Err(TextCompileError::at(
                        "$.schema_version",
                        format!("invalid alias schema {:?}", source.schema_version),
                    ));
                }
                let pres = interpreter::PresentationConfig::compile(source.presentation, &world)?;
                (
                    source.schema_version,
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
                let source: AliasFile = serde_json::from_slice(aliases)
                    .map_err(|e| TextCompileError::at("$", format!("invalid sidecar JSON: {e}")))?;
                if source.schema_version != "thinkbrain-text-exp-0" {
                    return Err(TextCompileError::at(
                        "$.schema_version",
                        format!(
                            "invalid alias schema {:?} (expected \"thinkbrain-text-exp-0\" or \"thinkbrain-text-exp-1\")",
                            source.schema_version
                        ),
                    ));
                }
                (
                    source.schema_version,
                    source.world_id,
                    source.routes,
                    None,
                    interpreter::PresentationConfig::default_for(&world),
                )
            };
        if world.world_id != world_id {
            return Err(TextCompileError::at(
                "$.world_id",
                format!(
                    "world identity {:?} does not match compiled world {:?}",
                    world_id, world.world_id
                ),
            ));
        }
        if source_routes.len() > MAX_ROUTES {
            return Err(TextCompileError::at(
                "$.routes",
                format!(
                    "route count {} exceeds limit {}",
                    source_routes.len(),
                    MAX_ROUTES
                ),
            ));
        }
        let exact_route_count = source_routes.len();
        let compiled_grammar = grammar_source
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
        let (grammar, gstats) = match compiled_grammar {
            Some((g, stats)) => (Some(g), stats),
            None => (None, grammar::GrammarStats::default()),
        };

        let mut routes: BTreeMap<String, Vec<Route>> = BTreeMap::new();
        for (idx, route) in source_routes.into_iter().enumerate() {
            let base = format!("$.routes[{idx}]");
            let phrase = normalise(&route.phrase)
                .filter(|p| p != "q" && p != "quit" && !p.bytes().all(|b| b.is_ascii_digit()))
                .ok_or_else(|| {
                    TextCompileError::at(
                        format!("{base}.phrase"),
                        format!("invalid or reserved alias phrase {:?}", route.phrase),
                    )
                })?;
            let params = world
                .action_params
                .get(route.action_id.as_str())
                .ok_or_else(|| {
                    TextCompileError::at(
                        format!("{base}.action_id"),
                        format!(
                            "alias references an unknown action {:?} (run `thinkbrain compile <world> --list-actions` to inspect available actions)",
                            route.action_id
                        ),
                    )
                })?;
            if route.bindings.len() > MAX_REFERENCES
                || route.requires_visible.len() > MAX_REFERENCES
                || route.bindings.len() != params.len()
            {
                return Err(TextCompileError::at(
                    format!("{base}.bindings"),
                    format!(
                        "alias binding count mismatch or limit for action {:?}: got {} binding(s), expected {} (max references {})",
                        route.action_id,
                        route.bindings.len(),
                        params.len(),
                        MAX_REFERENCES
                    ),
                ));
            }
            let mut required = BTreeSet::new();
            for (param, entity) in &route.bindings {
                let expected = params.get(param).ok_or_else(|| {
                    TextCompileError::at(
                        format!("{base}.bindings.{param}"),
                        format!(
                            "unknown alias parameter {:?} on action {:?}",
                            param, route.action_id
                        ),
                    )
                })?;
                if world.entity_kinds.get(entity.as_str()) != Some(expected) {
                    return Err(TextCompileError::at(
                        format!("{base}.bindings.{param}"),
                        format!(
                            "alias binding kind mismatch: entity {:?} is {:?}, expected {:?}",
                            entity,
                            world.entity_kinds.get(entity.as_str()),
                            expected
                        ),
                    ));
                }
                required.insert(entity.clone());
            }
            for (ridx, entity) in route.requires_visible.into_iter().enumerate() {
                if !world.entity_kinds.contains_key(entity.as_str()) {
                    return Err(TextCompileError::at(
                        format!("{base}.requires_visible[{ridx}]"),
                        format!("alias visibility reference {:?} is unknown", entity),
                    ));
                }
                required.insert(entity);
            }
            if required.len() > MAX_REFERENCES {
                return Err(TextCompileError::at(
                    format!("{base}.requires_visible"),
                    format!(
                        "alias visibility reference limit exceeded ({} > {})",
                        required.len(),
                        MAX_REFERENCES
                    ),
                ));
            }
            let bucket = routes.entry(phrase).or_default();
            if bucket.len() >= MAX_ROUTES_PER_PHRASE {
                return Err(TextCompileError::at(
                    format!("{base}.phrase"),
                    format!(
                        "alias per-phrase route limit exceeded (limit {})",
                        MAX_ROUTES_PER_PHRASE
                    ),
                ));
            }
            bucket.push(Route {
                event: Event::PlayerAction {
                    action_id: route.action_id,
                    bindings: route.bindings,
                },
                required,
            });
        }
        let max_routes_per_phrase = routes.values().map(Vec::len).max().unwrap_or(0);
        let report = TextBudgetReport {
            valid: true,
            world_id: world_id.clone(),
            schema_version,
            admission_tier: admission_tier.to_owned(),
            source_bytes: LimitUsage {
                used: aliases.len(),
                limit: MAX_ALIAS_BYTES,
            },
            source_nodes: LimitUsage {
                used: source_nodes,
                limit: MAX_ALIAS_NODES,
            },
            exact_routes: LimitUsage {
                used: exact_route_count,
                limit: MAX_ROUTES,
            },
            max_routes_per_phrase: LimitUsage {
                used: max_routes_per_phrase,
                limit: MAX_ROUTES_PER_PHRASE,
            },
            phrase_groups: LimitUsage {
                used: gstats.phrase_groups,
                limit: grammar::MAX_PHRASE_GROUPS,
            },
            max_variants_per_group: LimitUsage {
                used: gstats.max_variants_per_group,
                limit: grammar::MAX_PHRASE_GROUP_VARIANTS,
            },
            lexicon_entries: LimitUsage {
                used: gstats.lexicon_entries,
                limit: grammar::MAX_LEXICON_ENTRIES,
            },
            compiled_patterns: LimitUsage {
                used: gstats.compiled_patterns_zero_slot + gstats.compiled_patterns_slotted,
                limit: grammar::MAX_COMPILED_PATTERNS,
            },
            compiled_patterns_zero_slot: gstats.compiled_patterns_zero_slot,
            compiled_patterns_slotted: gstats.compiled_patterns_slotted,
            max_expansion_per_pattern: LimitUsage {
                used: gstats.max_expansion_per_pattern,
                limit: grammar::MAX_EXPANDED_TEMPLATES_PER_PATTERN,
            },
            compiled_reads: LimitUsage {
                used: gstats.reads.compiled_reads,
                limit: scribe::MAX_COMPILED_READS,
            },
            max_expansion_per_read: LimitUsage {
                used: gstats.reads.max_expansion_per_read,
                limit: scribe::MAX_EXPANDED_PER_READ,
            },
            compiled_selectors: LimitUsage {
                used: gstats.selectors.compiled_selectors,
                limit: interpreter::MAX_COMPILED_SELECTORS,
            },
            max_cases_per_selector: LimitUsage {
                used: gstats.selectors.max_cases_per_selector,
                limit: interpreter::MAX_SELECTOR_CASES,
            },
            compiled_diagnostics: LimitUsage {
                used: gstats.diagnostics.compiled_diagnostics,
                limit: interpreter::MAX_COMPILED_DIAGNOSTICS,
            },
            capture_first_diagnostics: LimitUsage {
                used: gstats.diagnostics.capture_first_diagnostics,
                limit: interpreter::MAX_CAPTURE_FIRST_DIAGNOSTICS,
            },
            diagnostic_index_refs: LimitUsage {
                used: gstats.diagnostics.index_refs,
                limit: interpreter::MAX_DIAGNOSTIC_INDEX_REFS,
            },
            max_effective_expansion_per_diagnostic: LimitUsage {
                used: gstats.diagnostics.max_effective_expansion,
                limit: interpreter::MAX_EXPANDED_PER_DIAGNOSTIC,
            },
            total_effective_diagnostic_variants: gstats.diagnostics.total_effective_variants,
            runtime_ceilings: TextRuntimeCeilings {
                max_input_bytes: MAX_INPUT_BYTES,
                max_references_per_rule: MAX_REFERENCES,
                max_match_work_per_command: grammar::MAX_MATCH_WORK,
                max_section_filters: scribe::MAX_SECTION_FILTERS,
                max_authored_lines: scribe::MAX_AUTHORED_LINES,
                max_authored_line_bytes: scribe::MAX_AUTHORED_LINE_BYTES,
                max_group_refs_per_template: grammar::MAX_GROUP_REFS_PER_TEMPLATE,
                max_optionals_per_template: grammar::MAX_OPTIONALS_PER_TEMPLATE,
            },
        };
        Ok((
            Self {
                world_id,
                routes,
                grammar,
                presentation: presentation_cfg,
            },
            report,
        ))
    }

    pub(crate) fn resolve(&self, input: &str, observation: &Observation) -> Resolution {
        if observation.world_id != self.world_id {
            return Resolution::Unknown;
        }
        if let Some(ending_id) = &observation.ended {
            return self
                .presentation
                .render_ended(ending_id)
                .map_or(Resolution::Unknown, Resolution::Display);
        }
        let Some(phrase) = normalise(input) else {
            return Resolution::Unknown;
        };
        let routes = self.routes.get(&phrase).map_or(&[][..], Vec::as_slice);
        let visible = grammar::ObservedVisibility::from_observation(observation);
        let mut found: Option<&Event> = None;
        for route in routes {
            if !route
                .required
                .iter()
                .all(|id| visible.all.contains(id.as_str()))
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
        if let Some(ending_id) = &obs.ended
            && !adapter.presentation.has_ended_response_for(ending_id)
        {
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
                let Some(lines) = adapter.presentation.render_ended(ending_id) else {
                    return Ok(ExitCode::SUCCESS);
                };
                Resolution::Display(lines)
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

#[cfg(test)]
mod lantern_tests {
    use super::*;
    use serde_json::{Value, json};

    fn fixture_core() -> Vec<u8> {
        let raw = include_bytes!("../../../fixtures/authoring/curiosity_workshop.json");
        crate::author::emit_core(raw, &thinkbrain_core::Limits::conservative()).unwrap()
    }

    fn compile_err(core: &[u8], doc: Value) -> TextCompileError {
        let bytes = serde_json::to_vec(&doc).unwrap();
        Adapter::compile_with_report(core, &bytes, "conservative")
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
                "lexicon": [{ "phrase": "bartender", "entity": "bartender" }],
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
                    "phrase": "drink",
                    "action_id": "drink_bartender",
                    "bindings": { "wrong": "bartender" }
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
                    "phrase": "drink",
                    "action_id": "drink_bartender",
                    "bindings": { "target": "bartender" },
                    "requires_visible": ["bartender", "ghost_entity"]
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
                    "templates": ["drink {target}", "@missing {target}"],
                    "action_id": "drink_bartender"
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
                    "template": "drink {target}",
                    "action_id": "drink_bartender",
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
                            "action_id": "drink_bartender",
                            "bindings": { "target": "bartender" }
                        },
                        {
                            "label": "Room",
                            "active_values": ["B"],
                            "display": "B",
                            "action_id": "drink_bartender",
                            "bindings": { "target": "bartender" }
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
                            "allow": ["bartender"],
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
                "action_id": "drink_bartender",
                "bindings": { "target": "bartender" }
            }],
            "phrases": {
                "verbs": ["drink", "taste"],
                "poke": ["poke", "prod", "tap"]
            },
            "lexicon": [{ "phrases": ["bartender", "keeper"], "entity": "bartender" }],
            "patterns": [{
                "template": "@verbs {target}",
                "action_id": "drink_bartender"
            }],
            "reads": [{
                "template": "help",
                "lines": ["Type drink bartender."]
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

        let (_, report) = Adapter::compile_with_report(&core, &bytes, "conservative").unwrap();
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
