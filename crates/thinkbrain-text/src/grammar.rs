//! Bounded creator-side compositional grammar. No Core or debug-state dependency.
use super::interpreter::{
    CompiledDiagnostics, CompiledSelectors, DiagnosticSource, DiagnosticStats, SelectorSource,
    SelectorStats,
};
use super::scribe::{CompiledReads, ReadSource, ReadStats};
use super::{
    MAX_INPUT_BYTES, MAX_REFERENCES, MAX_ROUTES_PER_PHRASE, Resolution, TextCompileError,
    WorldDecl, normalise,
};
use serde::Deserialize;
use std::collections::{BTreeMap, BTreeSet};
use thinkbrain_core::{Event, Observation};

// Count pattern trials, token comparisons, visible lookup candidates, pair checks and bindings.
// Token length and string comparisons are additionally bounded by MAX_INPUT_BYTES.
// Exhaustion refuses the entire command rather than selecting a partial result.
pub(super) const MAX_MATCH_WORK: usize = 16_384;
pub(super) const MAX_PHRASE_GROUPS: usize = 256;
pub(super) const MAX_PHRASE_GROUP_VARIANTS: usize = 64;
pub(super) const MAX_GROUP_REFS_PER_TEMPLATE: usize = 2;
pub(super) const MAX_OPTIONALS_PER_TEMPLATE: usize = 2;
pub(super) const MAX_EXPANDED_TEMPLATES_PER_PATTERN: usize = 128;
pub(super) const MAX_COMPILED_PATTERNS: usize = 4_096;
pub(super) const MAX_LEXICON_ENTRIES: usize = 8_192;
pub(super) const MAX_PAIR_RULES: usize = 1_024;

#[derive(Default)]
pub(super) struct GrammarStats {
    pub(super) phrase_groups: usize,
    pub(super) max_variants_per_group: usize,
    pub(super) lexicon_entries: usize,
    pub(super) compiled_patterns_zero_slot: usize,
    pub(super) compiled_patterns_slotted: usize,
    pub(super) max_expansion_per_pattern: usize,
    pub(super) reads: ReadStats,
    pub(super) selectors: SelectorStats,
    pub(super) diagnostics: DiagnosticStats,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct NounSource {
    #[serde(default)]
    phrase: Option<String>,
    #[serde(default)]
    phrases: Vec<String>,
    entity: String,
}

#[derive(Deserialize, Clone, Debug, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub(super) struct SlotScope {
    pub(super) view: String,
    pub(super) section: String,
}

#[derive(Deserialize, Default)]
#[serde(deny_unknown_fields)]
pub(super) struct SlotSpec {
    #[serde(default)]
    pub(super) allow: Vec<String>,
    #[serde(default)]
    pub(super) exclude: Vec<String>,
    #[serde(default)]
    pub(super) scope: Option<SlotScope>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct PatternSource {
    #[serde(default)]
    template: Option<String>,
    #[serde(default)]
    templates: Vec<String>,
    action_id: String,
    #[serde(default)]
    bindings: BTreeMap<String, String>,
    #[serde(default)]
    slots: BTreeMap<String, SlotSpec>,
    #[serde(default)]
    allow_pairs: Vec<[String; 2]>,
    #[serde(default)]
    exclude_pairs: Vec<[String; 2]>,
    #[serde(default)]
    requires_visible: Vec<String>,
    #[serde(default)]
    requires_any_visible: Vec<String>,
    #[serde(default)]
    requires_advertised: bool,
    #[serde(default)]
    fallback: bool,
}

#[derive(Clone)]
pub(super) enum SlotFilter {
    Any,
    Allow(BTreeSet<String>),
    Exclude(BTreeSet<String>),
}

impl SlotFilter {
    pub(super) fn permits(&self, entity_id: &str) -> bool {
        match self {
            Self::Any => true,
            Self::Allow(set) => set.contains(entity_id),
            Self::Exclude(set) => !set.contains(entity_id),
        }
    }
}

#[derive(Clone)]
pub(super) struct Slot {
    pub(super) name: String,
    // None means match-only slot (checks visibility & allowlist, does not bind a Core param).
    pub(super) kind: Option<String>,
    pub(super) filter: SlotFilter,
    pub(super) scope: Option<SlotScope>,
}

pub(super) struct ObservedVisibility<'a> {
    pub(super) all: BTreeSet<&'a str>,
    pub(super) sections: BTreeMap<(&'a str, &'a str), BTreeSet<&'a str>>,
    pub(super) advertised: &'a [thinkbrain_core::ObservedAffordance],
}

impl<'a> ObservedVisibility<'a> {
    pub(super) fn from_observation(observation: &'a Observation) -> Self {
        let mut all = BTreeSet::new();
        let mut sections: BTreeMap<(&'a str, &'a str), BTreeSet<&'a str>> = BTreeMap::new();
        for affordance in &observation.affordances {
            all.extend(affordance.bindings.values().map(String::as_str));
        }
        for view in &observation.views {
            for section in &view.sections {
                if let thinkbrain_core::ObservedSection::EntityList { title, items } = section {
                    let entry = sections
                        .entry((view.id.as_str(), title.as_str()))
                        .or_default();
                    for item in items {
                        let id = item.entity_id.as_str();
                        all.insert(id);
                        entry.insert(id);
                    }
                }
            }
        }
        Self {
            all,
            sections,
            advertised: &observation.affordances,
        }
    }

    pub(super) fn is_advertised(
        &self,
        action_id: &str,
        bindings: &BTreeMap<String, String>,
    ) -> bool {
        self.advertised
            .iter()
            .any(|aff| aff.action_id == action_id && &aff.bindings == bindings)
    }

