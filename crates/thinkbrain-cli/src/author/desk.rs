//! Record desk preset (PALIMPSEST-002 T3): read-only record views and an atomic
//! multi-draft discard for a group of previously declared records.
//!
//! Everything lowers to ordinary Core: conditional text view sections and one hidden
//! action. Wording follows the frozen Python Living Records engine and can be overridden.
use super::{Composer, LowerResult};
use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::BTreeSet;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct RecordDesk {
    pub(super) id: String,
    /// Record preset IDs, in display order. Each must be declared earlier.
    records: Vec<String>,
    /// Ledger view: one line per record, "NAME — Title: LABEL" plus " [DRAFT -> V]".
    #[serde(default)]
    ledger: Option<ViewName>,
    /// Inspection view: one section per record, titled with the record's display name.
    #[serde(default)]
    inspect: Option<ViewName>,
    /// Diff view: pending amendments (with any blocking guard) first, then `sections`.
    #[serde(default)]
    diff: Option<DiffView>,
    /// Property-list view of each record's pending value, labelled with its display name,
    /// in one section titled "Pending drafts" (for text-layer selectors such as bare `stamp`).
    #[serde(default)]
    pending: Option<ViewName>,
    /// Generate `<id>_discard_all`. Default true.
    #[serde(default = "yes")]
    discard_all: bool,
    #[serde(default)]
    discard_none_text: Option<String>,
    /// `{count}` is replaced by the number of drafts discarded.
    #[serde(default)]
    discard_done_text: Option<String>,
}

