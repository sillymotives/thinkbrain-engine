//! Optional creator-side lowering of typed revisions and unordered evidence pairs.
//! All generated effects use the ordinary Core transaction; no runtime record subsystem.

use super::{BoundedList, Composer, LowerResult, always, both, check_id, equal, find_decl};
use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::BTreeSet;
use thinkbrain_core::Limits;

fn hidden() -> Value {
    json!({"op": "false"})
}

fn yes() -> bool {
    true
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Record {
    pub(super) id: String,
    initial: String,
    values: Vec<RecordValue>,
    max_revisions: i64,
    #[serde(default = "always")]
    allow_when: Value,
    #[serde(default = "hidden")]
    discover_when: Value,
    #[serde(default)]
    commit_guards: Vec<Guard>,
    #[serde(default)]
    on_commit: Vec<Value>,
    /// Optional journal preset (declared earlier) that receives one entry per commit.
    #[serde(default)]
    journal: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RecordValue {
    id: String,
    #[serde(default = "yes")]
    draftable: bool,
    #[serde(default)]
    draft_lines: Option<Vec<String>>,
    #[serde(default)]
    commit_lines: Option<Vec<String>>,
    #[serde(default)]
    on_commit: Vec<Value>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Guard {
    deny_when: Value,
    text: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Deductions {
    pub(super) id: String,
    evidence_kind: String,
    allow_when: Value,
    #[serde(default = "hidden")]
    discover_when: Value,
    self_lines: Vec<String>,
    no_match_lines: Vec<String>,
    pairs: Vec<Pair>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Pair {
    id: String,
    evidence: [String; 2],
    first_lines: Vec<String>,
    repeat_lines: Vec<String>,
    #[serde(default)]
    on_discover: Vec<Value>,
}

fn prop_is(entity: &str, prop: &str, value: Value) -> Value {
    json!({"op": "prop_eq", "entity": entity, "prop": prop, "value": value})
}

fn set_prop(entity: &str, prop: &str, value: Value) -> Value {
    json!({"op": "set_prop", "entity": entity, "prop": prop, "value": value})
}

fn emit(text: &str) -> Value {
    json!({"op": "emit", "text": text})
}

fn reject(code: &str, text: &str) -> Value {
    json!({"op": "reject", "code": code, "text": text})
}

fn rule(when: Value, effects: Vec<Value>) -> Value {
    json!({"when": when, "effects": effects})
}

fn push_lines(list: &mut BoundedList, lines: &[String], limits: &Limits) -> LowerResult<()> {
    for text in lines {
        list.push(emit(text), limits)?;
    }
    Ok(())
}

fn push_effects(list: &mut BoundedList, effects: &[Value], limits: &Limits) -> LowerResult<()> {
    for effect in effects {
        list.push(effect.clone(), limits)?;
    }
    Ok(())
}

// Check structural expansion before building declarations. The Composer then
// charges every declaration and BoundedList charges every generated rule/effect.
pub(super) fn preflight(c: &Composer, section: &str, added: usize) -> LowerResult<()> {
    let existing = c.core[section].as_array().map_or_else(
        || c.core[section].as_object().map_or(0, |m| m.len()),
        Vec::len,
    );
    if existing
        .checked_add(added)
        .is_none_or(|n| n > super::section_limit(section, &c.limits))
    {
        return Err(format!("{section} count limit exceeded by preset"));
    }
    Ok(())
}

fn record_action(
    c: &mut Composer,
    spec: &Record,
    suffix: &str,
    label: &str,
    rules: Vec<Value>,
) -> LowerResult<()> {
    let id = format!("{}_{suffix}", spec.id);
    c.add(
        &spec.id,
        "actions",
        &id,
        json!({
            "id": id, "label": label, "params": {},
            "allow_when": spec.allow_when, "discover_when": spec.discover_when,
            "rules": rules
        }),
    )
}

fn draft_rules(
    state: &str,
    value: &str,
    lines: Option<&[String]>,
    limits: &Limits,
) -> LowerResult<Vec<Value>> {
    let mut effects = BoundedList::new();
    effects.push(set_prop(state, "pending", json!(value)), limits)?;
    if let Some(lines) = lines {
        push_lines(&mut effects, lines, limits)?;
    } else {
        effects.push(emit(&format!("Drafted {state}: {value}.")), limits)?;
    }
    Ok(vec![
        rule(
            prop_is(state, "official", json!(value)),
            vec![
                set_prop(state, "pending", json!("none")),
                emit("Already official. Pending draft cleared."),
            ],
        ),
        rule(always(), effects.finish()),
    ])
}

pub(super) fn lower_record(c: &mut Composer, spec: Record) -> LowerResult<()> {
    let limits = c.limits.clone();
    if spec.max_revisions <= 0 || spec.values.is_empty() {
        return Err("record needs values and a positive max_revisions".to_owned());
    }
    let count = spec
        .values
        .len()
        .checked_add(3)
        .ok_or("record action count overflow")?;
    preflight(c, "actions", count)?;
    preflight(c, "kinds", 1)?;
    preflight(c, "entities", 1)?;
    if let Some(journal) = &spec.journal {
        if c.owner("kinds", &super::journal::slot_kind(journal)) != Some(journal.as_str()) {
            return Err(format!(
                "record {:?} names journal {journal:?}, which must be declared by an earlier journal preset",
                spec.id
            ));
        }
        preflight(c, "blocks", 1)?;
    }

    let mut names = BTreeSet::new();
    for value in &spec.values {
        check_id(&value.id)?;
        if value.id == "none" || !names.insert(value.id.as_str()) {
            return Err(format!("duplicate or reserved record value {:?}", value.id));
        }
    }
    if !names.contains(spec.initial.as_str()) {
        return Err("record initial value is not declared".to_owned());
    }

    let kind = format!("{}_record_kind", spec.id);
    let state = format!("{}_record", spec.id);
    let values: Vec<&str> = spec.values.iter().map(|v| v.id.as_str()).collect();
    let mut pending = vec!["none"];
    pending.extend(values.iter().copied());
    c.add(
        &spec.id,
        "kinds",
        &kind,
        json!({"properties": {
            "official": {"type": "enum", "values": values, "default": spec.initial},
            "pending": {"type": "enum", "values": pending, "default": "none"},
            "revisions": {"type": "int", "default": 0, "min": 0,
                "max": spec.max_revisions, "overflow_policy": "reject",
                "underflow_policy": "reject"}
        }}),
    )?;
    c.add(
        &spec.id,
        "entities",
        &state,
        json!({"id": state, "kind": kind}),
    )?;

    for value in &spec.values {
        let rules = if value.draftable {
            draft_rules(&state, &value.id, value.draft_lines.as_deref(), &limits)?
        } else {
            vec![rule(
                always(),
                vec![reject("draft_forbidden", "That value cannot be drafted.")],
            )]
        };
        record_action(
            c,
            &spec,
            &format!("draft_{}", value.id),
            &format!("Draft {} to {}", spec.id, value.id),
            rules,
        )?;
    }
    // Restore stages the original value; it does not enact it.
    record_action(
        c,
        &spec,
        "restore",
        &format!("Restore {}", spec.id),
        draft_rules(&state, &spec.initial, None, &limits)?,
    )?;
    let absent = prop_is(&state, "pending", json!("none"));
    record_action(
        c,
        &spec,
        "discard",
        &format!("Discard {}", spec.id),
        vec![
            rule(
                absent.clone(),
                vec![reject("no_draft", "There is no pending draft.")],
            ),
            rule(
                always(),
                vec![
                    set_prop(&state, "pending", json!("none")),
                    emit("Pending draft discarded."),
                ],
            ),
        ],
    )?;
    let append = if let Some(journal) = &spec.journal {
        let block = format!("{}_journal_append", spec.id);
        c.ensure_blocks()?;
        c.add(
            &spec.id,
            "blocks",
            &block,
            json!({
                "params": {"slot": super::journal::slot_kind(journal)},
                "effects": super::journal::append_effects(journal, &spec.id, &state, &values)
            }),
        )?;
        Some(json!({"op": "call", "block": block, "args": {
            "slot": {"rel_target": super::journal::cursor(journal),
                "of": super::journal::control(journal)}
        }}))
    } else {
        None
    };
    let mut rules = BoundedList::new();
    rules.push(
        rule(
            absent,
            vec![reject("no_draft", "There is no pending draft.")],
        ),
        &limits,
    )?;
    for guard in &spec.commit_guards {
        rules.push(
            rule(
                guard.deny_when.clone(),
                vec![reject("commit_guard", &guard.text)],
            ),
            &limits,
        )?;
    }
    for value in &spec.values {
        let mut effects = BoundedList::new();
        // Append first: it captures the old official value before it changes.
        if let Some(call) = &append {
            effects.push(call.clone(), &limits)?;
        }
        effects.push(set_prop(&state, "official", json!(value.id)), &limits)?;
        effects.push(set_prop(&state, "pending", json!("none")), &limits)?;
        effects.push(
            json!({"op": "adjust_int", "entity": state, "prop": "revisions", "delta": 1}),
            &limits,
        )?;
        if let Some(lines) = &value.commit_lines {
            push_lines(&mut effects, lines, &limits)?;
        } else {
            effects.push(emit(&format!("Committed {state}: {}.", value.id)), &limits)?;
        }
        push_effects(&mut effects, &spec.on_commit, &limits)?;
        push_effects(&mut effects, &value.on_commit, &limits)?;
        rules.push(
            rule(
                prop_is(&state, "pending", json!(value.id)),
                effects.finish(),
            ),
            &limits,
        )?;
    }
    record_action(
        c,
        &spec,
        "commit",
        &format!("Commit {}", spec.id),
        rules.finish(),
    )
}

pub(super) fn lower_deductions(c: &mut Composer, spec: Deductions) -> LowerResult<()> {
    let limits = c.limits.clone();
    if spec.pairs.is_empty() {
        return Err("deductions needs at least one pair".to_owned());
    }
    preflight(c, "kinds", 1)?;
    preflight(c, "entities", spec.pairs.len())?;
    preflight(c, "actions", 1)?;
    if find_decl(&c.core["kinds"], &spec.evidence_kind).is_none() {
        return Err("deduction evidence kind must already be declared".to_owned());
    }
    let mut ids = BTreeSet::new();
    let mut pairs = BTreeSet::new();
    for pair in &spec.pairs {
        check_id(&pair.id)?;
        let [a, b] = &pair.evidence;
        if a == b || !ids.insert(pair.id.as_str()) {
            return Err("self pair or duplicate deduction identifier".to_owned());
        }
        let key = if a < b { (a, b) } else { (b, a) };
        if !pairs.insert(key) {
            return Err("duplicate unordered deduction pair".to_owned());
        }
        for id in [a, b] {
            let kind = find_decl(&c.core["entities"], id)
                .and_then(|entity| entity.get("kind"))
                .and_then(Value::as_str);
            if kind != Some(spec.evidence_kind.as_str()) {
                return Err(format!("wrong or missing evidence entity {id:?}"));
            }
        }
    }
    let kind = format!("{}_insight_kind", spec.id);
    c.add(
        &spec.id,
        "kinds",
        &kind,
        json!({"properties": {"seen": {"type": "bool", "default": false}}}),
    )?;
    let mut rules = BoundedList::new();
    let mut lines = BoundedList::new();
    push_lines(&mut lines, &spec.self_lines, &limits)?;
    rules.push(rule(equal("$a", "$b"), lines.finish()), &limits)?;
    for pair in &spec.pairs {
        let state = format!("{}_insight_{}", spec.id, pair.id);
        c.add(
            &spec.id,
            "entities",
            &state,
            json!({"id": state, "kind": kind}),
        )?;
        let [a, b] = &pair.evidence;
        let either_order = json!({"op": "or", "items": [
            both(equal("$a", a), equal("$b", b)),
            both(equal("$a", b), equal("$b", a))
        ]});
        let mut repeat = BoundedList::new();
        push_lines(&mut repeat, &pair.repeat_lines, &limits)?;
        rules.push(
            rule(
                both(either_order.clone(), prop_is(&state, "seen", json!(true))),
                repeat.finish(),
            ),
            &limits,
        )?;
        let mut first = BoundedList::new();
        first.push(set_prop(&state, "seen", json!(true)), &limits)?;
        push_lines(&mut first, &pair.first_lines, &limits)?;
        push_effects(&mut first, &pair.on_discover, &limits)?;
        rules.push(rule(either_order, first.finish()), &limits)?;
    }
    let mut fallback = BoundedList::new();
    push_lines(&mut fallback, &spec.no_match_lines, &limits)?;
    rules.push(rule(always(), fallback.finish()), &limits)?;
    let id = format!("{}_compare", spec.id);
    c.add(
        &spec.id,
        "actions",
        &id,
        json!({
            "id": id, "label": "Compare evidence",
            "params": {"a": spec.evidence_kind, "b": spec.evidence_kind},
            "allow_when": spec.allow_when, "discover_when": spec.discover_when,
            "rules": rules.finish()
        }),
    )
}