    pub(super) fn for_slot(&self, scope: Option<&SlotScope>) -> Option<&BTreeSet<&'a str>> {
        match scope {
            None => Some(&self.all),
            Some(sc) => self
                .sections
                .iter()
                .find_map(|((v, s), set)| (*v == sc.view && *s == sc.section).then_some(set)),
        }
    }
}

pub(super) fn validate_slot_scope(
    scope: Option<&SlotScope>,
    world: &WorldDecl,
    path: &str,
) -> Result<Option<SlotScope>, TextCompileError> {
    let Some(sc) = scope else {
        return Ok(None);
    };
    if !world.view_ids.contains(sc.view.as_str()) {
        return Err(TextCompileError::at(
            format!("{path}.view"),
            format!("slot scope references unknown view {:?}", sc.view),
        ));
    }
    if sc.section.is_empty() || sc.section.len() > MAX_INPUT_BYTES {
        return Err(TextCompileError::at(
            format!("{path}.section"),
            format!("slot scope section title is invalid (must be 1..={MAX_INPUT_BYTES} bytes)"),
        ));
    }
    Ok(Some(sc.clone()))
}

#[derive(Clone)]
enum PairFilter {
    Any,
    Allow(BTreeMap<String, BTreeSet<String>>),
    Exclude(BTreeMap<String, BTreeSet<String>>),
}

impl PairFilter {
    fn permits(&self, a: &str, b: &str) -> bool {
        match self {
            Self::Any => true,
            Self::Allow(map) => map.get(a).is_some_and(|rhs| rhs.contains(b)),
            Self::Exclude(map) => !map.get(a).is_some_and(|rhs| rhs.contains(b)),
        }
    }
}

struct ZeroSlotPattern {
    event: Event,
    required: BTreeSet<String>,
    required_any: BTreeSet<String>,
    requires_advertised: bool,
    fallback: bool,
}

struct Pattern {
    action_id: String,
    fixed_bindings: BTreeMap<String, String>,
    slots: Vec<Slot>,
    // Literal token segments before, between and after slots.
    literals: Vec<Vec<String>>,
    pair_filter: PairFilter,
    required: BTreeSet<String>,
    required_any: BTreeSet<String>,
    requires_advertised: bool,
    fallback: bool,
}

pub(super) struct Grammar {
    // Normalized noun -> entity ID -> validated kind.
    nouns: BTreeMap<String, BTreeMap<String, String>>,
    // Zero-slot expanded templates indexed by exact normalized phrase for O(log N) lookup.
    exact_patterns: BTreeMap<String, Vec<ZeroSlotPattern>>,
    // 1- or 2-slot patterns indexed by the first literal token; primary stored before fallback.
    patterns: BTreeMap<String, Vec<Pattern>>,
    // Scribe read-only observation routes.
    reads: CompiledReads,
    // Interpreter observation-driven bare-command selectors.
    selectors: CompiledSelectors,
    // Interpreter fallback diagnostics (evaluated only after Unknown).
    diagnostics: CompiledDiagnostics,
}

#[derive(Clone)]
pub(super) enum RawToken {
    Literal(String),
    Slot(String),
}

#[derive(PartialEq, Eq)]
pub(super) enum ResolvedTarget {
    Event(Event),
    Display(Vec<String>),
}

pub(super) enum MatchState {
    None,
    One(ResolvedTarget),
    Ambiguous,
}

impl MatchState {
    pub(super) fn record(&mut self, target: ResolvedTarget) -> bool {
        match self {
            Self::None => {
                *self = Self::One(target);
                false
            }
            Self::One(prev) => {
                if *prev != target {
                    *self = Self::Ambiguous;
                    true
                } else {
                    false
                }
            }
            Self::Ambiguous => true,
        }
    }

    pub(super) fn is_some(&self) -> bool {
        !matches!(self, Self::None)
    }

    pub(super) fn into_resolution(self) -> Resolution {
        match self {
            Self::None => Resolution::Unknown,
            Self::Ambiguous => Resolution::Ambiguous,
            Self::One(ResolvedTarget::Event(ev)) => Resolution::Event(ev),
            Self::One(ResolvedTarget::Display(lines)) => Resolution::Display(lines),
        }
    }
}

pub(super) fn charge(work: &mut usize, amount: usize) -> Result<(), ()> {
    *work = work.checked_add(amount).ok_or(())?;
    if *work > MAX_MATCH_WORK {
        return Err(());
    }
    Ok(())
}

fn same_tokens(words: &[&str], literal: &[String]) -> bool {
    words.len() == literal.len() && words.iter().zip(literal).all(|(a, b)| *a == b.as_str())
}

pub(super) fn token_slice_matches(words: &[&str], start: usize, literal: &[String]) -> bool {
    words
        .get(start..start + literal.len())
        .is_some_and(|slice| same_tokens(slice, literal))
}

fn is_valid_group_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 64
        && name
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_' || b == b'-')
}

pub(super) fn has_template_syntax(s: &str) -> bool {
    s.contains(['{', '}', '[', ']', '@'])
}

pub(super) fn visibility_ok(
    required: &BTreeSet<String>,
    required_any: &BTreeSet<String>,
    visible: &BTreeSet<&str>,
) -> bool {
    required.iter().all(|id| visible.contains(id.as_str()))
        && (required_any.is_empty() || required_any.iter().any(|id| visible.contains(id.as_str())))
}

