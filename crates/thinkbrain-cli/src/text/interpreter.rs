//! Agent II (Interpreter): domain-general presentation configuration (G6/G7),
//! observation-driven bare-command selectors (G5), and fallback command
//! diagnostics for invalid values, unknown targets, and incomplete inputs (G5).
//! Reads strictly from `Observation` and player input; never inspects debug state.

use super::grammar::{
    MAX_GROUP_REFS_PER_TEMPLATE, MAX_OPTIONALS_PER_TEMPLATE, ObservedVisibility, RawToken,
    ResolvedTarget, Slot, SlotFilter, SlotSpec, charge, expand_template, has_template_syntax,
    parse_expanded_tokens, token_slice_matches, validate_slot_scope, visibility_ok,
};
use super::scribe::{MAX_SECTION_FILTERS, validate_lines};
use super::{
    MAX_INPUT_BYTES, MAX_REFERENCES, MAX_ROUTES_PER_PHRASE, TextCompileError, WorldDecl, normalise,
};
use serde::Deserialize;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;
use thinkbrain_core::{Event, Observation, ObservedSection};

pub(super) const MAX_COMPILED_SELECTORS: usize = 256;
const MAX_EXPANDED_PER_SELECTOR: usize = 64;
pub(super) const MAX_SELECTOR_CASES: usize = 32;
pub(super) const MAX_COMPILED_DIAGNOSTICS: usize = 512;
pub(super) const MAX_EXPANDED_PER_DIAGNOSTIC: usize = 128;
pub(super) const MAX_CAPTURE_FIRST_DIAGNOSTICS: usize = 64;
pub(super) const MAX_DIAGNOSTIC_INDEX_REFS: usize = 4_096;

#[derive(Default)]
pub(super) struct SelectorStats {
    pub(super) compiled_selectors: usize,
    pub(super) max_cases_per_selector: usize,
}

#[derive(Default)]
pub(super) struct DiagnosticStats {
    pub(super) compiled_diagnostics: usize,
    pub(super) capture_first_diagnostics: usize,
    pub(super) index_refs: usize,
    pub(super) max_effective_expansion: usize,
    pub(super) total_effective_variants: usize,
}

#[derive(Deserialize, Default)]
#[serde(deny_unknown_fields)]
pub(crate) struct PresentationSource {
    #[serde(default)]
    opening_lines: Vec<String>,
    #[serde(default)]
    ended_lines: Vec<String>,
    #[serde(default)]
    ended_by_id: BTreeMap<String, Vec<String>>,
    #[serde(default)]
    refusal_prefix: Option<String>,
    #[serde(default)]
    unknown_message: Option<String>,
    #[serde(default)]
    ambiguous_message: Option<String>,
}

pub(crate) struct PresentationConfig {
    opening_lines: Vec<String>,
    ended_lines: Vec<String>,
    ended_by_id: BTreeMap<String, Vec<String>>,
    ending_texts: BTreeMap<String, String>,
    refusal_prefix: String,
    unknown_message: String,
    ambiguous_message: String,
}

impl PresentationConfig {
    pub(crate) fn default_for(world: &WorldDecl) -> Self {
        Self {
            opening_lines: Vec::new(),
            ended_lines: Vec::new(),
            ended_by_id: BTreeMap::new(),
            ending_texts: world.ending_texts.clone(),
            refusal_prefix: "Not completed: ".to_owned(),
            unknown_message: "Command not understood.".to_owned(),
            ambiguous_message: "Be more specific.".to_owned(),
        }
    }

    pub(crate) fn compile(
        source: PresentationSource,
        world: &WorldDecl,
    ) -> Result<Self, TextCompileError> {
        validate_lines(
            &source.opening_lines,
            "$.presentation.opening_lines",
            "presentation opening_lines",
        )?;
        validate_lines(
            &source.ended_lines,
            "$.presentation.ended_lines",
            "presentation ended_lines",
        )?;
        for (ending_id, lines) in &source.ended_by_id {
            let epath = format!("$.presentation.ended_by_id.{ending_id}");
            if !world.ending_texts.contains_key(ending_id.as_str()) {
                return Err(TextCompileError::at(
                    epath,
                    format!(
                        "presentation ended_by_id references unknown ending {:?}",
                        ending_id
                    ),
                ));
            }
            validate_lines(lines, &epath, "presentation ended_by_id")?;
        }
        let refusal_prefix = source
            .refusal_prefix
            .unwrap_or_else(|| "Not completed: ".to_owned());
        let unknown_message = source
            .unknown_message
            .unwrap_or_else(|| "Command not understood.".to_owned());
        let ambiguous_message = source
            .ambiguous_message
            .unwrap_or_else(|| "Be more specific.".to_owned());
        if refusal_prefix.len() > MAX_INPUT_BYTES {
            return Err(TextCompileError::at(
                "$.presentation.refusal_prefix",
                format!(
                    "presentation message length limit exceeded ({} > {} bytes)",
                    refusal_prefix.len(),
                    MAX_INPUT_BYTES
                ),
            ));
        }
        if unknown_message.len() > MAX_INPUT_BYTES {
            return Err(TextCompileError::at(
                "$.presentation.unknown_message",
                format!(
                    "presentation message length limit exceeded ({} > {} bytes)",
                    unknown_message.len(),
                    MAX_INPUT_BYTES
                ),
            ));
        }
        if ambiguous_message.len() > MAX_INPUT_BYTES {
            return Err(TextCompileError::at(
                "$.presentation.ambiguous_message",
                format!(
                    "presentation message length limit exceeded ({} > {} bytes)",
                    ambiguous_message.len(),
                    MAX_INPUT_BYTES
                ),
            ));
        }
        Ok(Self {
            opening_lines: source.opening_lines,
            ended_lines: source.ended_lines,
            ended_by_id: source.ended_by_id,
            ending_texts: world.ending_texts.clone(),
            refusal_prefix,
            unknown_message,
            ambiguous_message,
        })
    }

    pub(crate) fn opening_lines(&self) -> &[String] {
        &self.opening_lines
    }

    fn ended_template_for(&self, ending_id: &str) -> Option<&[String]> {
        match self.ended_by_id.get(ending_id) {
            Some(lines) => (!lines.is_empty()).then_some(lines.as_slice()),
            None => (!self.ended_lines.is_empty()).then_some(self.ended_lines.as_slice()),
        }
    }

    pub(crate) fn has_ended_response_for(&self, ending_id: &str) -> bool {
        self.ended_template_for(ending_id).is_some()
    }

    pub(crate) fn render_ended(&self, ending_id: &str) -> Option<Vec<String>> {
        let template = self.ended_template_for(ending_id)?;
        let ending_text = self
            .ending_texts
            .get(ending_id)
            .map(String::as_str)
            .unwrap_or("");
        Some(
            template
                .iter()
                .map(|line| {
                    line.replace("{ending_id}", ending_id)
                        .replace("{ending_text}", ending_text)
                })
                .collect(),
        )
    }

    pub(crate) fn refusal_prefix(&self) -> &str {
        &self.refusal_prefix
    }

    pub(crate) fn unknown_message(&self) -> &str {
        &self.unknown_message
    }

