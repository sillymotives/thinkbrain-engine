#![forbid(unsafe_code)]
//! Optional creator-side text adapter. Exact phrases and bounded compositional grammar.
//! The player-facing resolver sees observations, never debug state.

use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use thinkbrain_core::{
    Event, JsonVal, MediaCue, Observation, Session, StepOutcome, StepOutput, parse_strict_json,
};

mod grammar;
mod interpreter;
mod scribe;

// Experimental creator-side admission bounds; not a qualified Reader policy.
pub const MAX_ALIAS_BYTES: usize = 512 * 1024;
pub const MAX_ALIAS_NODES: usize = 65_536;
pub const MAX_ROUTES: usize = 1024;
/// Exact-route cap of the `workshop-large` admission tier (proposal, ADR-004). Bytes, nodes and
/// the per-phrase route cap are unchanged.
pub const MAX_ROUTES_WORKSHOP_LARGE: usize = 4096;

/// Host-selectable compile-time admission limits for the text sidecar.
///
/// Mirrors `thinkbrain_core::AdmissionLimits`: callers opt in via typed constructors rather than
/// passing CLI tier names into `thinkbrain-text`. Runtime resolution ceilings (`MAX_INPUT_BYTES`,
/// `MAX_MATCH_WORK`, etc.) remain fixed constants.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TextAdmissionLimits {
    pub max_routes: usize,
}

impl TextAdmissionLimits {
    /// Default conservative text sidecar limits.
    pub const fn conservative() -> Self {
        Self {
            max_routes: MAX_ROUTES,
        }
    }

    /// Text sidecar limits for the `workshop-large` admission tier (ADR-004).
    /// Raises only `max_routes` from 1,024 to 4,096; sidecar bytes, JSON nodes, per-phrase route
    /// cap (`MAX_ROUTES_PER_PHRASE`), and fixed grammar ceilings remain unchanged.
    pub const fn workshop_large() -> Self {
        Self {
            max_routes: MAX_ROUTES_WORKSHOP_LARGE,
        }
    }
}

impl Default for TextAdmissionLimits {
    fn default() -> Self {
        Self::conservative()
    }
}
pub const MAX_INPUT_BYTES: usize = 256;
pub use scribe::MAX_SECTION_FILTERS;
const MAX_REFERENCES: usize = 16;
const MAX_ROUTES_PER_PHRASE: usize = MAX_ROUTES;

/// Actionable creator-facing compilation diagnostic with JSON path and field context.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct TextCompileError {
    pub path: String,
    pub message: String,
}

impl TextCompileError {
    pub(crate) fn at(path: impl Into<String>, message: impl Into<String>) -> Self {
        Self {
            path: path.into(),
            message: message.into(),
        }
    }

    pub fn format_plain(&self) -> String {
        format!("{}: {}", plain(&self.path), plain(&self.message))
    }
}