fn compile_phrase_groups(
    raw_groups: BTreeMap<String, Vec<String>>,
) -> Result<BTreeMap<String, Vec<Vec<String>>>, TextCompileError> {
    if raw_groups.len() > MAX_PHRASE_GROUPS {
        return Err(TextCompileError::at(
            "$.phrases",
            format!(
                "phrase group count limit exceeded ({} > {MAX_PHRASE_GROUPS})",
                raw_groups.len()
            ),
        ));
    }
    let mut compiled = BTreeMap::new();
    for (name, variants) in raw_groups {
        let group_path = format!("$.phrases.{name}");
        if !is_valid_group_name(&name) {
            return Err(TextCompileError::at(
                group_path,
                format!("invalid phrase group name {name:?}"),
            ));
        }
        if variants.is_empty() || variants.len() > MAX_PHRASE_GROUP_VARIANTS {
            return Err(TextCompileError::at(
                group_path,
                format!(
                    "phrase group must contain 1..={MAX_PHRASE_GROUP_VARIANTS} variants (got {})",
                    variants.len()
                ),
            ));
        }
        let mut parsed = Vec::with_capacity(variants.len());
        for (vidx, raw) in variants.into_iter().enumerate() {
            let norm = normalise(&raw)
                .filter(|p| !has_template_syntax(p))
                .ok_or_else(|| {
                    TextCompileError::at(
                        format!("{group_path}[{vidx}]"),
                        format!("invalid phrase group variant {raw:?}"),
                    )
                })?;
            let tokens: Vec<String> = norm.split_whitespace().map(str::to_owned).collect();
            parsed.push(tokens);
        }
        compiled.insert(name, parsed);
    }
    Ok(compiled)
}

pub(super) fn expand_template(
    raw: &str,
    groups: &BTreeMap<String, Vec<Vec<String>>>,
    budget_remaining: usize,
) -> Result<Vec<Vec<RawToken>>, String> {
    let norm = normalise(raw).ok_or_else(|| "invalid pattern template".to_owned())?;
    let mut group_refs = 0usize;
    let mut optionals = 0usize;
    let mut acc: Vec<Vec<RawToken>> = vec![Vec::new()];

    for word in norm.split_whitespace() {
        if let Some(name) = word.strip_prefix('{').and_then(|s| s.strip_suffix('}')) {
            if name.is_empty() || has_template_syntax(name) {
                return Err("slots must be whole tokens".to_owned());
            }
            for seq in &mut acc {
                seq.push(RawToken::Slot(name.to_owned()));
            }
        } else if let Some(group_name) = word.strip_prefix('@') {
            group_refs += 1;
            if group_refs > MAX_GROUP_REFS_PER_TEMPLATE {
                return Err("too many phrase group references in template".to_owned());
            }
            let variants = groups
                .get(group_name)
                .ok_or_else(|| "unknown phrase group reference".to_owned())?;
            let next_len = acc
                .len()
                .checked_mul(variants.len())
                .ok_or_else(|| "pattern template expansion overflow".to_owned())?;
            if next_len > budget_remaining {
                return Err("pattern template expansion limit exceeded".to_owned());
            }
            let mut next = Vec::with_capacity(next_len);
            for seq in &acc {
                for variant in variants {
                    let mut grown = seq.clone();
                    grown.extend(variant.iter().cloned().map(RawToken::Literal));
                    next.push(grown);
                }
            }
            acc = next;
        } else if let Some(opt) = word.strip_prefix('[').and_then(|s| s.strip_suffix(']')) {
            optionals += 1;
            if optionals > MAX_OPTIONALS_PER_TEMPLATE {
                return Err("too many optional tokens in template".to_owned());
            }
            if opt.is_empty() || has_template_syntax(opt) {
                return Err("invalid optional literal token".to_owned());
            }
            let next_len = acc
                .len()
                .checked_mul(2)
                .ok_or_else(|| "pattern template expansion overflow".to_owned())?;
            if next_len > budget_remaining {
                return Err("pattern template expansion limit exceeded".to_owned());
            }
            let mut next = Vec::with_capacity(next_len);
            for seq in acc {
                let mut with_opt = seq.clone();
                with_opt.push(RawToken::Literal(opt.to_owned()));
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
                seq.push(RawToken::Literal(word.to_owned()));
            }
        }
    }
    Ok(acc)
}

pub(super) fn parse_expanded_tokens(
    tokens: &[RawToken],
) -> Result<(Vec<String>, Vec<Vec<String>>), String> {
    let mut literals: Vec<Vec<String>> = vec![Vec::new()];
    let mut slot_names = Vec::new();
    let mut seen = BTreeSet::new();
    let mut byte_len = 0usize;
    for tok in tokens {
        match tok {
            RawToken::Slot(name) => {
                if slot_names.len() == 2 || !seen.insert(name.as_str()) {
                    return Err("pattern must use at most two distinct slots".to_owned());
                }
                slot_names.push(name.clone());
                literals.push(Vec::new());
            }
            RawToken::Literal(word) => {
                byte_len = byte_len.saturating_add(word.len() + 1);
                literals.last_mut().unwrap().push(word.clone());
            }
        }
    }
    if literals[0].is_empty() || byte_len > MAX_INPUT_BYTES + 1 {
        return Err("pattern must begin with a literal".to_owned());
    }
    let first = &literals[0][0];
    if first == "q" || first == "quit" || first.bytes().all(|b| b.is_ascii_digit()) {
        return Err("reserved pattern prefix".to_owned());
    }
    Ok((slot_names, literals))
}

