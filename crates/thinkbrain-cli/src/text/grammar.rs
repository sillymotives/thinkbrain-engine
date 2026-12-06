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
    words.len() == literal.len()
        && words.iter().zip(literal).all(|(a, b)| *a == b.as_str())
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
            compiled.patterns.entry(first.clone()).or_default().push(Pattern {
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
            || !pattern.required.iter().all(|id| visible.contains(id.as_str()))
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