impl fmt::Display for TextCompileError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.path, self.message)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct LimitUsage {
    pub used: usize,
    pub limit: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct TextRuntimeCeilings {
    pub max_input_bytes: usize,
    pub max_references_per_rule: usize,
    pub max_match_work_per_command: usize,
    pub max_section_filters: usize,
    pub max_authored_lines: usize,
    pub max_authored_line_bytes: usize,
    pub max_group_refs_per_template: usize,
    pub max_optionals_per_template: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct TextBudgetReport {
    pub valid: bool,
    pub world_id: String,
    pub schema_version: String,
    pub admission_tier: String,
    pub source_bytes: LimitUsage,
    pub source_nodes: LimitUsage,
    pub exact_routes: LimitUsage,
    pub max_routes_per_phrase: LimitUsage,
    pub phrase_groups: LimitUsage,
    pub max_variants_per_group: LimitUsage,
    pub lexicon_entries: LimitUsage,
    pub compiled_patterns: LimitUsage,
    pub compiled_patterns_zero_slot: usize,
    pub compiled_patterns_slotted: usize,
    pub max_expansion_per_pattern: LimitUsage,
    pub compiled_reads: LimitUsage,
    pub max_expansion_per_read: LimitUsage,
    pub compiled_selectors: LimitUsage,
    pub max_cases_per_selector: LimitUsage,
    pub compiled_diagnostics: LimitUsage,
    pub capture_first_diagnostics: LimitUsage,
    pub diagnostic_index_refs: LimitUsage,
    pub max_effective_expansion_per_diagnostic: LimitUsage,
    pub total_effective_diagnostic_variants: usize,
    pub runtime_ceilings: TextRuntimeCeilings,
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

pub(crate) struct WorldDecl {
    pub(crate) world_id: String,
    pub(crate) entity_kinds: BTreeMap<String, String>,
    pub(crate) action_params: BTreeMap<String, BTreeMap<String, String>>,
    pub(crate) view_ids: BTreeSet<String>,
    pub(crate) ending_texts: BTreeMap<String, String>,
    /// Position of each entity in the world's `entities` declaration, for presentation order.
    pub(crate) entity_order: BTreeMap<String, usize>,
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

pub struct Adapter {
    world_id: String,
    routes: BTreeMap<String, Vec<Route>>,
    grammar: Option<grammar::Grammar>,
    presentation: interpreter::PresentationConfig,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Resolution {
    Unknown,
    Ambiguous,
    Event(Event),
    Display(Vec<String>),
}

fn normalise(text: &str) -> Option<String> {
    if text.len() > MAX_INPUT_BYTES || text.chars().any(|c| c.is_control() && c != '\t') {
        return None;
    }
    let collapsed = text
        .split_whitespace()
        .map(str::to_lowercase)
        .collect::<Vec<_>>()
        .join(" ");
    if collapsed.len() > MAX_INPUT_BYTES {
        return None;
    }
    // A lone question mark can be an authored command, e.g. an alias for help.
    if collapsed == "?" {
        return Some(collapsed);
    }
    let trimmed = collapsed.trim_end_matches(['?', '!', ' ']);
    if trimmed.is_empty() {
        None
    } else {
        Some(trimmed.to_owned())
    }
}

impl Adapter {
    // Called only with already compiled, strictly validated Core JSON.
    // Raw declarations are used for creator validation, not runtime resolution.
    pub fn compile(core: &[u8], aliases: &[u8]) -> Result<Self, String> {
        Self::compile_with_limits(core, aliases, TextAdmissionLimits::conservative())
    }

    /// Like [`Adapter::compile`], but with explicit typed text admission limits.
    pub fn compile_with_limits(
        core: &[u8],
        aliases: &[u8],
        limits: TextAdmissionLimits,
    ) -> Result<Self, String> {
        Self::compile_with_limits_and_report(core, aliases, limits, "conservative")
            .map(|(adapter, _)| adapter)
            .map_err(|err| err.to_string())
    }

    /// Compile with explicit typed text admission limits and return a budget report.
    ///
    /// `admission_tier` is recorded verbatim in [`TextBudgetReport::admission_tier`] for reporting
    /// only; it never selects or overrides compile-time limits.
    pub fn compile_with_limits_and_report(
        core: &[u8],
        aliases: &[u8],
        limits: TextAdmissionLimits,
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
        let max_routes = limits.max_routes;
        if source_routes.len() > max_routes {
            return Err(TextCompileError::at(
                "$.routes",
                format!(
                    "route count {} exceeds limit {}",
                    source_routes.len(),
                    max_routes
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
                limit: max_routes,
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

    pub fn resolve(&self, input: &str, observation: &Observation) -> Resolution {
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

/// Neutralize terminal/UI control characters while preserving ordinary multiline prose and tabs.
pub fn plain(text: &str) -> String {
    text.chars()
        .map(|ch| {
            if ch.is_control() && ch != '\n' && ch != '\t' {
                '\u{fffd}'
            } else {
                ch
            }
        })
        .collect()
}

/// High-level outcome of submitting a single free-text line through [`Adapter::execute_turn`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum TextTurnOutcome {
    InputTooLong,
    Unknown,
    Ambiguous,
    ReadOnlyDisplay,
    PostEndingDisplay,
    Committed,
    Refused,
    BudgetExceeded,
    ObservationError,
}

/// Structured, host-independent result of one free-text player turn.
/// Designed for reuse across CLI, Android Reader, and Web/WASM hosts without
/// duplicating interpretation logic outside Rust.
#[derive(Debug, Clone)]
pub struct TextTurn {
    pub outcome: TextTurnOutcome,
    pub lines: Vec<String>,
    pub media_cues: Vec<MediaCue>,
    pub observation: Option<Observation>,
}

impl Adapter {
    pub fn opening_lines(&self) -> &[String] {
        self.presentation.opening_lines()
    }

    pub fn unknown_message(&self) -> &str {
        self.presentation.unknown_message()
    }

    pub fn ambiguous_message(&self) -> &str {
        self.presentation.ambiguous_message()
    }

    pub fn refusal_prefix(&self) -> &str {
        self.presentation.refusal_prefix()
    }

    pub fn has_ended_response_for(&self, ending_id: &str) -> bool {
        self.presentation.has_ended_response_for(ending_id)
    }

    pub fn render_ended(&self, ending_id: &str) -> Option<Vec<String>> {
        self.presentation.render_ended(ending_id)
    }

    /// Execute one bounded free-text turn against `session` using only public
    /// player-facing observations. Read-only views, diagnostics, ambiguity, and
    /// post-ending reminders never mutate world state or consume RNG.
    pub fn execute_turn(&self, session: &mut Session, input: &str) -> TextTurn {
        if input.len() > MAX_INPUT_BYTES {
            return TextTurn {
                outcome: TextTurnOutcome::InputTooLong,
                lines: vec!["Command too long.".to_string()],
                media_cues: Vec::new(),
                observation: None,
            };
        }
        let Ok(obs) = session.observe() else {
            return TextTurn {
                outcome: TextTurnOutcome::ObservationError,
                lines: vec!["Observation could not be displayed.".to_string()],
                media_cues: Vec::new(),
                observation: None,
            };
        };
        if let Some(ending_id) = &obs.ended {
            let lines = self
                .render_ended(ending_id)
                .unwrap_or_else(|| vec!["The adventure has ended.".to_string()])
                .into_iter()
                .map(|l| plain(&l))
                .collect();
            return TextTurn {
                outcome: TextTurnOutcome::PostEndingDisplay,
                lines,
                media_cues: Vec::new(),
                observation: Some(obs),
            };
        }
        match self.resolve(input, &obs) {
            Resolution::Unknown => TextTurn {
                outcome: TextTurnOutcome::Unknown,
                lines: vec![plain(self.unknown_message())],
                media_cues: Vec::new(),
                observation: Some(obs),
            },
            Resolution::Ambiguous => TextTurn {
                outcome: TextTurnOutcome::Ambiguous,
                lines: vec![plain(self.ambiguous_message())],
                media_cues: Vec::new(),
                observation: Some(obs),
            },
            Resolution::Display(lines) => TextTurn {
                outcome: TextTurnOutcome::ReadOnlyDisplay,
                lines: lines.into_iter().map(|l| plain(&l)).collect(),
                media_cues: Vec::new(),
                observation: Some(obs),
            },
            Resolution::Event(event) => {
                let result = session.step(event);
                let (outcome, lines, media_cues) = match &result {
                    StepOutcome::Committed { .. } => {
                        let mut lines = Vec::new();
                        let mut media_cues = Vec::new();
                        for item in result.ordered_outputs() {
                            match item {
                                StepOutput::Narrative { text } => lines.push(plain(&text)),
                                StepOutput::MediaCue(cue) => {
                                    lines.push(plain(&cue.alt_text));
                                    media_cues.push(cue);
                                }
                            }
                        }
                        (TextTurnOutcome::Committed, lines, media_cues)
                    }
                    StepOutcome::Refused(refusal) => {
                        let prefix = self.refusal_prefix();
                        let line = if prefix.is_empty() {
                            plain(&refusal.message)
                        } else {
                            format!("{}{}", plain(prefix), plain(&refusal.message))
                        };
                        (TextTurnOutcome::Refused, vec![line], Vec::new())
                    }
                    StepOutcome::BudgetExceeded { message } => {
                        (TextTurnOutcome::BudgetExceeded, vec![plain(message)], Vec::new())
                    }
                };
                match session.observe() {
                    Ok(next_obs) => TextTurn {
                        outcome,
                        lines,
                        media_cues,
                        observation: Some(next_obs),
                    },
                    Err(_) => TextTurn {
                        outcome: TextTurnOutcome::ObservationError,
                        lines: vec!["Observation could not be displayed.".to_string()],
                        media_cues: Vec::new(),
                        observation: None,
                    },
                }
            }
        }
    }
}

#[cfg(test)]
mod host_boundary_tests {
    use super::*;
    use thinkbrain_core::compile_world_bytes;

    const LOCKED_DOOR: &[u8] = include_bytes!("../../../fixtures/scenarios/locked_door.json");

    fn locked_door_sidecar() -> &'static [u8] {
        br#"{
            "schema_version": "thinkbrain-text-exp-1",
            "world_id": "locked_door",
            "routes": [
                {"phrase": "take key", "action_id": "take_item", "bindings": {"item": "brass_key"}},
                {"phrase": "unlock door", "action_id": "unlock_door", "bindings": {"door": "iron_door", "key": "brass_key"}},
                {"phrase": "go door", "action_id": "pass_door", "bindings": {"door": "iron_door"}}
            ],
            "reads": [
                {"template": "look", "view": "scene", "show_view_title": false}
            ],
            "presentation": {
                "opening_lines": ["A dim stone cell."],
                "ended_by_id": {"entered_vault": ["You already slipped through the iron door."]}
            }
        }"#
    }

    #[test]
    fn execute_turn_drives_locked_door_with_read_only_refusal_and_ending() {
        let world = compile_world_bytes(LOCKED_DOOR).expect("compile locked_door");
        let adapter =
            Adapter::compile(LOCKED_DOOR, locked_door_sidecar()).expect("compile sidecar");
        assert_eq!(adapter.opening_lines(), &["A dim stone cell."]);

        let mut session = Session::new(world, 42);

        // Read-only look must not mutate step or disclose hidden entities.
        let look = adapter.execute_turn(&mut session, "look");
        assert_eq!(look.outcome, TextTurnOutcome::ReadOnlyDisplay);
        assert_eq!(session.step_count(), 0);
        assert!(
            !look
                .lines
                .join(
                    "
"
                )
                .contains("secret_hatch")
        );

        // Oversized input rejected without mutating state.
        let huge = "a".repeat(MAX_INPUT_BYTES + 1);
        let too_long = adapter.execute_turn(&mut session, &huge);
        assert_eq!(too_long.outcome, TextTurnOutcome::InputTooLong);
        assert_eq!(session.step_count(), 0);

        // Refused bolted door keeps step at 0.
        let refused = adapter.execute_turn(&mut session, "go door");
        assert_eq!(refused.outcome, TextTurnOutcome::Refused);
        assert_eq!(session.step_count(), 0);
        assert!(refused.lines[0].contains("bolted shut"));

        // Commit take -> unlock -> pass -> ended.
        assert_eq!(
            adapter.execute_turn(&mut session, "take key").outcome,
            TextTurnOutcome::Committed
        );
        assert_eq!(session.step_count(), 1);
        assert_eq!(
            adapter.execute_turn(&mut session, "unlock door").outcome,
            TextTurnOutcome::Committed
        );
        assert_eq!(session.step_count(), 2);
        let pass = adapter.execute_turn(&mut session, "go door");
        assert_eq!(pass.outcome, TextTurnOutcome::Committed);
        assert_eq!(session.step_count(), 3);
        assert!(pass.observation.as_ref().unwrap().ended.is_some());

        // Post-ending input renders reminder and never advances step.
        let after = adapter.execute_turn(&mut session, "take key");
        assert_eq!(after.outcome, TextTurnOutcome::PostEndingDisplay);
        assert_eq!(
            after.lines,
            vec!["You already slipped through the iron door."]
        );
        assert_eq!(session.step_count(), 3);
    }

    #[test]
    fn text_admission_limits_defaults_and_constructors() {
        assert_eq!(
            TextAdmissionLimits::default(),
            TextAdmissionLimits::conservative()
        );
        assert_eq!(TextAdmissionLimits::conservative().max_routes, MAX_ROUTES);
        assert_eq!(
            TextAdmissionLimits::workshop_large().max_routes,
            MAX_ROUTES_WORKSHOP_LARGE
        );
    }

    #[test]
    fn normalise_strips_trailing_question_and_exclamation_marks_within_bounds() {
        assert_eq!(normalise("Look!").as_deref(), Some("look"));
        assert_eq!(
            normalise("What is the rule?").as_deref(),
            Some("what is the rule")
        );
        assert_eq!(normalise("Help???").as_deref(), Some("help"));
        assert_eq!(
            normalise("  What   is the rule ? ! ?  ").as_deref(),
            Some("what is the rule")
        );
        // Interior punctuation is preserved.
        assert_eq!(
            normalise("Clerk's ledger!").as_deref(),
            Some("clerk's ledger")
        );
        assert_eq!(normalise("dance-off?").as_deref(), Some("dance-off"));
        assert_eq!(
            normalise("ask guide about what? no").as_deref(),
            Some("ask guide about what? no")
        );
        // Punctuation-only inputs normalise to None.
        assert_eq!(normalise("?").as_deref(), Some("?"));
        assert_eq!(normalise("!!!"), None);
        assert_eq!(normalise("  ?! ?  "), None);
        // MAX_INPUT_BYTES is enforced before trailing punctuation is stripped.
        let at_limit = "a".repeat(MAX_INPUT_BYTES);
        assert_eq!(normalise(&at_limit).as_deref(), Some(at_limit.as_str()));
        let over_limit_punct = format!("{at_limit}?");
        assert_eq!(normalise(&over_limit_punct), None);
    }

    #[test]
    fn lone_question_mark_requires_an_authored_binding() {
        let world = compile_world_bytes(LOCKED_DOOR).unwrap();
        let mut session = Session::new(world, 42);
        let plain = Adapter::compile(LOCKED_DOOR, locked_door_sidecar()).unwrap();
        assert_eq!(
            plain.execute_turn(&mut session, "?").outcome,
            TextTurnOutcome::Unknown
        );

        let source = std::str::from_utf8(locked_door_sidecar())
            .unwrap()
            .replace(r#""template": "look""#, r#""templates": ["look", "?"]"#);
        let bound = Adapter::compile(LOCKED_DOOR, source.as_bytes()).unwrap();
        let alias = bound.execute_turn(&mut session, " ? ");
        assert_eq!(alias.outcome, TextTurnOutcome::ReadOnlyDisplay);
        assert_eq!(alias.lines, bound.execute_turn(&mut session, "look!").lines);
        assert_eq!(
            bound.execute_turn(&mut session, "??").outcome,
            TextTurnOutcome::Unknown
        );
        assert_eq!(session.step_count(), 0);
    }

    #[test]
    fn execute_turn_accepts_trailing_punctuation_and_rejects_punctuation_only() {
        let world = compile_world_bytes(LOCKED_DOOR).expect("compile locked_door");
        let adapter =
            Adapter::compile(LOCKED_DOOR, locked_door_sidecar()).expect("compile sidecar");
        let mut session = Session::new(world, 42);

        let punct_only = adapter.execute_turn(&mut session, "???");
        assert_eq!(punct_only.outcome, TextTurnOutcome::Unknown);
        assert_eq!(session.step_count(), 0);

        let look = adapter.execute_turn(&mut session, "Look!");
        assert_eq!(look.outcome, TextTurnOutcome::ReadOnlyDisplay);
        assert_eq!(session.step_count(), 0);

        let take = adapter.execute_turn(&mut session, "take key?");
        assert_eq!(take.outcome, TextTurnOutcome::Committed);
        assert_eq!(session.step_count(), 1);
    }
}