impl Grammar {
    pub(super) fn compile(
        world: &WorldDecl,
        raw_phrases: BTreeMap<String, Vec<String>>,
        nouns: Vec<NounSource>,
        patterns: Vec<PatternSource>,
        reads: Vec<ReadSource>,
        selectors: Vec<SelectorSource>,
        diagnostics: Vec<DiagnosticSource>,
    ) -> Result<(Self, GrammarStats), TextCompileError> {
        let groups = compile_phrase_groups(raw_phrases)?;
        let phrase_groups = groups.len();
        let max_variants_per_group = groups.values().map(Vec::len).max().unwrap_or(0);
        let (compiled_reads, read_stats) = CompiledReads::compile(world, &groups, reads)?;
        let (compiled_selectors, selector_stats) =
            CompiledSelectors::compile(world, &groups, selectors)?;
        let (compiled_diagnostics, diagnostic_stats) =
            CompiledDiagnostics::compile(world, &groups, diagnostics)?;
        let mut compiled = Self {
            nouns: BTreeMap::new(),
            exact_patterns: BTreeMap::new(),
            patterns: BTreeMap::new(),
            reads: compiled_reads,
            selectors: compiled_selectors,
            diagnostics: compiled_diagnostics,
        };

        let mut lexicon_count = 0usize;
        for (nidx, noun) in nouns.into_iter().enumerate() {
            let base = format!("$.lexicon[{nidx}]");
            let kind = world
                .entity_kinds
                .get(noun.entity.as_str())
                .ok_or_else(|| {
                    TextCompileError::at(
                        format!("{base}.entity"),
                        format!("noun references unknown entity {:?}", noun.entity),
                    )
                })?;
            let (is_single, phrase_list): (bool, Vec<String>) =
                match (noun.phrase, noun.phrases.is_empty()) {
                    (Some(single), true) => (true, vec![single]),
                    (None, false) => (false, noun.phrases),
                    _ => {
                        return Err(TextCompileError::at(
                            base,
                            "noun must specify either phrase or non-empty phrases",
                        ));
                    }
                };
            for (pidx, raw_phrase) in phrase_list.into_iter().enumerate() {
                let ppath = if is_single {
                    format!("{base}.phrase")
                } else {
                    format!("{base}.phrases[{pidx}]")
                };
                lexicon_count += 1;
                if lexicon_count > MAX_LEXICON_ENTRIES {
                    return Err(TextCompileError::at(
                        ppath,
                        format!("lexicon entry limit exceeded (limit {MAX_LEXICON_ENTRIES})"),
                    ));
                }
                let phrase = normalise(&raw_phrase)
                    .filter(|p| !p.contains(['{', '}']))
                    .ok_or_else(|| {
                        TextCompileError::at(ppath, format!("invalid noun phrase {raw_phrase:?}"))
                    })?;
                compiled
                    .nouns
                    .entry(phrase)
                    .or_default()
                    .insert(noun.entity.clone(), kind.clone());
            }
        }

        let mut compiled_pattern_count = 0usize;
        let mut compiled_patterns_zero_slot = 0usize;
        let mut compiled_patterns_slotted = 0usize;
        let mut max_expansion_per_pattern = 0usize;
        for (pidx, source) in patterns.into_iter().enumerate() {
            let base = format!("$.patterns[{pidx}]");
            let params = world
                .action_params
                .get(source.action_id.as_str())
                .ok_or_else(|| {
                    TextCompileError::at(
                        format!("{base}.action_id"),
                        format!(
                            "pattern references unknown action {:?} (run `thinkbrain compile <world> --list-actions` to inspect available actions)",
                            source.action_id
                        ),
                    )
                })?;

            let (is_single, raw_templates): (bool, Vec<String>) =
                match (source.template, source.templates.is_empty()) {
                    (Some(single), true) => (true, vec![single]),
                    (None, false) => (false, source.templates),
                    _ => {
                        return Err(TextCompileError::at(
                            base,
                            "pattern must specify either template or non-empty templates",
                        ));
                    }
                };

            let mut expanded_all = Vec::new();
            for (tidx, raw) in raw_templates.iter().enumerate() {
                let tpath = if is_single {
                    format!("{base}.template")
                } else {
                    format!("{base}.templates[{tidx}]")
                };
                let remaining =
                    MAX_EXPANDED_TEMPLATES_PER_PATTERN.saturating_sub(expanded_all.len());
                if remaining == 0 {
                    return Err(TextCompileError::at(
                        tpath,
                        format!(
                            "pattern template expansion limit exceeded (limit {MAX_EXPANDED_TEMPLATES_PER_PATTERN})"
                        ),
                    ));
                }
                let mut part = expand_template(raw, &groups, remaining)
                    .map_err(|msg| TextCompileError::at(tpath, msg))?;
                expanded_all.append(&mut part);
            }
            max_expansion_per_pattern = max_expansion_per_pattern.max(expanded_all.len());

            // Validate fixed bindings against Core action parameters and entity kinds.
            let mut required: BTreeSet<String> = BTreeSet::new();
            for (param, entity) in &source.bindings {
                let expected = params.get(param).ok_or_else(|| {
                    TextCompileError::at(
                        format!("{base}.bindings.{param}"),
                        format!(
                            "pattern fixed binding references unknown parameter {param:?} on action {:?}",
                            source.action_id
                        ),
                    )
                })?;
                if world.entity_kinds.get(entity.as_str()) != Some(expected) {
                    return Err(TextCompileError::at(
                        format!("{base}.bindings.{param}"),
                        format!(
                            "pattern fixed binding kind mismatch: entity {entity:?} is {:?}, expected {expected:?}",
                            world.entity_kinds.get(entity.as_str())
                        ),
                    ));
                }
                required.insert(entity.clone());
            }
            for (ridx, id) in source.requires_visible.into_iter().enumerate() {
                if !world.entity_kinds.contains_key(id.as_str()) {
                    return Err(TextCompileError::at(
                        format!("{base}.requires_visible[{ridx}]"),
                        format!("invalid pattern visibility references: unknown entity {id:?}"),
                    ));
                }
                required.insert(id);
            }
            let mut required_any: BTreeSet<String> = BTreeSet::new();
            for (ridx, id) in source.requires_any_visible.into_iter().enumerate() {
                if !world.entity_kinds.contains_key(id.as_str()) {
                    return Err(TextCompileError::at(
                        format!("{base}.requires_any_visible[{ridx}]"),
                        format!("invalid pattern visibility references: unknown entity {id:?}"),
                    ));
                }
                required_any.insert(id);
            }

            // Parse all expanded templates and verify uniform slot order.
            let mut parsed_variants = Vec::with_capacity(expanded_all.len());
            let mut canonical_slot_names: Option<Vec<String>> = None;
            let tpl_field = if is_single { "template" } else { "templates" };
            for tokens in &expanded_all {
                let (slot_names, literals) = parse_expanded_tokens(tokens)
                    .map_err(|msg| TextCompileError::at(format!("{base}.{tpl_field}"), msg))?;
                if let Some(expected_slots) = &canonical_slot_names {
                    if *expected_slots != slot_names {
                        return Err(TextCompileError::at(
                            format!("{base}.{tpl_field}"),
                            "all templates in a pattern must use the same slots",
                        ));
                    }
                } else {
                    canonical_slot_names = Some(slot_names);
                }
                parsed_variants.push(literals);
            }
            let slot_names = canonical_slot_names.unwrap_or_default();

            if required.len() + required_any.len() + slot_names.len() > MAX_REFERENCES {
                return Err(TextCompileError::at(
                    base,
                    format!(
                        "invalid pattern visibility references: total references {} exceed limit {MAX_REFERENCES}",
                        required.len() + required_any.len() + slot_names.len()
                    ),
                ));
            }

            // Reject undeclared slot specs (catches typos in `slots` keys).
            for spec_key in source.slots.keys() {
                if !slot_names.iter().any(|s| s == spec_key) {
                    return Err(TextCompileError::at(
                        format!("{base}.slots.{spec_key}"),
                        format!("slot specification references unused slot {spec_key:?}"),
                    ));
                }
            }

            // Build validated Slot definitions and verify parameter coverage.
            let mut compiled_slots = Vec::with_capacity(slot_names.len());
            let mut bound_count = 0usize;
            for name in &slot_names {
                let slot_path = format!("{base}.slots.{name}");
                if source.bindings.contains_key(name) {
                    return Err(TextCompileError::at(
                        format!("{base}.bindings.{name}"),
                        format!("slot {name:?} cannot duplicate a fixed binding"),
                    ));
                }
                let spec = source.slots.get(name);
                if let Some(s) = spec
                    && !s.allow.is_empty()
                    && !s.exclude.is_empty()
                {
                    return Err(TextCompileError::at(
                        slot_path,
                        "slot cannot specify both allow and exclude",
                    ));
                }
                if let Some(expected_kind) = params.get(name) {
                    bound_count += 1;
                    let filter = if let Some(s) = spec {
                        if !s.allow.is_empty() {
                            let mut set = BTreeSet::new();
                            for (aidx, id) in s.allow.iter().enumerate() {
                                if world.entity_kinds.get(id.as_str()) != Some(expected_kind) {
                                    return Err(TextCompileError::at(
                                        format!("{slot_path}.allow[{aidx}]"),
                                        format!(
                                            "slot allowlist entity kind mismatch: {id:?} is {:?}, expected {expected_kind:?}",
                                            world.entity_kinds.get(id.as_str())
                                        ),
                                    ));
                                }
                                set.insert(id.clone());
                            }
                            SlotFilter::Allow(set)
                        } else if !s.exclude.is_empty() {
                            let mut set = BTreeSet::new();
                            for (eidx, id) in s.exclude.iter().enumerate() {
                                if world.entity_kinds.get(id.as_str()) != Some(expected_kind) {
                                    return Err(TextCompileError::at(
                                        format!("{slot_path}.exclude[{eidx}]"),
                                        format!(
                                            "slot denylist entity kind mismatch: {id:?} is {:?}, expected {expected_kind:?}",
                                            world.entity_kinds.get(id.as_str())
                                        ),
                                    ));
                                }
                                set.insert(id.clone());
                            }
                            SlotFilter::Exclude(set)
                        } else {
                            SlotFilter::Any
                        }
                    } else {
                        SlotFilter::Any
                    };
                    let scope = validate_slot_scope(
                        spec.and_then(|s| s.scope.as_ref()),
                        world,
                        &format!("{slot_path}.scope"),
                    )?;
                    compiled_slots.push(Slot {
                        name: name.clone(),
                        kind: Some(expected_kind.clone()),
                        filter,
                        scope,
                    });
                } else {
                    // Non-parameter slot: must be explicitly declared with a non-empty allowlist.
                    let Some(s) = spec.filter(|s| !s.allow.is_empty() && s.exclude.is_empty())
                    else {
                        return Err(TextCompileError::at(
                            slot_path,
                            format!(
                                "unknown pattern slot {name:?} (not an action parameter and no allowlist declared)"
                            ),
                        ));
                    };
                    let scope = validate_slot_scope(
                        s.scope.as_ref(),
                        world,
                        &format!("{slot_path}.scope"),
                    )?;
                    let mut set = BTreeSet::new();
                    for (aidx, id) in s.allow.iter().enumerate() {
                        if !world.entity_kinds.contains_key(id.as_str()) {
                            return Err(TextCompileError::at(
                                format!("{slot_path}.allow[{aidx}]"),
                                format!("match slot references unknown entity {id:?}"),
                            ));
                        }
                        set.insert(id.clone());
                    }
                    compiled_slots.push(Slot {
                        name: name.clone(),
                        kind: None,
                        filter: SlotFilter::Allow(set),
                        scope,
                    });
                }
            }

            if bound_count + source.bindings.len() != params.len() {
                return Err(TextCompileError::at(
                    base,
                    format!(
                        "pattern must begin with a literal and bind all parameters for action {:?} (bound {}, expected {})",
                        source.action_id,
                        bound_count + source.bindings.len(),
                        params.len()
                    ),
                ));
            }

            // Validate pair-level combination restrictions.
            if !source.allow_pairs.is_empty() && !source.exclude_pairs.is_empty() {
                return Err(TextCompileError::at(
                    base,
                    "pattern cannot specify both allow_pairs and exclude_pairs",
                ));
            }
            let pair_filter = if !source.allow_pairs.is_empty() {
                if compiled_slots.len() != 2 || source.allow_pairs.len() > MAX_PAIR_RULES {
                    return Err(TextCompileError::at(
                        format!("{base}.allow_pairs"),
                        format!(
                            "invalid allow_pairs restriction (requires 2 slots and <= {MAX_PAIR_RULES} pairs)"
                        ),
                    ));
                }
                let set = validate_pairs(
                    &compiled_slots,
                    source.allow_pairs,
                    world,
                    &format!("{base}.allow_pairs"),
                )?;
                PairFilter::Allow(set)
            } else if !source.exclude_pairs.is_empty() {
                if compiled_slots.len() != 2 || source.exclude_pairs.len() > MAX_PAIR_RULES {
                    return Err(TextCompileError::at(
                        format!("{base}.exclude_pairs"),
                        format!(
                            "invalid exclude_pairs restriction (requires 2 slots and <= {MAX_PAIR_RULES} pairs)"
                        ),
                    ));
                }
                let set = validate_pairs(
                    &compiled_slots,
                    source.exclude_pairs,
                    world,
                    &format!("{base}.exclude_pairs"),
                )?;
                PairFilter::Exclude(set)
            } else {
                PairFilter::Any
            };

            for literals in parsed_variants {
                compiled_pattern_count += 1;
                if compiled_pattern_count > MAX_COMPILED_PATTERNS {
                    return Err(TextCompileError::at(
                        base,
                        format!(
                            "compiled pattern count limit exceeded (limit {MAX_COMPILED_PATTERNS})"
                        ),
                    ));
                }
                if compiled_slots.is_empty() {
                    compiled_patterns_zero_slot += 1;
                    let phrase = literals[0].join(" ");
                    let bucket = compiled.exact_patterns.entry(phrase).or_default();
                    if bucket.len() >= MAX_ROUTES_PER_PHRASE {
                        return Err(TextCompileError::at(
                            format!("{base}.{tpl_field}"),
                            format!(
                                "pattern per-phrase limit exceeded (limit {MAX_ROUTES_PER_PHRASE})"
                            ),
                        ));
                    }
                    bucket.push(ZeroSlotPattern {
                        event: Event::PlayerAction {
                            action_id: source.action_id.clone(),
                            bindings: source.bindings.clone(),
                        },
                        required: required.clone(),
                        required_any: required_any.clone(),
                        requires_advertised: source.requires_advertised,
                        fallback: source.fallback,
                    });
                } else {
                    compiled_patterns_slotted += 1;
                    let first = literals[0][0].clone();
                    compiled.patterns.entry(first).or_default().push(Pattern {
                        action_id: source.action_id.clone(),
                        fixed_bindings: source.bindings.clone(),
                        slots: compiled_slots.clone(),
                        literals,
                        pair_filter: pair_filter.clone(),
                        required: required.clone(),
                        required_any: required_any.clone(),
                        requires_advertised: source.requires_advertised,
                        fallback: source.fallback,
                    });
                }
            }
        }

        // Order primary entries before fallback entries in every bucket so primary
        // resolution finishes before fallback candidates consume match work.
        for bucket in compiled.exact_patterns.values_mut() {
            bucket.sort_by_key(|p| p.fallback);
        }
        for bucket in compiled.patterns.values_mut() {
            bucket.sort_by_key(|p| p.fallback);
        }
        Ok((
            compiled,
            GrammarStats {
                phrase_groups,
                max_variants_per_group,
                lexicon_entries: lexicon_count,
                compiled_patterns_zero_slot,
                compiled_patterns_slotted,
                max_expansion_per_pattern,
                reads: read_stats,
                selectors: selector_stats,
                diagnostics: diagnostic_stats,
            },
        ))
    }