fn yes() -> bool {
    true
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ViewName {
    id: String,
    title: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct DiffView {
    id: String,
    title: String,
    /// Raw Core view sections rendered after the pending amendments.
    #[serde(default)]
    sections: Vec<Value>,
}

/// Author data used as literal text inside a Core template.
fn lit(s: &str) -> String {
    s.replace('{', "{{").replace('}', "}}")
}

fn is(entity: &str, prop: &str, value: &str) -> Value {
    json!({"op": "prop_eq", "entity": entity, "prop": prop, "value": value})
}

fn and(items: Vec<Value>) -> Value {
    json!({"op": "and", "items": items})
}

fn text_section(title: Option<&str>, variants: Vec<Value>) -> Value {
    let mut s = json!({"kind": "text", "variants": variants, "fallback": ""});
    if let Some(t) = title {
        s["title"] = json!(t);
    }
    s
}

pub(super) fn lower_desk(c: &mut Composer, spec: RecordDesk) -> LowerResult<()> {
    if spec.records.is_empty() {
        return Err("record desk needs at least one record".to_owned());
    }
    let mut seen = BTreeSet::new();
    for r in &spec.records {
        if !seen.insert(r.as_str()) {
            return Err(format!("record desk lists {r:?} twice"));
        }
        if !c.records.contains_key(r) {
            return Err(format!(
                "record desk names {r:?}, which must be declared by an earlier record preset"
            ));
        }
    }
    // Validate author text before building anything.
    if spec
        .discard_done_text
        .as_ref()
        .is_some_and(|d| !d.contains("{count}"))
    {
        return Err("discard_done_text must contain {count}".to_owned());
    }
    // Take what this preset needs out of the registry, so `c` can be extended below.
    let records: Vec<super::records::RecordInfo> =
        spec.records.iter().map(|r| c.records[r].clone()).collect();

    let mut views = Vec::new();
    if let Some(v) = &spec.ledger {
        let mut sections = Vec::new();
        for r in &records {
            let head = match &r.title {
                Some(t) => format!("{} — {}", lit(&r.name), lit(t)),
                None => lit(&r.name),
            };
            let mut variants = Vec::new();
            for (o, _, label, _, _) in &r.values {
                variants.push(json!({"when": and(vec![is(&r.state, "official", o), is(&r.state, "pending", "none")]),
                    "text": format!("{head}: {}", lit(label))}));
                // A pending draft never equals the official value: drafting it clears the draft.
                for (p, pname, _, _, _) in r.values.iter().filter(|v| &v.0 != o) {
                    variants.push(json!({"when": and(vec![is(&r.state, "official", o), is(&r.state, "pending", p)]),
                        "text": format!("{head}: {} [DRAFT -> {}]", lit(label), lit(pname))}));
                }
            }
            sections.push(text_section(None, variants));
        }
        views.push((
            v.id.clone(),
            json!({"id": v.id, "title": v.title, "sections": sections}),
        ));
    }
    if let Some(v) = &spec.inspect {
        // Four sections per record, all titled with its display name; a reader selecting
        // that title gets heading, official status, any pending draft and allowed values.
        let mut sections = Vec::new();
        for r in &records {
            let mut head = match &r.title {
                Some(t) => format!("{} — {}", lit(&r.name), lit(t)),
                None => lit(&r.name),
            };
            if let Some(d) = &r.description {
                head = format!("{head}\n{}", lit(d));
            }
            let always = json!({"op": "true"});
            sections.push(text_section(
                Some(&r.name),
                vec![json!({"when": always, "text": head})],
            ));
            let official: Vec<Value> = r
                .values
                .iter()
                .map(|(o, _, label, _, _)| {
                    json!({"when": is(&r.state, "official", o),
                        "text": format!("Official status: {}", lit(label))})
                })
                .collect();
            sections.push(text_section(Some(&r.name), official));
            let pending: Vec<Value> = r
                .values
                .iter()
                .map(|(p, _, label, _, _)| {
                    json!({"when": is(&r.state, "pending", p),
                        "text": format!("Pending draft: {}", lit(label))})
                })
                .collect();
            sections.push(text_section(Some(&r.name), pending));
            let allowed: Vec<String> = r.values.iter().filter(|v| v.4).map(|v| lit(&v.1)).collect();
            sections.push(text_section(
                Some(&r.name),
                vec![json!({"when": always, "text": format!("Allowed values: {}", allowed.join(", "))})],
            ));
        }
        views.push((
            v.id.clone(),
            json!({"id": v.id, "title": v.title, "sections": sections}),
        ));
    }
    if let Some(v) = &spec.diff {
        let mut sections = Vec::new();
        for r in &records {
            let mut variants = Vec::new();
            for (o, oname, _, _, _) in &r.values {
                for (p, pname, _, summary, _) in r.values.iter().filter(|v| &v.0 != o) {
                    let mut line = format!("{}: {} -> {}", lit(&r.full), lit(oname), lit(pname));
                    if let Some(sm) = summary {
                        line = format!("{line} ({})", lit(sm));
                    }
                    variants.push(json!({"when": and(vec![is(&r.state, "official", o), is(&r.state, "pending", p)]),
                        "text": line}));
                }
            }
            sections.push(text_section(None, variants));
            if !r.guards.is_empty() {
                // First blocking guard, as Python reports it; guard text is author template text.
                let drafted = json!({"op": "not", "item": is(&r.state, "pending", "none")});
                let variants: Vec<Value> = r
                    .guards
                    .iter()
                    .map(|(deny, text)| {
                        json!({"when": and(vec![drafted.clone(), deny.clone()]),
                            "text": format!("  Commit requirement: {text}")})
                    })
                    .collect();
                sections.push(text_section(None, variants));
            }
        }
        sections.extend(v.sections.iter().cloned());
        views.push((
            v.id.clone(),
            json!({"id": v.id, "title": v.title, "sections": sections}),
        ));
    }
    if let Some(v) = &spec.pending {
        let entries: Vec<Value> = records
            .iter()
            .map(|r| json!({"entity": r.state, "prop": "pending", "label": r.name}))
            .collect();
        views.push((
            v.id.clone(),
            json!({"id": v.id, "title": v.title, "sections": [
                {"kind": "property_list", "title": "Pending drafts", "entries": entries}
            ]}),
        ));
    }
    super::records::preflight(c, "views", views.len())?;
    for (id, view) in views {
        c.add(&spec.id, "views", &id, view)?;
    }

    if spec.discard_all {
        let n = records.len();
        let kind = format!("{}_desk_kind", spec.id);
        let desk = format!("{}_desk", spec.id);
        let max = i64::try_from(n).map_err(|_| "too many records")?;
        let none_text = spec
            .discard_none_text
            .clone()
            .unwrap_or_else(|| "There are no pending drafts to discard.".to_owned());
        let done = spec
            .discard_done_text
            .clone()
            .unwrap_or_else(|| "Discarded {count} pending draft(s).".to_owned());
        // Author text is literal; only `{count}` becomes a Core template.
        let none_text = lit(&none_text);
        let done = done
            .split("{count}")
            .map(lit)
            .collect::<Vec<_>>()
            .join(&format!("{{{desk}.discarded}}"));
        let all_clear = and(records
            .iter()
            .map(|r| is(&r.state, "pending", "none"))
            .collect());
        let mut effects =
            vec![json!({"op": "set_prop", "entity": desk, "prop": "discarded", "value": 0})];
        for r in &records {
            effects.push(json!({"op": "first_match", "arms": [{
                "when": {"op": "not", "item": is(&r.state, "pending", "none")},
                "effects": [
                    {"op": "set_prop", "entity": r.state, "prop": "pending", "value": "none"},
                    {"op": "adjust_int", "entity": desk, "prop": "discarded", "delta": 1}
                ]
            }]}));
        }
        effects.push(json!({"op": "emit", "text": done}));
        super::records::preflight(c, "kinds", 1)?;
        super::records::preflight(c, "entities", 1)?;
        super::records::preflight(c, "actions", 1)?;
        c.add(
            &spec.id,
            "kinds",
            &kind,
            json!({"properties": {"discarded": {
            "type": "int", "default": 0, "min": 0, "max": max,
            "overflow_policy": "reject", "underflow_policy": "reject"}}}),
        )?;
        c.add(
            &spec.id,
            "entities",
            &desk,
            json!({"id": desk, "kind": kind}),
        )?;
        let action = format!("{}_discard_all", spec.id);
        c.add(&spec.id, "actions", &action, json!({
            "id": action, "label": "Discard all pending drafts", "params": {},
            "allow_when": {"op": "true"}, "discover_when": {"op": "false"},
            "rules": [
                {"when": all_clear, "effects": [{"op": "reject", "code": "no_drafts", "text": none_text}]},
                {"effects": effects}
            ]
        }))?;
    }
    Ok(())
}
