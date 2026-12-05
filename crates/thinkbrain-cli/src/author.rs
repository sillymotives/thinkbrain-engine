//! Experimental creator-only lowering. The core never sees presets.
use serde::Deserialize;
use serde_json::{Map, Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::io::{self, Write};
use thinkbrain_core::{
    EXPERIMENTAL_SCHEMA_VERSION, Limits, compile_world_bytes_with_limits, parse_strict_json,
};

const AUTHOR_VERSION: &str = "thinkbrain-author-exp-0";
const MAPS: &[&str] = &["kinds", "relations", "predicates"];
const ARRAYS: &[&str] = &[
    "entities",
    "initial_relations",
    "actions",
    "triggers",
    "views",
    "endings",
];

type LowerResult<T> = Result<T, String>;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Document {
    schema_version: String,
    world_id: String,
    #[serde(default)]
    core: Map<String, Value>,
    #[serde(default)]
    presets: Vec<Spatial>,
    #[serde(default)]
    replacements: Vec<Replacement>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Replacement {
    owner: String,
    section: String,
    id: String,
    declaration: Value,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Spatial {
    kind: String,
    id: String,
    player: Player,
    rooms: Vec<Room>,
    #[serde(default)]
    exits: Vec<Exit>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Player {
    name: String,
    start: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Room {
    id: String,
    name: String,
    description: String,
    #[serde(default)]
    variants: Vec<RoomVariant>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RoomVariant {
    when: Value,
    text: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Exit {
    id: String,
    name: String,
    from: String,
    to: String,
    #[serde(default = "always")]
    discover_when: Value,
    #[serde(default = "always")]
    allow_when: Value,
    #[serde(default = "blocked_text")]
    blocked_text: String,
}

fn always() -> Value {
    json!({"op": "true"})
}

fn blocked_text() -> String {
    "That way is blocked.".to_owned()
}

fn lower_id(id: &str) -> bool {
    let mut bytes = id.bytes();
    id.len() <= 64
        && bytes.next().is_some_and(|b| b.is_ascii_lowercase())
        && bytes.all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_')
}

fn check_id(id: &str) -> LowerResult<()> {
    if !lower_id(id) {
        return Err(format!("invalid authoring identifier {id:?}"));
    }
    Ok(())
}

fn check_text(text: &str, max: usize, field: &str) -> LowerResult<()> {
    if text.is_empty() || text.len() > max {
        return Err(format!("{field} must contain 1..={max} UTF-8 bytes"));
    }
    Ok(())
}

// Count serialized bytes without allocating a second JSON buffer.
struct ByteCounter {
    len: usize,
    max: usize,
}

impl Write for ByteCounter {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        self.len = self
            .len
            .checked_add(buf.len())
            .filter(|n| *n <= self.max)
            .ok_or_else(|| io::Error::other("lowered JSON byte limit exceeded"))?;
        Ok(buf.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

#[derive(Clone, Copy)]
struct Usage {
    bytes: usize,
    nodes: usize,
}

impl Usage {
    fn grow(self, added: Self, overhead: usize, limits: &Limits) -> LowerResult<Self> {
        let bytes = self
            .bytes
            .checked_add(added.bytes)
            .and_then(|n| n.checked_add(overhead))
            .filter(|n| *n <= limits.max_source_bytes)
            .ok_or_else(|| String::from("lowered JSON byte limit exceeded"))?;
        let nodes = self
            .nodes
            .checked_add(added.nodes)
            .filter(|n| *n <= limits.max_json_nodes)
            .ok_or_else(|| String::from("lowered JSON node limit exceeded"))?;
        Ok(Self { bytes, nodes })
    }

    fn without(self, removed: Self) -> LowerResult<Self> {
        Ok(Self {
            bytes: self
                .bytes
                .checked_sub(removed.bytes)
                .ok_or_else(|| String::from("internal byte accounting mismatch"))?,
            nodes: self
                .nodes
                .checked_sub(removed.nodes)
                .ok_or_else(|| String::from("internal node accounting mismatch"))?,
        })
    }
}

fn measure(value: &Value, limits: &Limits) -> LowerResult<Usage> {
    fn visit(v: &Value, depth: usize, nodes: &mut usize, limits: &Limits) -> LowerResult<()> {
        if depth > limits.max_json_depth {
            return Err(String::from("lowered JSON depth limit exceeded"));
        }
        *nodes = nodes
            .checked_add(1)
            .filter(|n| *n <= limits.max_json_nodes)
            .ok_or_else(|| String::from("lowered JSON node limit exceeded"))?;
        match v {
            Value::Array(items) => {
                for item in items {
                    visit(item, depth + 1, nodes, limits)?;
                }
            }
            Value::Object(map) => {
                for item in map.values() {
                    visit(item, depth + 1, nodes, limits)?;
                }
            }
            _ => {}
        }
        Ok(())
    }
    let mut nodes = 0;
    visit(value, 0, &mut nodes, limits)?;
    let mut counter = ByteCounter {
        len: 0,
        max: limits.max_source_bytes,
    };
    serde_json::to_writer(&mut counter, value).map_err(|e| e.to_string())?;
    Ok(Usage {
        bytes: counter.len,
        nodes,
    })
}

// Large generated rule/variant lists are checked before every append, not
// materialized in full and rejected only after expansion.
struct BoundedList {
    items: Vec<Value>,
    usage: Usage,
}

impl BoundedList {
    fn new() -> Self {
        Self {
            items: Vec::new(),
            usage: Usage { bytes: 2, nodes: 1 },
        }
    }

    fn push(&mut self, value: Value, limits: &Limits) -> LowerResult<()> {
        self.usage = self.usage.grow(measure(&value, limits)?, 1, limits)?;
        self.items.push(value);
        Ok(())
    }

    fn finish(self) -> Vec<Value> {
        self.items
    }
}

fn section_limit(section: &str, limits: &Limits) -> usize {
    match section {
        "kinds" => limits.max_kinds,
        "relations" => limits.max_relations,
        "entities" => limits.max_entities,
        "actions" => limits.max_actions,
        "triggers" => limits.max_triggers,
        "views" => limits.max_views,
        "endings" => limits.max_endings,
        _ => limits.max_json_nodes,
    }
}

fn find_decl<'a>(section: &'a Value, id: &str) -> Option<&'a Value> {
    if let Some(map) = section.as_object() {
        map.get(id)
    } else {
        section
            .as_array()?
            .iter()
            .find(|v| v.get("id").and_then(Value::as_str) == Some(id))
    }
}

struct Composer {
    core: Value,
    owners: BTreeMap<(String, String), String>,
    usage: Usage,
    limits: Limits,
}

impl Composer {
    fn new(world_id: String, mut raw: Map<String, Value>, limits: Limits) -> LowerResult<Self> {
        check_id(&world_id)?;
        for key in raw.keys() {
            if !MAPS.contains(&key.as_str()) && !ARRAYS.contains(&key.as_str()) {
                return Err(format!("unknown core fragment section {key:?}"));
            }
        }
        for &section in MAPS {
            let value = raw.entry(section.to_owned()).or_insert_with(|| json!({}));
            let map = value
                .as_object()
                .ok_or_else(|| format!("core.{section} must be an object"))?;
            if map.len() > section_limit(section, &limits) {
                return Err(format!("core.{section} count limit exceeded"));
            }
        }
        for &section in ARRAYS {
            let value = raw.entry(section.to_owned()).or_insert_with(|| json!([]));
            let items = value
                .as_array()
                .ok_or_else(|| format!("core.{section} must be an array"))?;
            if items.len() > section_limit(section, &limits) {
                return Err(format!("core.{section} count limit exceeded"));
            }
            let mut seen = BTreeSet::new();
            for item in items {
                // Initial relation tuples have no declaration ID.
                let key = if section == "initial_relations" {
                    serde_json::to_string(item).map_err(|e| e.to_string())?
                } else {
                    item.get("id")
                        .and_then(Value::as_str)
                        .ok_or_else(|| format!("core.{section} declaration needs an id"))?
                        .to_owned()
                };
                if !seen.insert(key) {
                    return Err(format!("duplicate core.{section} declaration"));
                }
            }
        }
        raw.insert(
            "schema_version".to_owned(),
            json!(EXPERIMENTAL_SCHEMA_VERSION),
        );
        raw.insert("world_id".to_owned(), json!(world_id));
        let core = Value::Object(raw);
        let usage = measure(&core, &limits)?;
        Ok(Self {
            core,
            owners: BTreeMap::new(),
            usage,
            limits,
        })
    }

    fn add(&mut self, owner: &str, section: &str, id: &str, value: Value) -> LowerResult<()> {
        check_id(id)?;
        let collection = &self.core[section];
        if find_decl(collection, id).is_some() {
            return Err(format!("declaration collision at {section}.{id}"));
        }
        let (count, overhead) = if let Some(map) = collection.as_object() {
            (map.len(), id.len() + 4)
        } else {
            let items = collection
                .as_array()
                .ok_or_else(|| String::from("internal declaration section mismatch"))?;
            if value.get("id").and_then(Value::as_str) != Some(id) {
                return Err(String::from("internal declaration id mismatch"));
            }
            (items.len(), 1)
        };
        if count >= section_limit(section, &self.limits) {
            return Err(format!("{section} count limit exceeded"));
        }
        self.usage = self
            .usage
            .grow(measure(&value, &self.limits)?, overhead, &self.limits)?;
        if let Some(map) = self.core[section].as_object_mut() {
            map.insert(id.to_owned(), value);
        } else {
            self.core[section]
                .as_array_mut()
                .ok_or_else(|| String::from("internal declaration section mismatch"))?
                .push(value);
        }
        self.owners
            .insert((section.to_owned(), id.to_owned()), owner.to_owned());
        Ok(())
    }

    fn edge(&mut self, rel: &str, from: &str, to: &str) -> LowerResult<()> {
        let edge = json!({"rel": rel, "from": from, "to": to});
        let items = self.core["initial_relations"]
            .as_array_mut()
            .ok_or_else(|| String::from("internal initial relations mismatch"))?;
        if items.contains(&edge) {
            return Err(format!("duplicate initial edge {rel}: {from} -> {to}"));
        }
        self.usage = self
            .usage
            .grow(measure(&edge, &self.limits)?, 1, &self.limits)?;
        items.push(edge);
        Ok(())
    }

    fn replace(&mut self, replacement: Replacement) -> LowerResult<()> {
        let Replacement {
            owner,
            section,
            id,
            declaration,
        } = replacement;
        let key = (section.clone(), id.clone());
        if self.owners.get(&key) != Some(&owner) {
            return Err(format!(
                "no generated declaration {section}.{id} owned by {owner}"
            ));
        }
        if !declaration.is_object() {
            return Err(String::from("replacement declaration must be an object"));
        }
        let collection = &mut self.core[section.as_str()];
        let target = if let Some(map) = collection.as_object_mut() {
            map.get_mut(&id)
        } else {
            if declaration.get("id").and_then(Value::as_str) != Some(id.as_str()) {
                return Err(String::from("replacement must preserve declaration id"));
            }
            collection.as_array_mut().and_then(|items| {
                items
                    .iter_mut()
                    .find(|v| v.get("id").and_then(Value::as_str) == Some(id.as_str()))
            })
        }
        .ok_or_else(|| String::from("internal replacement target missing"))?;
        self.usage = self.usage.without(measure(target, &self.limits)?)?.grow(
            measure(&declaration, &self.limits)?,
            0,
            &self.limits,
        )?;
        *target = declaration;
        // Removing the ownership entry also rejects repeat replacements.
        self.owners.remove(&key);
        Ok(())
    }

    fn finish(self) -> LowerResult<Vec<u8>> {
        // Account for root depth and check actual emitted bytes independently.
        measure(&self.core, &self.limits)?;
        let bytes = serde_json::to_vec(&self.core).map_err(|e| e.to_string())?;
        validate_core(&bytes, &self.limits)?;
        Ok(bytes)
    }
}

fn validate_core(bytes: &[u8], limits: &Limits) -> LowerResult<()> {
    compile_world_bytes_with_limits(bytes, limits.clone())
        .map(|_| ())
        .map_err(|error| {
            error
                .diagnostics
                .iter()
                .map(|d| format!("{:?} {}: {}", d.code, d.path, d.message))
                .collect::<Vec<_>>()
                .join("\n")
        })
}

/// Raw core worlds are a supported bypass; author documents lower once, offline.
pub fn emit_core(raw: &[u8], limits: &Limits) -> LowerResult<Vec<u8>> {
    let parsed = parse_strict_json(
        raw,
        limits.max_source_bytes,
        limits.max_json_depth,
        limits.max_json_nodes,
    )
    .map_err(|e| e.to_string())?;
    if parsed
        .as_obj()
        .and_then(|root| root.get("schema_version"))
        .and_then(thinkbrain_core::JsonVal::as_str)
        == Some(EXPERIMENTAL_SCHEMA_VERSION)
    {
        validate_core(raw, limits)?;
        return Ok(raw.to_vec());
    }
    let Document {
        schema_version,
        world_id,
        core,
        presets,
        replacements,
    } = serde_json::from_slice(raw).map_err(|e| e.to_string())?;
    if schema_version != AUTHOR_VERSION {
        return Err(format!("unsupported authoring schema {schema_version:?}"));
    }
    let mut composer = Composer::new(world_id, core, limits.clone())?;
    let mut instances = BTreeSet::new();
    for preset in presets {
        if preset.kind != "spatial" {
            return Err(format!("unknown preset kind {:?}", preset.kind));
        }
        check_id(&preset.id)?;
        if !instances.insert(preset.id.clone()) {
            return Err(format!("duplicate preset instance {:?}", preset.id));
        }
        lower_spatial(&mut composer, preset)?;
    }
    for replacement in replacements {
        composer.replace(replacement)?;
    }
    composer.finish()
}

fn equal(a: &str, b: &str) -> Value {
    json!({"op": "not", "item": {"op": "entity_neq", "a": a, "b": b}})
}

fn both(a: Value, b: Value) -> Value {
    json!({"op": "and", "items": [a, b]})
}

fn relation(from: &str, to: &str, mutable: bool) -> Value {
    json!({
        "from_kinds": [from],
        "to_kinds": [to],
        "cardinality": "many_to_one",
        "mutable": mutable
    })
}

fn rel_has(rel: &str, from: &str, to: &str) -> Value {
    json!({"op": "rel_has", "rel": rel, "from": from, "to": to})
}

fn here(from: &str, location: &str, player: &str, entity: &str) -> Value {
    json!({
        "op": "same_rel_target",
        "rel_a": from,
        "a": entity,
        "rel_b": location,
        "b": player
    })
}

fn call_visible(predicate: &str, entity: &str) -> Value {
    json!({"op": "call_pred", "name": predicate, "args": {"exit": entity}})
}

fn lower_spatial(c: &mut Composer, spec: Spatial) -> LowerResult<()> {
    let Spatial {
        kind: _,
        id,
        player,
        rooms,
        exits,
    } = spec;
    let limits = c.limits.clone();
    // Preflight the maximum number of entities before building any expansion.
    let added = rooms
        .len()
        .checked_add(exits.len())
        .and_then(|n| n.checked_add(1))
        .ok_or_else(|| String::from("spatial entity count overflow"))?;
    let existing = c.core["entities"].as_array().map_or(0, Vec::len);
    if existing
        .checked_add(added)
        .is_none_or(|n| n > limits.max_entities)
    {
        return Err(String::from("spatial entity count limit exceeded"));
    }
    if rooms.is_empty() {
        return Err(String::from("spatial preset requires at least one room"));
    }
    let named = |suffix: &str| format!("{id}_{suffix}");
    let room_id = |room: &str| named(&format!("room_{room}"));
    let exit_id = |exit: &str| named(&format!("exit_{exit}"));
    let actor_kind = named("actor_kind");
    let room_kind = named("room_kind");
    let exit_kind = named("exit_kind");
    let actor = named("player");
    let location = named("location");
    let from = named("from");
    let to = named("to");
    let visible = named("visible");
    let move_id = named("move");
    let scene = named("scene");

    check_text(&player.name, 64, "player.name")?;
    let mut room_ids = BTreeSet::new();
    for room in &rooms {
        check_id(&room.id)?;
        check_id(&room_id(&room.id))?;
        check_text(&room.name, 64, "room.name")?;
        check_text(&room.description, 1024, "room.description")?;
        if !room_ids.insert(room.id.as_str()) {
            return Err(format!("duplicate room {:?}", room.id));
        }
    }
    if !room_ids.contains(player.start.as_str()) {
        return Err(String::from("player.start must name a room in this preset"));
    }
    let mut exit_ids = BTreeSet::new();
    for exit in &exits {
        check_id(&exit.id)?;
        check_id(&exit_id(&exit.id))?;
        check_text(&exit.name, 64, "exit.name")?;
        check_text(&exit.blocked_text, 1024, "exit.blocked_text")?;
        if !exit_ids.insert(exit.id.as_str()) {
            return Err(format!("duplicate exit {:?}", exit.id));
        }
        if !room_ids.contains(exit.from.as_str()) || !room_ids.contains(exit.to.as_str()) {
            return Err(format!("exit {:?} must connect declared rooms", exit.id));
        }
    }

    let name = json!({"type": "text", "max_bytes": 64, "default": ""});
    c.add(
        &id,
        "kinds",
        &actor_kind,
        json!({"properties": {"name": name}}),
    )?;
    c.add(
        &id,
        "kinds",
        &room_kind,
        json!({"properties": {
            "name": name,
            "summary": {"type": "text", "max_bytes": 1024, "default": ""}
        }}),
    )?;
    c.add(
        &id,
        "kinds",
        &exit_kind,
        json!({"properties": {"name": name}}),
    )?;
    c.add(
        &id,
        "relations",
        &location,
        relation(&actor_kind, &room_kind, true),
    )?;
    c.add(
        &id,
        "relations",
        &from,
        relation(&exit_kind, &room_kind, false),
    )?;
    c.add(
        &id,
        "relations",
        &to,
        relation(&exit_kind, &room_kind, false),
    )?;
    c.add(
        &id,
        "entities",
        &actor,
        json!({"id": actor, "kind": actor_kind, "props": {"name": player.name}}),
    )?;
    c.edge(&location, &actor, &room_id(&player.start))?;

    let mut descriptions = BoundedList::new();
    for room in rooms {
        let room_id = room_id(&room.id);
        c.add(
            &id,
            "entities",
            &room_id,
            json!({"id": room_id, "kind": room_kind, "props": {
                "name": room.name, "summary": room.description
            }}),
        )?;
        for variant in room.variants {
            check_text(&variant.text, 1024, "room.variant.text")?;
            descriptions.push(
                json!({
                    "when": both(rel_has(&location, &actor, &room_id), variant.when),
                    "text": variant.text
                }),
                &limits,
            )?;
        }
    }

    let mut visibility = BoundedList::new();
    let mut rules = BoundedList::new();
    for exit in exits {
        let exit_id = exit_id(&exit.id);
        c.add(
            &id,
            "entities",
            &exit_id,
            json!({"id": exit_id, "kind": exit_kind, "props": {"name": exit.name}}),
        )?;
        c.edge(&from, &exit_id, &room_id(&exit.from))?;
        c.edge(&to, &exit_id, &room_id(&exit.to))?;
        // Preserve every supplied predicate for compiler validation, including
        // a literal false. No hidden exits are advertised by the view or action.
        visibility.push(both(equal("$exit", &exit_id), exit.discover_when), &limits)?;
        rules.push(
            json!({
                "when": both(
                    equal("$exit", &exit_id),
                    json!({"op": "not", "item": exit.allow_when})
                ),
                "effects": [{"op": "reject", "code": "exit_blocked", "text": exit.blocked_text}]
            }),
            &limits,
        )?;
    }

    let visible_items = visibility.finish();
    let visible_expr = if visible_items.is_empty() {
        json!({"op": "false"})
    } else {
        json!({"op": "or", "items": visible_items})
    };
    c.add(
        &id,
        "predicates",
        &visible,
        json!({"params": {"exit": exit_kind}, "expr": visible_expr}),
    )?;

    rules.push(
        json!({"effects": [
            {"op": "set_rel", "rel": location, "from": actor,
                "to": {"rel_target": to, "of": "$exit"}},
            {"op": "emit", "text": "You go through {$exit.name}."}
        ]}),
        &limits,
    )?;
    c.add(
        &id,
        "actions",
        &move_id,
        json!({
            "id": move_id,
            "category": "movement",
            "label": "Go through {$exit.name}",
            "params": {"exit": {"kind": exit_kind, "scope": {
                "op": "rel_to", "rel": from, "target": {"rel_target": location, "of": actor}
            }}},
            "allow_when": here(&from, &location, &actor, "$exit"),
            "discover_when": call_visible(&visible, "$exit"),
            "rules": rules.finish()
        }),
    )?;

    let fallback = format!(
        "{{rel_target({location}, {actor}).name}}: {{rel_target({location}, {actor}).summary}}"
    );
    let variants = descriptions.finish();
    let description = if variants.is_empty() {
        json!({"kind": "text", "fallback": fallback})
    } else {
        json!({"kind": "text", "variants": variants, "fallback": fallback})
    };
    c.add(
        &id,
        "views",
        &scene,
        json!({
            "id": scene, "title": "Current area", "sections": [
                description,
                {
                    "kind": "entity_list", "title": "Passages", "entity_kind": exit_kind,
                    "filter": both(
                        here(&from, &location, &actor, "$self"),
                        call_visible(&visible, "$self")
                    ),
                    "label": "{$self.name}"
                }
            ]
        }),
    )?;
    Ok(())
}

#[cfg(test)]
mod tests {
    //! Each limit is exercised alone, with explicit `Limits`, and the *reason* of the rejection is
    //! asserted. A control with the limit just relaxed proves nothing else was rejecting.

    use super::*;

    const SOURCE: &str = include_str!("../../../fixtures/authoring/spatial_workshop.json");

    /// Nodes as the lowering accountant counts them: every value, not object keys.
    fn count_nodes(v: &Value) -> usize {
        1 + match v {
            Value::Array(items) => items.iter().map(count_nodes).sum(),
            Value::Object(map) => map.values().map(count_nodes).sum(),
            _ => 0,
        }
    }

    fn lenient() -> Limits {
        Limits::workshop_experimental()
    }

    fn emit(raw: &str, limits: &Limits) -> LowerResult<Vec<u8>> {
        emit_core(raw.as_bytes(), limits)
    }

    #[test]
    fn input_node_overflow_is_rejected_by_the_parser_not_by_expansion() {
        let limits = Limits {
            max_json_nodes: 10,
            ..lenient()
        };
        let err = emit(SOURCE, &limits).unwrap_err();
        assert_eq!(err, "JSON node count exceeds limit 10");
        assert!(!err.contains("lowered"), "{err}");
        // Control: with the node limit relaxed the same input lowers.
        assert!(emit(SOURCE, &lenient()).is_ok());
    }

    #[test]
    fn generated_node_overflow_happens_after_a_small_input_parses() {
        let input: Value = serde_json::from_str(SOURCE).unwrap();
        let output: Value = serde_json::from_slice(&emit(SOURCE, &lenient()).unwrap()).unwrap();
        let (n_in, n_out) = (count_nodes(&input), count_nodes(&output));
        assert!(
            n_in < n_out,
            "expansion must grow the document ({n_in} vs {n_out})"
        );

        // Between the two: the input is admitted, the expansion is not.
        let limit = n_in + (n_out - n_in) / 2;
        let tight = Limits {
            max_json_nodes: limit,
            ..lenient()
        };
        let err = emit(SOURCE, &tight).unwrap_err();
        assert_eq!(err, "lowered JSON node limit exceeded");

        // Controls: the input alone fits that limit, and relaxing it to the generated size succeeds,
        // so the generated node count (not the input) is what was rejected.
        assert!(n_in <= limit);
        let relaxed = Limits {
            max_json_nodes: n_out,
            ..lenient()
        };
        assert!(emit(SOURCE, &relaxed).is_ok());
    }

    #[test]
    fn generated_byte_overflow_is_distinct_from_the_input_byte_limit() {
        let input_len = SOURCE.len();
        let out_len = emit(SOURCE, &lenient()).unwrap().len();
        assert!(input_len < out_len);
        let tight = Limits {
            max_source_bytes: input_len + (out_len - input_len) / 2,
            ..lenient()
        };
        let err = emit(SOURCE, &tight).unwrap_err();
        assert_eq!(err, "lowered JSON byte limit exceeded");
        // The input itself was admitted by the parser (otherwise the message would name the payload).
        assert!(input_len <= tight.max_source_bytes);
    }

    #[test]
    fn entity_overflow_is_reported_by_the_spatial_preflight() {
        // The fixture adds 3 rooms + 3 exits + 1 player = 7 entities to 1 existing one.
        let exact = Limits {
            max_entities: 8,
            ..lenient()
        };
        assert!(emit(SOURCE, &exact).is_ok(), "8 entities must fit exactly");
        let one_short = Limits {
            max_entities: 7,
            ..lenient()
        };
        let err = emit(SOURCE, &one_short).unwrap_err();
        assert_eq!(err, "spatial entity count limit exceeded");
        // The node and byte limits were not what failed.
        assert!(one_short.max_json_nodes >= 700_000);
    }

    #[test]
    fn entity_overflow_is_rejected_before_any_expansion_is_built() {
        // 7,000 exits is far more than 256 entities; the preflight must refuse it for that reason,
        // not because the expansion ran out of nodes first.
        let mut doc: Value = serde_json::from_str(SOURCE).unwrap();
        let exits: Vec<Value> = (0..7_000)
            .map(|n| json!({"id": format!("e{n}"), "name": "way", "from": "hall", "to": "vault"}))
            .collect();
        doc["presets"][0]["exits"] = json!(exits);
        let err = emit_core(&serde_json::to_vec(&doc).unwrap(), &lenient()).unwrap_err();
        assert_eq!(err, "spatial entity count limit exceeded");
    }
}