    pub(crate) fn ambiguous_message(&self) -> &str {
        &self.ambiguous_message
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct SelectorCaseSource {
    label: String,
    #[serde(default)]
    active_values: Vec<String>,
    #[serde(default)]
    inactive_values: Vec<String>,
    display: String,
    action_id: String,
    #[serde(default)]
    bindings: BTreeMap<String, String>,
    #[serde(default)]
    requires_visible: Vec<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct SelectorSource {
    #[serde(default)]
    template: Option<String>,
    #[serde(default)]
    templates: Vec<String>,
    view: String,
    #[serde(default)]
    section_titles: Vec<String>,
    cases: Vec<SelectorCaseSource>,
    none_lines: Vec<String>,
    many_lines: Vec<String>,
    #[serde(default)]
    requires_visible: Vec<String>,
    #[serde(default)]
    requires_any_visible: Vec<String>,
    #[serde(default)]
    fallback: bool,
}

#[derive(Clone)]
enum ValueMatch {
    ActiveIn(BTreeSet<String>),
    NotIn(BTreeSet<String>),
}

impl ValueMatch {
    fn is_active(&self, value: &str) -> bool {
        match self {
            Self::ActiveIn(set) => set.contains(value),
            Self::NotIn(set) => !set.contains(value),
        }
    }
}

#[derive(Clone)]
struct SelectorCase {
    label: String,
    matcher: ValueMatch,
    display: String,
    event: Event,
    required: BTreeSet<String>,
}

#[derive(Clone)]
pub(super) struct CompiledSelector {
    view: String,
    section_titles: Vec<String>,
    cases: Vec<SelectorCase>,
    none_lines: Vec<String>,
    many_lines: Vec<String>,
    pub(super) required: BTreeSet<String>,
    pub(super) required_any: BTreeSet<String>,
    pub(super) fallback: bool,
}

pub(super) struct CompiledSelectors {
    pub(super) exact: BTreeMap<String, Vec<CompiledSelector>>,
}

impl CompiledSelector {
    pub(super) fn evaluate(
        &self,
        obs: &Observation,
        visible: &BTreeSet<&str>,
        work: &mut usize,
    ) -> Result<ResolvedTarget, ()> {
        let mut active: Vec<&SelectorCase> = Vec::new();
        if let Some(view) = obs.views.iter().find(|v| v.id == self.view) {
            for section in &view.sections {
                charge(work, 1 + self.section_titles.len())?;
                let ObservedSection::PropertyList { title, entries } = section else {
                    continue;
                };
                if !self.section_titles.is_empty()
                    && !self.section_titles.iter().any(|t| t == title)
                {
                    continue;
                }
                for case in &self.cases {
                    charge(work, 1)?;
                    if !case.required.iter().all(|id| visible.contains(id.as_str())) {
                        continue;
                    }
                    let mut matched = false;
                    for entry in entries {
                        charge(work, 1)?;
                        if entry.label == case.label && case.matcher.is_active(&entry.value) {
                            matched = true;
                            break;
                        }
                    }
                    if matched && !active.iter().any(|prev| prev.label == case.label) {
                        active.push(case);
                    }
                }
            }
        }
        match active.len() {
            0 => {
                charge(work, self.none_lines.len())?;
                Ok(ResolvedTarget::Display(self.none_lines.clone()))
            }
            1 => Ok(ResolvedTarget::Event(active[0].event.clone())),
            _ => {
                charge(work, active.len() + self.many_lines.len())?;
                let joined = active
                    .iter()
                    .map(|c| c.display.as_str())
                    .collect::<Vec<_>>()
                    .join(", ");
                let lines = self
                    .many_lines
                    .iter()
                    .map(|l| l.replace("{matches}", &joined))
                    .collect();
                Ok(ResolvedTarget::Display(lines))
            }
        }
    }
}

impl CompiledSelectors {
    pub(super) fn compile(
        world: &WorldDecl,
        groups: &BTreeMap<String, Vec<Vec<String>>>,
        sources: Vec<SelectorSource>,
    ) -> Result<(Self, SelectorStats), TextCompileError> {
        let mut exact: BTreeMap<String, Vec<CompiledSelector>> = BTreeMap::new();
        let mut stats = SelectorStats::default();

        for (sidx, source) in sources.into_iter().enumerate() {
            let base = format!("$.selectors[{sidx}]");
            if !world.view_ids.contains(source.view.as_str()) {
                return Err(TextCompileError::at(
                    format!("{base}.view"),
                    format!("selector references unknown view {:?}", source.view),
                ));
            }
            if source.cases.is_empty() || source.cases.len() > MAX_SELECTOR_CASES {
                return Err(TextCompileError::at(
                    format!("{base}.cases"),
                    format!(
                        "selector must declare 1..={} cases (got {})",
                        MAX_SELECTOR_CASES,
                        source.cases.len()
                    ),
                ));
            }
            stats.max_cases_per_selector = stats.max_cases_per_selector.max(source.cases.len());
            if source.section_titles.len() > MAX_SECTION_FILTERS {
                return Err(TextCompileError::at(
                    format!("{base}.section_titles"),
                    format!(
                        "selector section filter limit exceeded ({} > {})",
                        source.section_titles.len(),
                        MAX_SECTION_FILTERS
                    ),
                ));
            }
            validate_lines(
                &source.none_lines,
                &format!("{base}.none_lines"),
                "selector none_lines",
            )?;
            validate_lines(
                &source.many_lines,
                &format!("{base}.many_lines"),
                "selector many_lines",
            )?;
            if source.none_lines.is_empty() {
                return Err(TextCompileError::at(
                    format!("{base}.none_lines"),
                    "selector must provide non-empty none_lines and many_lines",
                ));
            }
            if source.many_lines.is_empty() {
                return Err(TextCompileError::at(
                    format!("{base}.many_lines"),
                    "selector must provide non-empty none_lines and many_lines",
                ));
            }

            let using_single = source.template.is_some();
            let raw_templates: Vec<String> = match (source.template, source.templates.is_empty()) {
                (Some(single), true) => vec![single],
                (None, false) => source.templates,
                _ => {
                    return Err(TextCompileError::at(
                        &base,
                        "selector must specify either template or non-empty templates",
                    ));
                }
            };
            let mut expanded_all: Vec<(usize, Vec<RawToken>)> = Vec::new();
            for (tidx, raw) in raw_templates.iter().enumerate() {
                let tpath = if using_single {
                    format!("{base}.template")
                } else {
                    format!("{base}.templates[{tidx}]")
                };
                let remaining = MAX_EXPANDED_PER_SELECTOR.saturating_sub(expanded_all.len());
                if remaining == 0 {
                    return Err(TextCompileError::at(
                        tpath,
                        format!(
                            "selector template expansion limit exceeded (limit {})",
                            MAX_EXPANDED_PER_SELECTOR
                        ),
                    ));
                }
                let part = expand_template(raw, groups, remaining)
                    .map_err(|msg| TextCompileError::at(tpath, msg))?;
                for seq in part {
                    expanded_all.push((tidx, seq));
                }
            }

            let mut phrases = Vec::with_capacity(expanded_all.len());
            for (tidx, tokens) in &expanded_all {
                let tpath = if using_single {
                    format!("{base}.template")
                } else {
                    format!("{base}.templates[{tidx}]")
                };
                let (slot_names, literals) = parse_expanded_tokens(tokens)
                    .map_err(|msg| TextCompileError::at(&tpath, msg))?;
                if !slot_names.is_empty() {
                    return Err(TextCompileError::at(
                        tpath,
                        "selector templates must not contain dynamic slots",
                    ));
                }
                phrases.push(literals[0].join(" "));
            }

            for (vidx, id) in source.requires_visible.iter().enumerate() {
                if !world.entity_kinds.contains_key(id.as_str()) {
                    return Err(TextCompileError::at(
                        format!("{base}.requires_visible[{vidx}]"),
                        format!(
                            "invalid selector visibility reference: unknown entity {:?}",
                            id
                        ),
                    ));
                }
            }
            for (vidx, id) in source.requires_any_visible.iter().enumerate() {
                if !world.entity_kinds.contains_key(id.as_str()) {
                    return Err(TextCompileError::at(
                        format!("{base}.requires_any_visible[{vidx}]"),
                        format!(
                            "invalid selector visibility reference: unknown entity {:?}",
                            id
                        ),
                    ));
                }
            }
            let required: BTreeSet<String> = source.requires_visible.into_iter().collect();
            let required_any: BTreeSet<String> = source.requires_any_visible.into_iter().collect();
            if required.len() + required_any.len() > MAX_REFERENCES {
                return Err(TextCompileError::at(
                    &base,
                    format!(
                        "invalid selector visibility references: {} exceeds limit {}",
                        required.len() + required_any.len(),
                        MAX_REFERENCES
                    ),
                ));
            }

            let mut cases = Vec::with_capacity(source.cases.len());
            let mut seen_labels = BTreeSet::new();
            for (cidx, c) in source.cases.into_iter().enumerate() {
                let cpath = format!("{base}.cases[{cidx}]");
                if c.label.is_empty() || c.display.is_empty() {
                    return Err(TextCompileError::at(
                        &cpath,
                        "selector case requires non-empty label and display",
                    ));
                }
                if !seen_labels.insert(c.label.clone()) {
                    return Err(TextCompileError::at(
                        format!("{cpath}.label"),
                        format!("selector contains duplicate case label {:?}", c.label),
                    ));
                }
                let matcher = match (c.active_values.is_empty(), c.inactive_values.is_empty()) {
                    (false, true) => ValueMatch::ActiveIn(c.active_values.into_iter().collect()),
                    (true, false) => ValueMatch::NotIn(c.inactive_values.into_iter().collect()),
                    _ => {
                        return Err(TextCompileError::at(
                            &cpath,
                            "selector case must specify either active_values or inactive_values",
                        ));
                    }
                };
                let params = world
                    .action_params
                    .get(c.action_id.as_str())
                    .ok_or_else(|| {
                        TextCompileError::at(
                            format!("{cpath}.action_id"),
                            format!("selector case references unknown action {:?}", c.action_id),
                        )
                    })?;
                if c.bindings.len() != params.len() || c.bindings.len() > MAX_REFERENCES {
                    return Err(TextCompileError::at(
                        format!("{cpath}.bindings"),
                        format!(
                            "selector case binding count mismatch for action {:?}: got {}, expected {}",
                            c.action_id,
                            c.bindings.len(),
                            params.len()
                        ),
                    ));
                }
                let mut case_req = BTreeSet::new();
                for (param, entity) in &c.bindings {
                    let expected = params.get(param).ok_or_else(|| {
                        TextCompileError::at(
                            format!("{cpath}.bindings.{param}"),
                            format!(
                                "selector case unknown parameter {:?} on action {:?}",
                                param, c.action_id
                            ),
                        )
                    })?;
                    if world.entity_kinds.get(entity.as_str()) != Some(expected) {
                        return Err(TextCompileError::at(
                            format!("{cpath}.bindings.{param}"),
                            format!(
                                "selector case binding kind mismatch: entity {:?} is {:?}, expected {:?}",
                                entity,
                                world.entity_kinds.get(entity.as_str()),
                                expected
                            ),
                        ));
                    }
                    case_req.insert(entity.clone());
                }
                for (ridx, id) in c.requires_visible.into_iter().enumerate() {
                    if !world.entity_kinds.contains_key(id.as_str()) {
                        return Err(TextCompileError::at(
                            format!("{cpath}.requires_visible[{ridx}]"),
                            format!("selector case unknown visibility reference {:?}", id),
                        ));
                    }
                    case_req.insert(id);
                }
                if case_req.len() > MAX_REFERENCES {
                    return Err(TextCompileError::at(
                        format!("{cpath}.requires_visible"),
                        format!(
                            "selector case visibility reference limit exceeded ({} > {})",
                            case_req.len(),
                            MAX_REFERENCES
                        ),
                    ));
                }
                cases.push(SelectorCase {
                    label: c.label,
                    matcher,
                    display: c.display,
                    event: Event::PlayerAction {
                        action_id: c.action_id,
                        bindings: c.bindings,
                    },
                    required: case_req,
                });
            }

            let compiled = CompiledSelector {
                view: source.view,
                section_titles: source.section_titles,
                cases,
                none_lines: source.none_lines,
                many_lines: source.many_lines,
                required,
                required_any,
                fallback: source.fallback,
            };

            for phrase in phrases {
                stats.compiled_selectors += 1;
                if stats.compiled_selectors > MAX_COMPILED_SELECTORS {
                    return Err(TextCompileError::at(
                        &base,
                        format!(
                            "compiled selector limit exceeded (limit {})",
                            MAX_COMPILED_SELECTORS
                        ),
                    ));
                }
                let bucket = exact.entry(phrase).or_default();
                if bucket.len() >= MAX_ROUTES_PER_PHRASE {
                    return Err(TextCompileError::at(
                        &base,
                        format!(
                            "selector per-phrase limit exceeded (limit {})",
                            MAX_ROUTES_PER_PHRASE
                        ),
                    ));
                }
                bucket.push(compiled.clone());
            }
        }

        for bucket in exact.values_mut() {
            bucket.sort_by_key(|s| s.fallback);
        }

        Ok((Self { exact }, stats))
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct DiagnosticSource {
    #[serde(default)]
    template: Option<String>,
    #[serde(default)]
    templates: Vec<String>,
    #[serde(default)]
    slots: BTreeMap<String, SlotSpec>,
    lines: Vec<String>,
    #[serde(default)]
    requires_visible: Vec<String>,
    #[serde(default)]
    requires_any_visible: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum CaptureArity {
    OneOrMore,
    ExactOne,
}

impl CaptureArity {
    fn matches(&self, len: usize) -> bool {
        match self {
            Self::OneOrMore => len >= 1,
            Self::ExactOne => len == 1,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum ParsedDiagSlot {
    Entity(String),
    Capture { name: String, arity: CaptureArity },
}

impl ParsedDiagSlot {
    fn base_name(&self) -> &str {
        match self {
            Self::Entity(name) | Self::Capture { name, .. } => name.as_str(),
        }
    }

    fn is_capture(&self) -> bool {
        matches!(self, Self::Capture { .. })
    }
}

fn parse_diag_slot_token(raw: &str) -> Result<ParsedDiagSlot, String> {
    if let Some(rest) = raw.strip_prefix('*') {
        let (name, arity) = if let Some((head, modifier)) = rest.split_once(':') {
            if modifier != "word" {
                return Err(format!(
                    "unsupported capture modifier {modifier:?} in {{{raw}}} (only \":word\" is supported)"
                ));
            }
            (head, CaptureArity::ExactOne)
        } else {
            (rest, CaptureArity::OneOrMore)
        };
        if name.is_empty() || has_template_syntax(name) || name.contains(['*', ':']) {
            return Err(format!(
                "diagnostic contains invalid {{*capture}} slot {raw:?}"
            ));
        }
        Ok(ParsedDiagSlot::Capture {
            name: name.to_owned(),
            arity,
        })
    } else {
        if raw.is_empty() || has_template_syntax(raw) || raw.contains(':') {
            return Err(format!("diagnostic contains invalid entity slot {raw:?}"));
        }
        Ok(ParsedDiagSlot::Entity(raw.to_owned()))
    }
}

#[derive(Clone)]
enum DiagSlot {
    Entity(Slot),
    Capture { name: String, arity: CaptureArity },
}

#[derive(Clone)]
enum DiagPiece {
    Literal(String),
    Group(Arc<Vec<Vec<String>>>),
}

#[derive(Clone)]
enum RawDiagToken {
    Literal(String),
    Group(Arc<Vec<Vec<String>>>),
    Slot(String),
}

struct CompiledDiagnostic {
    slots: Vec<DiagSlot>,
    segments: Vec<Vec<DiagPiece>>,
    lines: Vec<String>,
    required: BTreeSet<String>,
    required_any: BTreeSet<String>,
}

pub(super) struct CompiledDiagnostics {
    // Compact diagnostic rules (phrase groups matched directly without Cartesian expansion).
    rules: Vec<CompiledDiagnostic>,
    // Literal-first rule indices by first token, preserving authored priority order.
    by_first: BTreeMap<String, Vec<usize>>,
    // Capture-first rule indices, evaluated strictly after literal-first diagnostics.
    capture_first: Vec<usize>,
}

fn expand_compact_diagnostic(
    raw: &str,
    groups: &BTreeMap<String, Arc<Vec<Vec<String>>>>,
    effective_budget: usize,
) -> Result<(Vec<Vec<RawDiagToken>>, usize), String> {
    let norm = normalise(raw).ok_or_else(|| "invalid diagnostic template".to_owned())?;
    let mut group_refs = 0usize;
    let mut optionals = 0usize;
    let mut effective = 1usize;
    let mut acc: Vec<Vec<RawDiagToken>> = vec![Vec::new()];

    for word in norm.split_whitespace() {
        if let Some(name) = word.strip_prefix('{').and_then(|s| s.strip_suffix('}')) {
            if name.is_empty() || has_template_syntax(name) {
                return Err("slots must be whole tokens".to_owned());
            }
            for seq in &mut acc {
                seq.push(RawDiagToken::Slot(name.to_owned()));
            }
        } else if let Some(group_name) = word.strip_prefix('@') {
            group_refs += 1;
            if group_refs > MAX_GROUP_REFS_PER_TEMPLATE {
                return Err("too many phrase group references in template".to_owned());
            }
            let variants = groups
                .get(group_name)
                .ok_or_else(|| "unknown phrase group reference".to_owned())?;
            effective = effective
                .checked_mul(variants.len())
                .ok_or_else(|| "diagnostic template expansion overflow".to_owned())?;
            if effective > effective_budget {
                return Err("diagnostic template expansion limit exceeded".to_owned());
            }
            for seq in &mut acc {
                seq.push(RawDiagToken::Group(Arc::clone(variants)));
            }
        } else if let Some(opt) = word.strip_prefix('[').and_then(|s| s.strip_suffix(']')) {
            optionals += 1;
            if optionals > MAX_OPTIONALS_PER_TEMPLATE {
                return Err("too many optional tokens in template".to_owned());
            }
            if opt.is_empty() || has_template_syntax(opt) {
                return Err("invalid optional literal token".to_owned());
            }
            effective = effective
                .checked_mul(2)
                .ok_or_else(|| "diagnostic template expansion overflow".to_owned())?;
            if effective > effective_budget {
                return Err("diagnostic template expansion limit exceeded".to_owned());
            }
            let mut next = Vec::with_capacity(acc.len() * 2);
            for seq in acc {
                let mut with_opt = seq.clone();
                with_opt.push(RawDiagToken::Literal(opt.to_owned()));
                next.push(with_opt);
                next.push(seq);
            }
            acc = next;
        } else {
            if has_template_syntax(word) {
                return Err("slots must be whole tokens".to_owned());
            }
            for seq in &mut acc {
                seq.push(RawDiagToken::Literal(word.to_owned()));
            }
        }
    }
    Ok((acc, effective))
}

fn parse_compact_diagnostic(
    tokens: &[RawDiagToken],
) -> Result<(Vec<ParsedDiagSlot>, Vec<Vec<DiagPiece>>), String> {
    let mut segments: Vec<Vec<DiagPiece>> = vec![Vec::new()];
    let mut parsed_slots: Vec<ParsedDiagSlot> = Vec::new();
    let mut seen: BTreeSet<String> = BTreeSet::new();
    let mut max_bytes = 0usize;

    for tok in tokens {
        match tok {
            RawDiagToken::Slot(raw_name) => {
                let parsed = parse_diag_slot_token(raw_name)?;
                if parsed_slots.len() == 2 || !seen.insert(parsed.base_name().to_owned()) {
                    return Err("diagnostic must use at most two distinct slots".to_owned());
                }
                parsed_slots.push(parsed);
                segments.push(Vec::new());
            }
            RawDiagToken::Literal(word) => {
                max_bytes = max_bytes.saturating_add(word.len() + 1);
                segments
                    .last_mut()
                    .unwrap()
                    .push(DiagPiece::Literal(word.clone()));
            }
            RawDiagToken::Group(variants) => {
                let worst = variants
                    .iter()
                    .map(|v| v.iter().map(|w| w.len() + 1).sum::<usize>())
                    .max()
                    .unwrap_or(0);
                max_bytes = max_bytes.saturating_add(worst);
                segments
                    .last_mut()
                    .unwrap()
                    .push(DiagPiece::Group(Arc::clone(variants)));
            }
        }
    }
    if max_bytes > MAX_INPUT_BYTES + 1 {
        return Err("diagnostic template literal length exceeded".to_owned());
    }
    if segments[0].is_empty() {
        let starts_with_capture = parsed_slots.first().is_some_and(ParsedDiagSlot::is_capture);
        if !starts_with_capture {
            return Err(
                "diagnostic must begin with a literal, phrase group, or {*capture}".to_owned(),
            );
        }
        // Capture-first diagnostics require a real trailing anchor: at least one
        // literal/phrase-group segment or an observation-visible entity slot.
        // Capture-only templates such as `{*a:word}` or `{*a:word} {*b}` are rejected.
        let anchored = segments[1..].iter().any(|seg| !seg.is_empty())
            || parsed_slots.iter().any(|slot| !slot.is_capture());
        if !anchored {
            return Err("capture-first diagnostic must include a trailing anchor".to_owned());
        }
    } else {
        let is_reserved =
            |w: &str| w == "q" || w == "quit" || w.bytes().all(|b| b.is_ascii_digit());
        match &segments[0][0] {
            DiagPiece::Literal(w) if is_reserved(w) => {
                return Err("reserved diagnostic prefix".to_owned());
            }
            DiagPiece::Group(variants) if variants.iter().any(|v| is_reserved(&v[0])) => {
                return Err("reserved diagnostic prefix".to_owned());
            }
            _ => {}
        }
    }
    Ok((parsed_slots, segments))
}

impl CompiledDiagnostics {
    pub(super) fn compile(
        world: &WorldDecl,
        groups: &BTreeMap<String, Vec<Vec<String>>>,
        sources: Vec<DiagnosticSource>,
    ) -> Result<(Self, DiagnosticStats), TextCompileError> {
        let shared_groups: BTreeMap<String, Arc<Vec<Vec<String>>>> = groups
            .iter()
            .map(|(k, v)| (k.clone(), Arc::new(v.clone())))
            .collect();
        let mut rules: Vec<CompiledDiagnostic> = Vec::new();
        let mut by_first: BTreeMap<String, Vec<usize>> = BTreeMap::new();
        let mut capture_first: Vec<usize> = Vec::new();
        let mut stats = DiagnosticStats::default();

        for (didx, source) in sources.into_iter().enumerate() {
            let base = format!("$.diagnostics[{didx}]");
            validate_lines(&source.lines, &format!("{base}.lines"), "diagnostic lines")?;
            if source.lines.is_empty() {
                return Err(TextCompileError::at(
                    format!("{base}.lines"),
                    "diagnostic must provide non-empty lines",
                ));
            }
            let using_single = source.template.is_some();
            let raw_templates: Vec<String> = match (source.template, source.templates.is_empty()) {
                (Some(single), true) => vec![single],
                (None, false) => source.templates,
                _ => {
                    return Err(TextCompileError::at(
                        &base,
                        "diagnostic must specify either template or non-empty templates",
                    ));
                }
            };

            let mut compact_all: Vec<(usize, Vec<RawDiagToken>)> = Vec::new();
            let mut effective_total = 0usize;
            for (tidx, raw) in raw_templates.iter().enumerate() {
                let tpath = if using_single {
                    format!("{base}.template")
                } else {
                    format!("{base}.templates[{tidx}]")
                };
                let remaining = MAX_EXPANDED_PER_DIAGNOSTIC.saturating_sub(effective_total);
                if remaining == 0 {
                    return Err(TextCompileError::at(
                        tpath,
                        format!(
                            "diagnostic template expansion limit exceeded (effective limit {})",
                            MAX_EXPANDED_PER_DIAGNOSTIC
                        ),
                    ));
                }
                let (part, eff) = expand_compact_diagnostic(raw, &shared_groups, remaining)
                    .map_err(|msg| TextCompileError::at(tpath, msg))?;
                effective_total += eff;
                for seq in part {
                    compact_all.push((tidx, seq));
                }
            }
            stats.max_effective_expansion = stats.max_effective_expansion.max(effective_total);
            stats.total_effective_variants = stats
                .total_effective_variants
                .saturating_add(effective_total);

            let mut parsed_variants = Vec::with_capacity(compact_all.len());
            let mut canonical_slots: Option<Vec<ParsedDiagSlot>> = None;
            for (tidx, tokens) in &compact_all {
                let tpath = if using_single {
                    format!("{base}.template")
                } else {
                    format!("{base}.templates[{tidx}]")
                };
                let (slot_defs, segments) = parse_compact_diagnostic(tokens)
                    .map_err(|msg| TextCompileError::at(&tpath, msg))?;
                if let Some(expected) = &canonical_slots {
                    if *expected != slot_defs {
                        return Err(TextCompileError::at(
                            tpath,
                            format!(
                                "all templates in a diagnostic must use the same slots (expected {expected:?}, got {slot_defs:?})"
                            ),
                        ));
                    }
                } else {
                    canonical_slots = Some(slot_defs);
                }
                parsed_variants.push((tidx, segments));
            }
            let parsed_slot_defs = canonical_slots.unwrap_or_default();

            let mut compiled_slots = Vec::with_capacity(parsed_slot_defs.len());
            let mut used_entity_slots = BTreeSet::new();
            for slot_def in &parsed_slot_defs {
                match slot_def {
                    ParsedDiagSlot::Capture { name, arity } => {
                        let star_key = format!("*{name}");
                        let word_key = format!("*{name}:word");
                        if source.slots.contains_key(name)
                            || source.slots.contains_key(&star_key)
                            || source.slots.contains_key(&word_key)
                        {
                            return Err(TextCompileError::at(
                                format!("{base}.slots.{name}"),
                                "capture slot must not appear in entity slots specification",
                            ));
                        }
                        compiled_slots.push(DiagSlot::Capture {
                            name: name.clone(),
                            arity: arity.clone(),
                        });
                    }
                    ParsedDiagSlot::Entity(raw_name) => {
                        let spath = format!("{base}.slots.{raw_name}");
                        let Some(spec) = source
                            .slots
                            .get(raw_name)
                            .filter(|s| !s.allow.is_empty() && s.exclude.is_empty())
                        else {
                            return Err(TextCompileError::at(
                                spath,
                                "diagnostic entity slot must declare a non-empty allowlist (and no exclude)",
                            ));
                        };
                        let scope = validate_slot_scope(
                            spec.scope.as_ref(),
                            world,
                            &format!("{spath}.scope"),
                        )?;
                        let mut set = BTreeSet::new();
                        for (aidx, id) in spec.allow.iter().enumerate() {
                            if !world.entity_kinds.contains_key(id.as_str()) {
                                return Err(TextCompileError::at(
                                    format!("{spath}.allow[{aidx}]"),
                                    format!("diagnostic slot references unknown entity {:?}", id),
                                ));
                            }
                            set.insert(id.clone());
                        }
                        used_entity_slots.insert(raw_name.clone());
                        compiled_slots.push(DiagSlot::Entity(Slot {
                            name: raw_name.clone(),
                            kind: None,
                            filter: SlotFilter::Allow(set),
                            scope,
                        }));
                    }
                }
            }
            for key in source.slots.keys() {
                if !used_entity_slots.contains(key) {
                    return Err(TextCompileError::at(
                        format!("{base}.slots.{key}"),
                        format!(
                            "diagnostic slot specification references unused slot {:?}",
                            key
                        ),
                    ));
                }
            }

            for (vidx, id) in source.requires_visible.iter().enumerate() {
                if !world.entity_kinds.contains_key(id.as_str()) {
                    return Err(TextCompileError::at(
                        format!("{base}.requires_visible[{vidx}]"),
                        format!(
                            "invalid diagnostic visibility reference: unknown entity {:?}",
                            id
                        ),
                    ));
                }
            }
            for (vidx, id) in source.requires_any_visible.iter().enumerate() {
                if !world.entity_kinds.contains_key(id.as_str()) {
                    return Err(TextCompileError::at(
                        format!("{base}.requires_any_visible[{vidx}]"),
                        format!(
                            "invalid diagnostic visibility reference: unknown entity {:?}",
                            id
                        ),
                    ));
                }
            }
            let required: BTreeSet<String> = source.requires_visible.into_iter().collect();
            let required_any: BTreeSet<String> = source.requires_any_visible.into_iter().collect();
            if required.len() + required_any.len() + used_entity_slots.len() > MAX_REFERENCES {
                return Err(TextCompileError::at(
                    &base,
                    format!(
                        "invalid diagnostic visibility references: {} exceeds limit {}",
                        required.len() + required_any.len() + used_entity_slots.len(),
                        MAX_REFERENCES
                    ),
                ));
            }

            let both_unbounded_captures = compiled_slots.len() == 2
                && matches!(
                    (&compiled_slots[0], &compiled_slots[1]),
                    (
                        DiagSlot::Capture {
                            arity: CaptureArity::OneOrMore,
                            ..
                        },
                        DiagSlot::Capture {
                            arity: CaptureArity::OneOrMore,
                            ..
                        }
                    )
                );
            for (tidx, segments) in parsed_variants {
                let tpath = if using_single {
                    format!("{base}.template")
                } else {
                    format!("{base}.templates[{tidx}]")
                };
                if both_unbounded_captures && segments[1].is_empty() {
                    return Err(TextCompileError::at(
                        tpath,
                        "two {*capture} slots in a diagnostic must be separated by a literal or phrase group",
                    ));
                }
                if rules.len() >= MAX_COMPILED_DIAGNOSTICS {
                    return Err(TextCompileError::at(
                        &base,
                        format!(
                            "compiled diagnostic limit exceeded (limit {})",
                            MAX_COMPILED_DIAGNOSTICS
                        ),
                    ));
                }
                let rule_idx = rules.len();
                if segments[0].is_empty() {
                    if capture_first.len() >= MAX_CAPTURE_FIRST_DIAGNOSTICS {
                        return Err(TextCompileError::at(
                            tpath,
                            format!(
                                "capture-first diagnostic limit exceeded (limit {})",
                                MAX_CAPTURE_FIRST_DIAGNOSTICS
                            ),
                        ));
                    }
                    capture_first.push(rule_idx);
                } else {
                    let mut first_words = BTreeSet::new();
                    match &segments[0][0] {
                        DiagPiece::Literal(w) => {
                            first_words.insert(w.clone());
                        }
                        DiagPiece::Group(variants) => {
                            for v in variants.iter() {
                                first_words.insert(v[0].clone());
                            }
                        }
                    }
                    for first in first_words {
                        stats.index_refs += 1;
                        if stats.index_refs > MAX_DIAGNOSTIC_INDEX_REFS {
                            return Err(TextCompileError::at(
                                &base,
                                format!(
                                    "diagnostic index reference limit exceeded (limit {})",
                                    MAX_DIAGNOSTIC_INDEX_REFS
                                ),
                            ));
                        }
                        by_first.entry(first).or_default().push(rule_idx);
                    }
                }
                rules.push(CompiledDiagnostic {
                    slots: compiled_slots.clone(),
                    segments,
                    lines: source.lines.clone(),
                    required: required.clone(),
                    required_any: required_any.clone(),
                });
            }
        }

        stats.compiled_diagnostics = rules.len();
        stats.capture_first_diagnostics = capture_first.len();
        Ok((
            Self {
                rules,
                by_first,
                capture_first,
            },
            stats,
        ))
    }

    /// Evaluate fallback diagnostics ONLY after all actions, reads, and selectors
    /// yielded `Unknown`. Literal-first diagnostics always take priority over
    /// capture-first diagnostics. Slots echo only the player's own normalized input
    /// tokens and never probe hidden entities.
    pub(super) fn resolve(
        &self,
        words: &[&str],
        nouns: &BTreeMap<String, BTreeMap<String, String>>,
        visible: &ObservedVisibility<'_>,
        work: &mut usize,
    ) -> Result<Option<Vec<String>>, ()> {
        if let Some(candidates) = words.first().and_then(|w| self.by_first.get(*w)) {
            for &idx in candidates {
                if let Some(lines) =
                    match_diagnostic(&self.rules[idx], words, nouns, visible, work)?
                {
                    return Ok(Some(lines));
                }
            }
        }
        for &idx in &self.capture_first {
            if let Some(lines) = match_diagnostic(&self.rules[idx], words, nouns, visible, work)? {
                return Ok(Some(lines));
            }
        }
        Ok(None)
    }
}

fn match_segment_prefix(
    words: &[&str],
    start: usize,
    pieces: &[DiagPiece],
    work: &mut usize,
) -> Result<Vec<usize>, ()> {
    let mut positions = vec![start];
    for piece in pieces {
        let mut next = Vec::new();
        for pos in positions {
            match piece {
                DiagPiece::Literal(lit) => {
                    charge(work, 1)?;
                    if words.get(pos).is_some_and(|w| *w == lit.as_str())
                        && !next.contains(&(pos + 1))
                    {
                        next.push(pos + 1);
                    }
                }
                DiagPiece::Group(variants) => {
                    for variant in variants.iter() {
                        charge(work, 1)?;
                        if token_slice_matches(words, pos, variant) {
                            let end = pos + variant.len();
                            if !next.contains(&end) {
                                next.push(end);
                            }
                        }
                    }
                }
            }
        }
        if next.is_empty() {
            return Ok(Vec::new());
        }
        positions = next;
    }
    Ok(positions)
}

fn match_segment_exact(words: &[&str], pieces: &[DiagPiece], work: &mut usize) -> Result<bool, ()> {
    let ends = match_segment_prefix(words, 0, pieces, work)?;
    Ok(ends.contains(&words.len()))
}

fn match_segment_suffix_starts(
    words: &[&str],
    min_start: usize,
    pieces: &[DiagPiece],
    work: &mut usize,
) -> Result<Vec<usize>, ()> {
    if pieces.is_empty() {
        return Ok(if min_start <= words.len() {
            vec![words.len()]
        } else {
            Vec::new()
        });
    }
    let mut starts = Vec::new();
    for pos in min_start..words.len() {
        charge(work, 1)?;
        if match_segment_exact(&words[pos..], pieces, work)? {
            starts.push(pos);
        }
    }
    Ok(starts)
}

fn match_diagnostic(
    diag: &CompiledDiagnostic,
    words: &[&str],
    nouns: &BTreeMap<String, BTreeMap<String, String>>,
    visible: &ObservedVisibility<'_>,
    work: &mut usize,
) -> Result<Option<Vec<String>>, ()> {
    charge(work, 1 + words.len())?;
    if !visibility_ok(&diag.required, &diag.required_any, &visible.all) {
        return Ok(None);
    }
    if diag.slots.is_empty() {
        return if match_segment_exact(words, &diag.segments[0], work)? {
            Ok(Some(diag.lines.clone()))
        } else {
            Ok(None)
        };
    }

    let starts = if diag.segments[0].is_empty() {
        vec![0]
    } else {
        match_segment_prefix(words, 0, &diag.segments[0], work)?
    };
    if starts.is_empty() {
        return Ok(None);
    }

    if diag.slots.len() == 1 {
        for s in starts {
            let ends = match_segment_suffix_starts(words, s + 1, &diag.segments[1], work)?;
            for e in ends {
                if e <= s {
                    continue;
                }
                let middle = &words[s..e];
                match &diag.slots[0] {
                    DiagSlot::Capture { name, arity } => {
                        if arity.matches(middle.len()) {
                            let captured = middle.join(" ");
                            return Ok(Some(interpolate_bindings(
                                &diag.lines,
                                &[(name.as_str(), captured.as_str())],
                            )));
                        }
                    }
                    DiagSlot::Entity(slot) => {
                        if has_visible_entity(nouns, middle, slot, visible, work)? {
                            let typed = middle.join(" ");
                            return Ok(Some(interpolate_bindings(
                                &diag.lines,
                                &[(slot.name.as_str(), typed.as_str())],
                            )));
                        }
                    }
                }
            }
        }
        return Ok(None);
    }

    for s0 in starts {
        let ends = match_segment_suffix_starts(words, s0 + 2, &diag.segments[2], work)?;
        for e1 in ends {
            if e1 < s0 + 2 {
                continue;
            }
            for split in (s0 + 1)..e1 {
                charge(work, 1)?;
                let mid_ends = if diag.segments[1].is_empty() {
                    vec![split]
                } else {
                    match_segment_prefix(words, split, &diag.segments[1], work)?
                };
                for s1 in mid_ends {
                    if s1 >= e1 {
                        continue;
                    }
                    let lhs = &words[s0..split];
                    let rhs = &words[s1..e1];
                    match (&diag.slots[0], &diag.slots[1]) {
                        (DiagSlot::Entity(slot), DiagSlot::Capture { name, arity }) => {
                            if arity.matches(rhs.len())
                                && has_visible_entity(nouns, lhs, slot, visible, work)?
                            {
                                let left = lhs.join(" ");
                                let right = rhs.join(" ");
                                return Ok(Some(interpolate_bindings(
                                    &diag.lines,
                                    &[
                                        (slot.name.as_str(), left.as_str()),
                                        (name.as_str(), right.as_str()),
                                    ],
                                )));
                            }
                        }
                        (DiagSlot::Capture { name, arity }, DiagSlot::Entity(slot)) => {
                            if arity.matches(lhs.len())
                                && has_visible_entity(nouns, rhs, slot, visible, work)?
                            {
                                let left = lhs.join(" ");
                                let right = rhs.join(" ");
                                return Ok(Some(interpolate_bindings(
                                    &diag.lines,
                                    &[
                                        (name.as_str(), left.as_str()),
                                        (slot.name.as_str(), right.as_str()),
                                    ],
                                )));
                            }
                        }
                        (DiagSlot::Entity(s0_slot), DiagSlot::Entity(s1_slot)) => {
                            if has_visible_entity(nouns, lhs, s0_slot, visible, work)?
                                && has_visible_entity(nouns, rhs, s1_slot, visible, work)?
                            {
                                let left = lhs.join(" ");
                                let right = rhs.join(" ");
                                return Ok(Some(interpolate_bindings(
                                    &diag.lines,
                                    &[
                                        (s0_slot.name.as_str(), left.as_str()),
                                        (s1_slot.name.as_str(), right.as_str()),
                                    ],
                                )));
                            }
                        }
                        (
                            DiagSlot::Capture {
                                name: n0,
                                arity: a0,
                            },
                            DiagSlot::Capture {
                                name: n1,
                                arity: a1,
                            },
                        ) => {
                            if a0.matches(lhs.len()) && a1.matches(rhs.len()) {
                                let left = lhs.join(" ");
                                let right = rhs.join(" ");
                                return Ok(Some(interpolate_bindings(
                                    &diag.lines,
                                    &[(n0.as_str(), left.as_str()), (n1.as_str(), right.as_str())],
                                )));
                            }
                        }
                    }
                }
            }
        }
    }
    Ok(None)
}

fn has_visible_entity(
    nouns: &BTreeMap<String, BTreeMap<String, String>>,
    words: &[&str],
    slot: &Slot,
    visible: &ObservedVisibility<'_>,
    work: &mut usize,
) -> Result<bool, ()> {
    let Some(pool) = visible.for_slot(slot.scope.as_ref()) else {
        charge(work, 1)?;
        return Ok(false);
    };
    charge(work, pool.len() + 1)?;
    let phrase = words.join(" ");
    let Some(entries) = nouns.get(&phrase) else {
        return Ok(false);
    };
    Ok(pool
        .iter()
        .any(|id| entries.contains_key(*id) && slot.filter.permits(id)))
}

// Single-pass simultaneous placeholder interpolation: player-typed values are never
// re-scanned as template placeholders and internal entity IDs are never exposed.
fn interpolate_bindings(lines: &[String], bindings: &[(&str, &str)]) -> Vec<String> {
    lines
        .iter()
        .map(|line| {
            let mut out = String::with_capacity(line.len());
            let mut rest = line.as_str();
            while let Some(open) = rest.find('{') {
                out.push_str(&rest[..open]);
                let after = &rest[open + 1..];
                if let Some(close) = after.find('}') {
                    let key = &after[..close];
                    if !key.contains('{')
                        && let Some((_, val)) = bindings.iter().find(|(k, _)| *k == key)
                    {
                        out.push_str(val);
                        rest = &after[close + 1..];
                        continue;
                    }
                }
                out.push('{');
                rest = after;
            }
            out.push_str(rest);
            out
        })
        .collect()
}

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
    fn interpreter_selectors_and_diagnostics_cover_errata_g5_g6_g7() {
        let raw = include_bytes!("../../../../fixtures/errata/world.json");
        let sidecar = json!({
            "schema_version": "thinkbrain-text-exp-1",
            "world_id": "errata_clerk",
            "phrases": {
                "bridge": ["bridge", "rec-101"]
            },
            "lexicon": [
                {"entity": "folio_409", "phrases": ["folio", "folio 409"]}
            ],
            "patterns": [
                {"template": "take {item}", "action_id": "take"}
            ],
            "routes": [
                {"phrase": "amend bridge to sound", "action_id": "rec101_draft_sound"},
                {"phrase": "amend sluice to open", "action_id": "rec102_draft_open"},
                {"phrase": "stamp bridge", "action_id": "rec101_commit"},
                {"phrase": "stamp sluice", "action_id": "rec102_commit"}
            ],
            "selectors": [
                {
                    "template": "stamp",
                    "view": "pending",
                    "section_titles": ["Pending drafts"],
                    "cases": [
                        {
                            "label": "REC-101",
                            "inactive_values": ["none", ""],
                            "display": "REC-101",
                            "action_id": "rec101_commit"
                        },
                        {
                            "label": "REC-102",
                            "inactive_values": ["none", ""],
                            "display": "REC-102",
                            "action_id": "rec102_commit"
                        }
                    ],
                    "none_lines": ["There are no pending drafts to stamp."],
                    "many_lines": [
                        "Multiple drafts are waiting. Specify which record to stamp, e.g. 'stamp bridge'.",
                        "Pending drafts: {matches}."
                    ]
                }
            ],
            "diagnostics": [
                {
                    "template": "amend @bridge to {*value}",
                    "lines": ["'{value}' is not a valid setting for REC-101 (Millrace Bridge Load Rating). Valid values: CONDEMNED, SOUND, REDACTED."]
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
                "opening_lines": ["=== THE ERRATA CLERK ===", "Welcome to Oakhaven."],
                "ended_by_id": {
                    "ending_quiet_rescue": [
                        "ENDING IV — THE QUIET RESCUE.",
                        "Midnight has already struck in Oakhaven."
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
            adapter.resolve("amend bridge to purple", &obs0),
            Resolution::Display(vec![
                "'purple' is not a valid setting for REC-101 (Millrace Bridge Load Rating). Valid values: CONDEMNED, SOUND, REDACTED.".to_owned()
            ])
        );
        // Incomplete command diagnostic.
        assert_eq!(
            adapter.resolve("amend", &obs0),
            Resolution::Display(vec![
                "Amend which record? Try 'amend <record> to <value>'.".to_owned()
            ])
        );
        // Unknown target diagnostic (while visible `take folio` still resolves to real action!).
        assert!(matches!(
            adapter.resolve("take folio", &obs0),
            Resolution::Event(Event::PlayerAction { action_id, .. }) if action_id == "take"
        ));
        assert_eq!(
            adapter.resolve("take notebook", &obs0),
            Resolution::Display(vec!["There is no notebook here.".to_owned()])
        );

        // 1 pending draft -> bare `stamp` dispatches `rec101_commit`!
        let Resolution::Event(ev1) = adapter.resolve("amend bridge to sound", &obs0) else {
            panic!("expected rec101_draft_sound");
        };
        assert!(matches!(session.step(ev1), StepOutcome::Committed { .. }));
        let obs1 = session.observe().unwrap();
        assert_eq!(
            adapter.resolve("stamp", &obs1),
            Resolution::Event(Event::PlayerAction {
                action_id: "rec101_commit".to_owned(),
                bindings: BTreeMap::new(),
            })
        );

        // 2 pending drafts -> bare `stamp` returns clarification listing both observed drafts!
        let Resolution::Event(ev2) = adapter.resolve("amend sluice to open", &obs1) else {
            panic!("expected rec102_draft_open");
        };
        assert!(matches!(session.step(ev2), StepOutcome::Committed { .. }));
        let obs2 = session.observe().unwrap();
        assert_eq!(
            adapter.resolve("stamp", &obs2),
            Resolution::Display(vec![
                "Multiple drafts are waiting. Specify which record to stamp, e.g. 'stamp bridge'."
                    .to_owned(),
                "Pending drafts: REC-101, REC-102.".to_owned(),
            ])
        );

        // G6 opening lines + G7 bare refusal prefix in play() loop!
        let mut s_play = Session::new(compile_world_bytes(raw).unwrap(), 101);
        let mut input = Cursor::new(b"stamp bridge\nq\n".as_slice());
        let mut out = Vec::new();
        let code = play(&mut input, &mut out, &mut s_play, &adapter).unwrap();
        assert_eq!(code, std::process::ExitCode::SUCCESS);
        let rendered = String::from_utf8(out).unwrap();
        assert!(rendered.contains("=== THE ERRATA CLERK ==="));
        assert!(rendered.contains("Welcome to Oakhaven."));
        assert!(!rendered.contains("Not completed: "));
    }

    #[test]
    fn interpreter_post_ending_reminder_and_non_disclosure_invariants() {
        let raw = curiosity_core();
        let sidecar = json!({
            "schema_version": "thinkbrain-text-exp-1",
            "world_id": "curiosity_workshop",
            "lexicon": [
                {"entity": "bartender", "phrases": ["bartender"]},
                {"entity": "hidden_item", "phrases": ["relic"]}
            ],
            "patterns": [
                {"template": "drink {target}", "action_id": "drink_bartender"}
            ],
            "diagnostics": [
                {
                    "template": "drink {who} with {*extra}",
                    "slots": {"who": {"allow": ["hidden_item"]}},
                    "lines": ["Hidden entity must never match {extra}."]
                },
                {
                    "template": "drink {*target}",
                    "lines": ["Nothing named '{target}' is drinkable here."]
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
            adapter.resolve("drink relic with ice", &obs),
            Resolution::Display(vec![
                "Nothing named 'relic with ice' is drinkable here.".to_owned()
            ])
        );
        assert_eq!(
            adapter.resolve("drink unicorn with ice", &obs),
            Resolution::Display(vec![
                "Nothing named 'unicorn with ice' is drinkable here.".to_owned()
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
                "cases": [{"label": "a", "inactive_values": ["none"], "display": "A", "action_id": "inspect_sign"}],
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
                    "action_id": "inspect_sign"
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
        use super::MAX_SECTION_FILTERS;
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
        assert!(make_selector(at_limit, vec![case("flag", "inspect_sign")]).is_ok());
        let over_limit: Vec<String> = (0..=MAX_SECTION_FILTERS).map(|i| format!("s{i}")).collect();
        let err = make_selector(over_limit, vec![case("flag", "inspect_sign")])
            .err()
            .unwrap();
        assert!(
            err.contains("section filter limit"),
            "unexpected err: {err}"
        );

        // Duplicate selector case labels rejected at compile time.
        let dup_err = make_selector(
            vec!["Flags".to_owned()],
            vec![case("flag", "inspect_sign"), case("flag", "count_stones")],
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
                case("flag_a", "inspect_sign"),
                case("flag_b", "count_stones"),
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
                action_id: "inspect_sign".to_owned(),
                bindings: BTreeMap::new(),
            })
        );

        // Exact MAX_MATCH_WORK (16_384) boundary for a 1-case selector on a 1-section view:
        // existing section (2) + Flags section (2) + exact selector (1) + case (1) +
        // entries + none_lines (1) = entries + 7 -> 16_377 succeeds, 16_378 aborts.
        let single = make_selector(
            vec!["Flags".to_owned()],
            vec![case("flag_a", "inspect_sign")],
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
                "maren": ["maren", "cartographer", "maren voss"],
                "verbs": (0..64).map(|i| format!("verb{i}")).collect::<Vec<_>>()
            },
            "lexicon": [
                {"entity": "bartender", "phrases": ["bartender", "publican"]},
                {"entity": "hidden_item", "phrases": ["relic"]}
            ],
            "patterns": [
                {"template": "drink {target}", "action_id": "drink_bartender"}
            ],
            "diagnostics": [
                // Capture-first declared BEFORE literal-first to verify literal-first still wins!
                {
                    "template": "{*verb} {who}",
                    "slots": {"who": {"allow": ["bartender", "hidden_item"]}},
                    "lines": ["Nothing happens when you {verb} {who}."]
                },
                {
                    "template": "{*verb} @maren",
                    "lines": ["There is no Maren here (tried '{verb}')."]
                },
                {
                    "template": "greet @maren",
                    "lines": ["Literal-first greeting beat capture-first."]
                },
                {
                    "template": "@verbs {who}",
                    "slots": {"who": {"allow": ["bartender"]}},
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
            adapter.resolve("drink bartender", &obs),
            Resolution::Event(Event::PlayerAction { action_id, .. }) if action_id == "drink_bartender"
        ));
        // 2. Literal-first diagnostic beats capture-first diagnostic even when declared later!
        assert_eq!(
            adapter.resolve("greet maren voss", &obs),
            Resolution::Display(vec![
                "Literal-first greeting beat capture-first.".to_owned()
            ])
        );
        // 3. Capture-first with phrase-group anchor matches any verb!
        assert_eq!(
            adapter.resolve("kick the cartographer", &obs),
            Resolution::Display(vec![
                "There is no Maren here (tried 'kick the').".to_owned()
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
            adapter.resolve("verb63 bartender", &obs),
            Resolution::Display(vec!["Compact group matched bartender.".to_owned()])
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
                        json!({"who": {"allow": ["bartender"]}})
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
                {"entity": "bartender", "phrases": ["bartender"]},
                {"entity": "hidden_item", "phrases": ["secret"]}
            ],
            "patterns": [
                {"template": "drink {target}", "action_id": "drink_bartender"}
            ],
            "diagnostics": [
                {"template": "@xref {*only:word}", "lines": ["Usage: xref A B (got '{only}')."]},
                {"template": "@xref {*lhs} @conn {*rhs}", "lines": ["Connector unknown '{lhs}' vs '{rhs}'."]},
                {"template": "@xref {*lhs:word} {*rest}", "lines": ["Unknown left '{lhs}' before '{rest}'."]},
                {"template": "pair {*a:word} {*b:word}", "lines": ["Two words: {a} | {b}"]},
                {"template": "tail {*lead} {*last:word}", "lines": ["Lead '{lead}' + last '{last}'"]},
                {"template": "{*verb:word} {who}", "slots": {"who": {"allow": ["bartender", "hidden_item"]}}, "lines": ["One-word verb '{verb}' on {who}."]}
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
            adapter.resolve("poke bartender", &obs),
            Resolution::Display(vec!["One-word verb 'poke' on bartender.".to_owned()])
        );
        assert_eq!(
            adapter.resolve("gently poke bartender", &obs),
            Resolution::Unknown
        );
        assert!(matches!(
            adapter.resolve("drink bartender", &obs),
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
                        json!({"who": {"allow": ["bartender"]}})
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
}
