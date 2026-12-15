//! Agent I (Scribe): declaratively authored read-only observation routes.
//! Reads strictly from player-facing `Observation` — never mutates state,
//! never steps Core, never consumes RNG, and never inspects debug state.

use super::grammar::{
    ObservedVisibility, RawToken, Slot, SlotFilter, SlotSpec, charge, expand_template,
    parse_expanded_tokens, token_slice_matches, validate_slot_scope, visibility_ok,
};
use super::{MAX_REFERENCES, MAX_ROUTES_PER_PHRASE, TextCompileError, WorldDecl};
use serde::Deserialize;
use std::collections::{BTreeMap, BTreeSet};
use thinkbrain_core::{Observation, ObservedSection};

pub(super) const MAX_COMPILED_READS: usize = 512;
pub(super) const MAX_EXPANDED_PER_READ: usize = 128;
pub(super) const MAX_AUTHORED_LINES: usize = 64;
pub(super) const MAX_AUTHORED_LINE_BYTES: usize = 512;
pub const MAX_SECTION_FILTERS: usize = 32;

#[derive(Default)]
pub(super) struct ReadStats {
    pub(super) compiled_reads: usize,
    pub(super) max_expansion_per_read: usize,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct ReadSource {
    #[serde(default)]
    template: Option<String>,
    #[serde(default)]
    templates: Vec<String>,
    #[serde(default)]
    slots: BTreeMap<String, SlotSpec>,
    #[serde(default)]
    view: Option<String>,
    #[serde(default)]
    section_titles: Vec<String>,
    #[serde(default)]
    section_labels: BTreeMap<String, String>,
    #[serde(default)]
    entry_prefix: Option<String>,
    #[serde(default)]
    inline_lists: bool,
    #[serde(default)]
    list_separator: Option<String>,
    /// Per-section list separators, keyed by section title; overrides `list_separator`.
    #[serde(default)]
    section_separators: BTreeMap<String, String>,
    /// Present entity-list items in the world's declaration order instead of Core's ID order.
    #[serde(default)]
    declared_order: bool,
    #[serde(default)]
    show_view_title: Option<bool>,
    #[serde(default)]
    show_section_titles: Option<bool>,
    #[serde(default)]
    header: Vec<String>,
    #[serde(default)]
    lines: Vec<String>,
    #[serde(default)]
    empty: Vec<String>,
    #[serde(default)]
    footer: Vec<String>,
    #[serde(default)]
    requires_visible: Vec<String>,
    #[serde(default)]
    requires_any_visible: Vec<String>,
    #[serde(default)]
    fallback: bool,
}

#[derive(Clone)]
pub(super) struct ReadFormat {
    view: Option<String>,
    section_titles: Vec<String>,
    section_labels: BTreeMap<String, String>,
    entry_prefix: Option<String>,
    inline_lists: bool,
    list_separator: String,
    section_separators: BTreeMap<String, String>,
    entity_order: Option<std::sync::Arc<BTreeMap<String, usize>>>,
    show_view_title: bool,
    show_section_titles: Option<bool>,
    header: Vec<String>,
    lines: Vec<String>,
    empty: Vec<String>,
    footer: Vec<String>,
}

pub(super) struct ExactRead {
    pub(super) format: ReadFormat,
    pub(super) required: BTreeSet<String>,
    pub(super) required_any: BTreeSet<String>,
    pub(super) fallback: bool,
}

pub(super) struct SlottedRead {
    pub(super) format: ReadFormat,
    pub(super) slots: Vec<Slot>,
    pub(super) literals: Vec<Vec<String>>,
    pub(super) required: BTreeSet<String>,
    pub(super) required_any: BTreeSet<String>,
    pub(super) fallback: bool,
}

pub(super) struct CompiledReads {
    pub(super) exact: BTreeMap<String, Vec<ExactRead>>,
    pub(super) slotted: BTreeMap<String, Vec<SlottedRead>>,
}

pub(super) fn validate_lines(
    lines: &[String],
    path: &str,
    label: &str,
) -> Result<(), TextCompileError> {
    if lines.len() > MAX_AUTHORED_LINES {
        return Err(TextCompileError::at(
            path,
            format!(
                "{label} line count limit exceeded ({} > {})",
                lines.len(),
                MAX_AUTHORED_LINES
            ),
        ));
    }
    for (idx, line) in lines.iter().enumerate() {
        if line.len() > MAX_AUTHORED_LINE_BYTES {
            return Err(TextCompileError::at(
                format!("{path}[{idx}]"),
                format!(
                    "{label} line length limit exceeded ({} > {} bytes)",
                    line.len(),
                    MAX_AUTHORED_LINE_BYTES
                ),
            ));
        }
    }
    Ok(())
}

impl ReadFormat {
    /// Render strictly from the player-visible `Observation`. Never prints raw
    /// entity/view IDs and never accesses hidden or debug state.
    pub(super) fn render(&self, obs: &Observation, work: &mut usize) -> Result<Vec<String>, ()> {
        let mut out = Vec::new();
        charge(work, self.header.len() + self.lines.len())?;
        out.extend(self.header.iter().cloned());
        out.extend(self.lines.iter().cloned());

        if let Some(view_id) = &self.view {
            let mut body = Vec::new();
            if let Some(view) = obs.views.iter().find(|v| &v.id == view_id) {
                if self.show_view_title && !view.title.is_empty() {
                    body.push(view.title.clone());
                }
                let sections: Vec<&ObservedSection> = if self.section_titles.is_empty() {
                    view.sections.iter().collect()
                } else {
                    self.section_titles
                        .iter()
                        .flat_map(|wanted| {
                            view.sections
                                .iter()
                                .filter(move |s| section_title(s) == Some(wanted.as_str()))
                        })
                        .collect()
                };
                for section in sections {
                    charge(work, 1)?;
                    let sec_title = section_title(section);
                    let display_title = sec_title
                        .map(|t| self.section_labels.get(t).map(String::as_str).unwrap_or(t));
                    match section {
                        ObservedSection::Text { text, .. } => {
                            if text.is_empty() {
                                continue;
                            }
                            if self.show_section_titles.unwrap_or(false)
                                && let Some(title) = display_title
                            {
                                body.push(title.to_owned());
                            }
                            for line in text.lines() {
                                charge(work, 1)?;
                                body.push(line.to_owned());
                            }
                        }
                        ObservedSection::EntityList { items, .. } => {
                            // Presentation order only; Core's observation is unchanged.
                            let mut items: Vec<_> = items.iter().collect();
                            if let Some(order) = &self.entity_order {
                                items.sort_by_key(|it| {
                                    order.get(&it.entity_id).copied().unwrap_or(usize::MAX)
                                });
                            }
                            let separator = sec_title
                                .and_then(|t| self.section_separators.get(t))
                                .unwrap_or(&self.list_separator);
                            if self.inline_lists {
                                if items.is_empty() {
                                    continue;
                                }
                                charge(work, items.len())?;
                                let joined = items
                                    .iter()
                                    .map(|it| it.label.as_str())
                                    .collect::<Vec<_>>()
                                    .join(separator);
                                if self.show_section_titles.unwrap_or(true)
                                    && let Some(title) = display_title
                                {
                                    body.push(format!("{title}: {joined}"));
                                } else {
                                    body.push(joined);
                                }
                            } else {
                                if self.show_section_titles.unwrap_or(false)
                                    && let Some(title) = display_title
                                {
                                    body.push(format!("{title}:"));
                                }
                                if items.is_empty() {
                                    body.push("  (none)".to_owned());
                                }
                                for item in items {
                                    charge(work, 1)?;
                                    body.push(format!("  - {}", item.label));
                                }
                            }
                        }
                        ObservedSection::PropertyList { entries, .. } => {
                            let mut matched_entries = Vec::new();
                            for entry in entries {
                                charge(work, 1)?;
                                if let Some(prefix) = &self.entry_prefix
                                    && !entry.label.starts_with(prefix.as_str())
                                {
                                    continue;
                                }
                                matched_entries.push(entry);
                            }
                            if matched_entries.is_empty() {
                                continue;
                            }
                            if self.show_section_titles.unwrap_or(false)
                                && let Some(title) = display_title
                            {
                                body.push(format!("{title}:"));
                            }
                            for entry in matched_entries {
                                charge(work, 1)?;
                                body.push(format!("{}: {}", entry.label, entry.value));
                            }
                        }
                    }
                }
            }
            if body.is_empty() {
                charge(work, self.empty.len())?;
                out.extend(self.empty.iter().cloned());
            } else {
                out.extend(body);
            }
        }

        charge(work, self.footer.len())?;
        out.extend(self.footer.iter().cloned());
        Ok(out)
    }
}

fn section_title(section: &ObservedSection) -> Option<&str> {
    match section {
        ObservedSection::Text { title, .. } => title.as_deref(),
        ObservedSection::EntityList { title, .. } | ObservedSection::PropertyList { title, .. } => {
            Some(title.as_str())
        }
    }
}

impl CompiledReads {
    pub(super) fn compile(
        world: &WorldDecl,
        groups: &BTreeMap<String, Vec<Vec<String>>>,
        sources: Vec<ReadSource>,
    ) -> Result<(Self, ReadStats), TextCompileError> {
        let mut exact: BTreeMap<String, Vec<ExactRead>> = BTreeMap::new();
        let mut slotted: BTreeMap<String, Vec<SlottedRead>> = BTreeMap::new();
        let mut stats = ReadStats::default();
        // One shared copy of the declaration order for every read that asks for it.
        let declared_order = std::sync::Arc::new(world.entity_order.clone());

        for (ridx, source) in sources.into_iter().enumerate() {
            let base = format!("$.reads[{ridx}]");
            if source.view.is_none() && source.lines.is_empty() && source.header.is_empty() {
                return Err(TextCompileError::at(
                    &base,
                    "read route must declare a view, lines, or header",
                ));
            }
            if let Some(view_id) = &source.view
                && !world.view_ids.contains(view_id.as_str())
            {
                return Err(TextCompileError::at(
                    format!("{base}.view"),
                    format!("read route references unknown view {:?}", view_id),
                ));
            }
            if source.section_titles.len() > MAX_SECTION_FILTERS {
                return Err(TextCompileError::at(
                    format!("{base}.section_titles"),
                    format!(
                        "read route section filter limit exceeded ({} > {})",
                        source.section_titles.len(),
                        MAX_SECTION_FILTERS
                    ),
                ));
            }
            if source.section_labels.len() > MAX_SECTION_FILTERS {
                return Err(TextCompileError::at(
                    format!("{base}.section_labels"),
                    format!(
                        "read route section filter limit exceeded ({} > {})",
                        source.section_labels.len(),
                        MAX_SECTION_FILTERS
                    ),
                ));
            }
            validate_lines(&source.header, &format!("{base}.header"), "read header")?;
            validate_lines(&source.lines, &format!("{base}.lines"), "read lines")?;
            validate_lines(&source.empty, &format!("{base}.empty"), "read empty")?;
            validate_lines(&source.footer, &format!("{base}.footer"), "read footer")?;

            let list_separator = source.list_separator.unwrap_or_else(|| ", ".to_owned());
            if source.section_separators.len() > MAX_SECTION_FILTERS
                || source.section_separators.values().any(|sep| sep.len() > 16)
            {
                return Err(TextCompileError::at(
                    format!("{base}.section_separators"),
                    format!(
                        "read section_separators limit exceeded (at most {MAX_SECTION_FILTERS} entries of at most 16 bytes)"
                    ),
                ));
            }
            let entity_order = source
                .declared_order
                .then(|| std::sync::Arc::clone(&declared_order));
            if list_separator.len() > 16 {
                return Err(TextCompileError::at(
                    format!("{base}.list_separator"),
                    format!(
                        "read list_separator too long ({} > 16 bytes)",
                        list_separator.len()
                    ),
                ));
            }

            let using_single = source.template.is_some();
            let raw_templates: Vec<String> = match (source.template, source.templates.is_empty()) {
                (Some(single), true) => vec![single],
                (None, false) => source.templates,
                _ => {
                    return Err(TextCompileError::at(
                        &base,
                        "read route must specify either template or non-empty templates",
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
                let remaining = MAX_EXPANDED_PER_READ.saturating_sub(expanded_all.len());
                if remaining == 0 {
                    return Err(TextCompileError::at(
                        tpath,
                        format!(
                            "read template expansion limit exceeded (limit {})",
                            MAX_EXPANDED_PER_READ
                        ),
                    ));
                }
                let part = expand_template(raw, groups, remaining)
                    .map_err(|msg| TextCompileError::at(tpath, msg))?;
                for seq in part {
                    expanded_all.push((tidx, seq));
                }
            }
            stats.max_expansion_per_read = stats.max_expansion_per_read.max(expanded_all.len());

            let mut parsed_variants = Vec::with_capacity(expanded_all.len());
            let mut canonical_slots: Option<Vec<String>> = None;
            for (tidx, tokens) in &expanded_all {
                let tpath = if using_single {
                    format!("{base}.template")
                } else {
                    format!("{base}.templates[{tidx}]")
                };
                let (slot_names, literals) = parse_expanded_tokens(tokens)
                    .map_err(|msg| TextCompileError::at(&tpath, msg))?;
                if let Some(expected) = &canonical_slots {
                    if *expected != slot_names {
                        return Err(TextCompileError::at(
                            tpath,
                            format!(
                                "all templates in a read route must use the same slots (expected {expected:?}, got {slot_names:?})"
                            ),
                        ));
                    }
                } else {
                    canonical_slots = Some(slot_names);
                }
                parsed_variants.push(literals);
            }
            let slot_names = canonical_slots.unwrap_or_default();

            for key in source.slots.keys() {
                if !slot_names.iter().any(|s| s == key) {
                    return Err(TextCompileError::at(
                        format!("{base}.slots.{key}"),
                        format!("read slot specification references unused slot {:?}", key),
                    ));
                }
            }

            let mut compiled_slots = Vec::with_capacity(slot_names.len());
            for name in &slot_names {
                let spath = format!("{base}.slots.{name}");
                let Some(spec) = source
                    .slots
                    .get(name)
                    .filter(|s| !s.allow.is_empty() && s.exclude.is_empty())
                else {
                    return Err(TextCompileError::at(
                        spath,
                        "read route slot must declare a non-empty allowlist (and no exclude)",
                    ));
                };
                let scope =
                    validate_slot_scope(spec.scope.as_ref(), world, &format!("{spath}.scope"))?;
                let mut set = BTreeSet::new();
                for (aidx, id) in spec.allow.iter().enumerate() {
                    if !world.entity_kinds.contains_key(id.as_str()) {
                        return Err(TextCompileError::at(
                            format!("{spath}.allow[{aidx}]"),
                            format!("read slot references unknown entity {:?}", id),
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

            for (vidx, id) in source.requires_visible.iter().enumerate() {
                if !world.entity_kinds.contains_key(id.as_str()) {
                    return Err(TextCompileError::at(
                        format!("{base}.requires_visible[{vidx}]"),
                        format!(
                            "invalid read route visibility reference: unknown entity {:?}",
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
                            "invalid read route visibility reference: unknown entity {:?}",
                            id
                        ),
                    ));
                }
            }
            let required: BTreeSet<String> = source.requires_visible.into_iter().collect();
            let required_any: BTreeSet<String> = source.requires_any_visible.into_iter().collect();
            if required.len() + required_any.len() + compiled_slots.len() > MAX_REFERENCES {
                return Err(TextCompileError::at(
                    &base,
                    format!(
                        "invalid read route visibility references: {} exceeds limit {}",
                        required.len() + required_any.len() + compiled_slots.len(),
                        MAX_REFERENCES
                    ),
                ));
            }

            let show_view_title = source
                .show_view_title
                .unwrap_or(source.header.is_empty() && source.lines.is_empty());
            let show_section_titles = source.show_section_titles;
            let format = ReadFormat {
                view: source.view,
                section_titles: source.section_titles,
                section_labels: source.section_labels,
                entry_prefix: source.entry_prefix,
                inline_lists: source.inline_lists,
                list_separator,
                section_separators: source.section_separators,
                entity_order,
                show_view_title,
                show_section_titles,
                header: source.header,
                lines: source.lines,
                empty: source.empty,
                footer: source.footer,
            };

            for literals in parsed_variants {
                stats.compiled_reads += 1;
                if stats.compiled_reads > MAX_COMPILED_READS {
                    return Err(TextCompileError::at(
                        &base,
                        format!(
                            "compiled read route limit exceeded (limit {})",
                            MAX_COMPILED_READS
                        ),
                    ));
                }
                if compiled_slots.is_empty() {
                    let phrase = literals[0].join(" ");
                    let bucket = exact.entry(phrase).or_default();
                    if bucket.len() >= MAX_ROUTES_PER_PHRASE {
                        return Err(TextCompileError::at(
                            &base,
                            format!(
                                "read route per-phrase limit exceeded (limit {})",
                                MAX_ROUTES_PER_PHRASE
                            ),
                        ));
                    }
                    bucket.push(ExactRead {
                        format: format.clone(),
                        required: required.clone(),
                        required_any: required_any.clone(),
                        fallback: source.fallback,
                    });
                } else {
                    let first = literals[0][0].clone();
                    slotted.entry(first).or_default().push(SlottedRead {
                        format: format.clone(),
                        slots: compiled_slots.clone(),
                        literals,
                        required: required.clone(),
                        required_any: required_any.clone(),
                        fallback: source.fallback,
                    });
                }
            }
        }

        for bucket in exact.values_mut() {
            bucket.sort_by_key(|r| r.fallback);
        }
        for bucket in slotted.values_mut() {
            bucket.sort_by_key(|r| r.fallback);
        }

        Ok((Self { exact, slotted }, stats))
    }

    pub(super) fn match_slotted(
        read: &SlottedRead,
        words: &[&str],
        nouns: &BTreeMap<String, BTreeMap<String, String>>,
        visible: &ObservedVisibility<'_>,
        work: &mut usize,
    ) -> Result<bool, ()> {
        charge(work, 1 + words.len())?;
        let prefix = &read.literals[0];
        let suffix = read.literals.last().unwrap();
        let Some(end) = words.len().checked_sub(suffix.len()) else {
            return Ok(false);
        };
        if end <= prefix.len()
            || !token_slice_matches(words, 0, prefix)
            || !token_slice_matches(words, end, suffix)
            || !visibility_ok(&read.required, &read.required_any, &visible.all)
        {
            return Ok(false);
        }
        let middle = &words[prefix.len()..end];
        let first = &read.slots[0];
        if read.slots.len() == 1 {
            return has_visible_candidate(nouns, middle, first, visible, work);
        }
        let second = &read.slots[1];
        let between = &read.literals[1];
        for split in 1..middle.len() {
            charge(work, 1 + between.len())?;
            let next = split + between.len();
            if next >= middle.len() || !token_slice_matches(middle, split, between) {
                continue;
            }
            if has_visible_candidate(nouns, &middle[..split], first, visible, work)?
                && has_visible_candidate(nouns, &middle[next..], second, visible, work)?
            {
                return Ok(true);
            }
        }
        Ok(false)
    }
}

fn has_visible_candidate(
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