    // Only observation-visible IDs participate, even in work accounting. Hidden
    // dictionary entries cannot create ambiguity or exhaust a candidate budget.
    fn candidates<'a>(
        &'a self,
        words: &[&str],
        slot: &Slot,
        visible: &ObservedVisibility<'_>,
        work: &mut usize,
    ) -> Result<Vec<&'a str>, ()> {
        let Some(pool) = visible.for_slot(slot.scope.as_ref()) else {
            charge(work, 1)?;
            return Ok(Vec::new());
        };
        charge(work, pool.len() + 1)?;
        let phrase = words.join(" ");
        let Some(entries) = self.nouns.get(&phrase) else {
            return Ok(Vec::new());
        };
        Ok(pool
            .iter()
            .filter_map(|id| entries.get_key_value(*id))
            .filter(|(id, k)| {
                slot.kind
                    .as_deref()
                    .is_none_or(|expected| k.as_str() == expected)
                    && slot.filter.permits(id.as_str())
            })
            .map(|(id, _)| id.as_str())
            .collect())
    }

    fn record_event(
        state: &mut MatchState,
        action_id: &str,
        fixed_bindings: &BTreeMap<String, String>,
        extra: &[(&Slot, &str)],
        requires_advertised: bool,
        visible: &ObservedVisibility<'_>,
        work: &mut usize,
    ) -> Result<bool, ()> {
        charge(work, 1)?;
        let mut bindings = fixed_bindings.clone();
        for (slot, entity) in extra {
            if slot.kind.is_some() {
                bindings.insert(slot.name.clone(), (*entity).to_owned());
            }
        }
        if requires_advertised {
            charge(work, 1 + visible.advertised.len())?;
            if !visible.is_advertised(action_id, &bindings) {
                return Ok(false);
            }
        }
        Ok(state.record(ResolvedTarget::Event(Event::PlayerAction {
            action_id: action_id.to_owned(),
            bindings,
        })))
    }

    fn match_pattern(
        &self,
        pattern: &Pattern,
        words: &[&str],
        visible: &ObservedVisibility<'_>,
        target: &mut MatchState,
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
            || !visibility_ok(&pattern.required, &pattern.required_any, &visible.all)
        {
            return Ok(false);
        }
        let middle = &words[prefix.len()..end];
        let first = &pattern.slots[0];
        if pattern.slots.len() == 1 {
            for id in self.candidates(middle, first, visible, work)? {
                if Self::record_event(
                    target,
                    &pattern.action_id,
                    &pattern.fixed_bindings,
                    &[(first, id)],
                    pattern.requires_advertised,
                    visible,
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
            let left = self.candidates(&middle[..split], first, visible, work)?;
            if left.is_empty() {
                continue;
            }
            let right = self.candidates(&middle[next..], second, visible, work)?;
            for a in &left {
                for b in &right {
                    charge(work, 1)?;
                    if !pattern.pair_filter.permits(a, b) {
                        continue;
                    }
                    if Self::record_event(
                        target,
                        &pattern.action_id,
                        &pattern.fixed_bindings,
                        &[(first, *a), (second, *b)],
                        pattern.requires_advertised,
                        visible,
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
        observation: &Observation,
        visible: &ObservedVisibility<'_>,
        found: Option<Event>,
    ) -> Resolution {
        let mut primary = match found {
            Some(ev) => MatchState::One(ResolvedTarget::Event(ev)),
            None => MatchState::None,
        };
        let mut fallback = MatchState::None;
        let mut work = 0usize;
        let words: Vec<&str> = phrase.split_whitespace().collect();

        // Phase 1: resolve ALL primary candidates (exact patterns, exact reads, exact
        // selectors, slotted patterns, slotted reads) before any fallback candidate renders,
        // evaluates, or consumes match work.
        if let Some(exact) = self.exact_patterns.get(phrase) {
            for pat in exact.iter().take_while(|p| !p.fallback) {
                if charge(&mut work, 1).is_err() {
                    return Resolution::Unknown;
                }
                if !visibility_ok(&pat.required, &pat.required_any, &visible.all) {
                    continue;
                }
                if pat.requires_advertised {
                    if charge(&mut work, 1 + visible.advertised.len()).is_err() {
                        return Resolution::Unknown;
                    }
                    if let Event::PlayerAction {
                        action_id,
                        bindings,
                    } = &pat.event
                        && !visible.is_advertised(action_id, bindings)
                    {
                        continue;
                    }
                }
                if primary.record(ResolvedTarget::Event(pat.event.clone())) {
                    return Resolution::Ambiguous;
                }
            }
        }
        if let Some(exact_reads) = self.reads.exact.get(phrase) {
            for read in exact_reads.iter().take_while(|r| !r.fallback) {
                if charge(&mut work, 1).is_err() {
                    return Resolution::Unknown;
                }
                if !visibility_ok(&read.required, &read.required_any, &visible.all) {
                    continue;
                }
                let Ok(lines) = read.format.render(observation, &mut work) else {
                    return Resolution::Unknown;
                };
                if primary.record(ResolvedTarget::Display(lines)) {
                    return Resolution::Ambiguous;
                }
            }
        }
        if let Some(exact_selectors) = self.selectors.exact.get(phrase) {
            for selector in exact_selectors.iter().take_while(|s| !s.fallback) {
                if charge(&mut work, 1).is_err() {
                    return Resolution::Unknown;
                }
                if !visibility_ok(&selector.required, &selector.required_any, &visible.all) {
                    continue;
                }
                let Ok(target) = selector.evaluate(observation, &visible.all, &mut work) else {
                    return Resolution::Unknown;
                };
                if primary.record(target) {
                    return Resolution::Ambiguous;
                }
            }
        }
        if let Some(patterns) = words.first().and_then(|w| self.patterns.get(*w)) {
            for pattern in patterns.iter().take_while(|p| !p.fallback) {
                match self.match_pattern(pattern, &words, visible, &mut primary, &mut work) {
                    Ok(true) => return Resolution::Ambiguous,
                    Ok(false) => {}
                    Err(()) => return Resolution::Unknown,
                }
            }
        }
        if let Some(reads) = words.first().and_then(|w| self.reads.slotted.get(*w)) {
            for read in reads.iter().take_while(|r| !r.fallback) {
                match CompiledReads::match_slotted(read, &words, &self.nouns, visible, &mut work) {
                    Ok(true) => {
                        let Ok(lines) = read.format.render(observation, &mut work) else {
                            return Resolution::Unknown;
                        };
                        if primary.record(ResolvedTarget::Display(lines)) {
                            return Resolution::Ambiguous;
                        }
                    }
                    Ok(false) => {}
                    Err(()) => return Resolution::Unknown,
                }
            }
        }

        if primary.is_some() {
            return primary.into_resolution();
        }

        // Phase 2: only when no primary candidate matched, evaluate fallback candidates.
        if let Some(exact) = self.exact_patterns.get(phrase) {
            for pat in exact.iter().skip_while(|p| !p.fallback) {
                if charge(&mut work, 1).is_err() {
                    return Resolution::Unknown;
                }
                if !visibility_ok(&pat.required, &pat.required_any, &visible.all) {
                    continue;
                }
                if pat.requires_advertised {
                    if charge(&mut work, 1 + visible.advertised.len()).is_err() {
                        return Resolution::Unknown;
                    }
                    if let Event::PlayerAction {
                        action_id,
                        bindings,
                    } = &pat.event
                        && !visible.is_advertised(action_id, bindings)
                    {
                        continue;
                    }
                }
                if fallback.record(ResolvedTarget::Event(pat.event.clone())) {
                    return Resolution::Ambiguous;
                }
            }
        }
        if let Some(exact_reads) = self.reads.exact.get(phrase) {
            for read in exact_reads.iter().skip_while(|r| !r.fallback) {
                if charge(&mut work, 1).is_err() {
                    return Resolution::Unknown;
                }
                if !visibility_ok(&read.required, &read.required_any, &visible.all) {
                    continue;
                }
                let Ok(lines) = read.format.render(observation, &mut work) else {
                    return Resolution::Unknown;
                };
                if fallback.record(ResolvedTarget::Display(lines)) {
                    return Resolution::Ambiguous;
                }
            }
        }
        if let Some(exact_selectors) = self.selectors.exact.get(phrase) {
            for selector in exact_selectors.iter().skip_while(|s| !s.fallback) {
                if charge(&mut work, 1).is_err() {
                    return Resolution::Unknown;
                }
                if !visibility_ok(&selector.required, &selector.required_any, &visible.all) {
                    continue;
                }
                let Ok(target) = selector.evaluate(observation, &visible.all, &mut work) else {
                    return Resolution::Unknown;
                };
                if fallback.record(target) {
                    return Resolution::Ambiguous;
                }
            }
        }
        if let Some(patterns) = words.first().and_then(|w| self.patterns.get(*w)) {
            for pattern in patterns.iter().skip_while(|p| !p.fallback) {
                match self.match_pattern(pattern, &words, visible, &mut fallback, &mut work) {
                    Ok(true) => return Resolution::Ambiguous,
                    Ok(false) => {}
                    Err(()) => return Resolution::Unknown,
                }
            }
        }
        if let Some(reads) = words.first().and_then(|w| self.reads.slotted.get(*w)) {
            for read in reads.iter().skip_while(|r| !r.fallback) {
                match CompiledReads::match_slotted(read, &words, &self.nouns, visible, &mut work) {
                    Ok(true) => {
                        let Ok(lines) = read.format.render(observation, &mut work) else {
                            return Resolution::Unknown;
                        };
                        if fallback.record(ResolvedTarget::Display(lines)) {
                            return Resolution::Ambiguous;
                        }
                    }
                    Ok(false) => {}
                    Err(()) => return Resolution::Unknown,
                }
            }
        }

        if fallback.is_some() {
            return fallback.into_resolution();
        }

        // Only evaluate Interpreter diagnostics when all actions, reads, and selectors
        // yielded Unknown (never shadows or conflicts with valid commands).
        match self
            .diagnostics
            .resolve(&words, &self.nouns, visible, &mut work)
        {
            Ok(Some(lines)) => Resolution::Display(lines),
            Ok(None) | Err(()) => Resolution::Unknown,
        }
    }
}

fn validate_pairs(
    slots: &[Slot],
    pairs: Vec<[String; 2]>,
    world: &WorldDecl,
    path: &str,
) -> Result<BTreeMap<String, BTreeSet<String>>, TextCompileError> {
    let mut map: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for (pidx, [a, b]) in pairs.into_iter().enumerate() {
        for (cidx, (entity, slot)) in [(&a, &slots[0]), (&b, &slots[1])].into_iter().enumerate() {
            let cpath = format!("{path}[{pidx}][{cidx}]");
            let Some(kind) = world.entity_kinds.get(entity.as_str()) else {
                return Err(TextCompileError::at(
                    cpath,
                    format!("pair rule references unknown entity {entity:?}"),
                ));
            };
            if let Some(expected) = &slot.kind
                && kind != expected
            {
                return Err(TextCompileError::at(
                    cpath,
                    format!(
                        "pair rule entity kind mismatch: {entity:?} is {kind:?}, expected {expected:?}"
                    ),
                ));
            }
            if !slot.filter.permits(entity.as_str()) {
                return Err(TextCompileError::at(
                    cpath,
                    format!(
                        "pair rule entity {entity:?} disallowed by slot {:?} filter",
                        slot.name
                    ),
                ));
            }
        }
        map.entry(a).or_default().insert(b);
    }
    Ok(map)
}
