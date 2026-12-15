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
            if word.contains('[') || word.contains(']') {
                return Err("optional literals must be single whole tokens, e.g. [the]".to_owned());
            }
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
