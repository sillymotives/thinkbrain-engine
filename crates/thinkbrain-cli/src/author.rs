//! Experimental creator-only lowering. The core never sees presets.
use crate::text::LimitUsage;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::io::{self, Write};
use thinkbrain_core::model::EXPERIMENTAL_SCHEMA_VERSION_1;
use thinkbrain_core::{JsonVal, Limits, compile_world_bytes_with_limits, parse_strict_json};

mod desk;
#[cfg(test)]
mod desk_tests;
#[cfg(test)]
mod errata_history_tests;
mod journal;
#[cfg(test)]
mod journal_tests;
mod records;
#[cfg(test)]
mod records_tests;
#[cfg(test)]
mod revision_journal_tests;

const AUTHOR_VERSION_1: &str = "thinkbrain-author-exp-1";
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
    presets: Vec<Preset>,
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
#[serde(tag = "kind", rename_all = "snake_case")]
enum Preset {
    Spatial(Spatial),
    Discoveries(Discoveries),
    Record(records::Record),
    Deductions(records::Deductions),
    Journal(journal::Journal),
    RecordDesk(desk::RecordDesk),
}

impl Preset {
    fn id(&self) -> &str {
        match self {
            Self::Spatial(spec) => &spec.id,
            Self::Discoveries(spec) => &spec.id,
            Self::Record(spec) => &spec.id,
            Self::Deductions(spec) => &spec.id,
            Self::Journal(spec) => &spec.id,
            Self::RecordDesk(spec) => &spec.id,
        }
    }

    fn kind_name(&self) -> &'static str {
        match self {
            Self::Spatial(_) => "spatial",
            Self::Discoveries(_) => "discoveries",
            Self::Record(_) => "record",
            Self::Deductions(_) => "deductions",
            Self::Journal(_) => "journal",
            Self::RecordDesk(_) => "record_desk",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub(crate) struct ActionParamInfo {
    pub(crate) name: String,
    pub(crate) kind: String,
    pub(crate) scoped: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub(crate) struct ActionInfo {
    pub(crate) id: String,
    pub(crate) category: String,
    pub(crate) label: String,
    pub(crate) params: Vec<ActionParamInfo>,
    pub(crate) owner: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) preset_kind: Option<String>,
    pub(crate) replaced: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub(crate) struct ActionListOutput {
    pub(crate) world_id: String,
    pub(crate) input_schema: String,
    pub(crate) admission_tier: String,
    pub(crate) action_count: usize,
    pub(crate) actions: Vec<ActionInfo>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub(crate) struct SectionUsage {
    pub(crate) count: usize,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) limit: Option<usize>,
    pub(crate) bytes: usize,
    pub(crate) nodes: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub(crate) struct OwnerUsage {
    pub(crate) owner: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) preset_kind: Option<String>,
    pub(crate) declarations: usize,
    pub(crate) bytes: usize,
    pub(crate) nodes: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub(crate) struct ViewUsage {
    pub(crate) id: String,
    pub(crate) title: String,
    pub(crate) sections: usize,
    pub(crate) owner: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) preset_kind: Option<String>,
    pub(crate) bytes: usize,
    pub(crate) nodes: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub(crate) struct CompileReportOutput {
    pub(crate) world_id: String,
    pub(crate) input_schema: String,
    pub(crate) admission_tier: String,
    pub(crate) authored_bytes: usize,
    pub(crate) authored_nodes: usize,
    pub(crate) lowered_bytes: LimitUsage,
    pub(crate) lowered_nodes: LimitUsage,
    pub(crate) sections: BTreeMap<String, SectionUsage>,
    pub(crate) by_owner: Vec<OwnerUsage>,
    pub(crate) views: Vec<ViewUsage>,
}

fn count_json_val_nodes(val: &JsonVal) -> usize {
    match val {
        JsonVal::Arr(items) => 1 + items.iter().map(count_json_val_nodes).sum::<usize>(),
        JsonVal::Obj(obj) => 1 + obj.values().map(count_json_val_nodes).sum::<usize>(),
        _ => 1,
    }
}

fn measure_unchecked(value: &Value) -> Usage {
    fn count_nodes(v: &Value) -> usize {
        match v {
            Value::Array(items) => 1 + items.iter().map(count_nodes).sum::<usize>(),
            Value::Object(map) => 1 + map.values().map(count_nodes).sum::<usize>(),
            _ => 1,
        }
    }
    let bytes = serde_json::to_vec(value).map_or(0, |b| b.len());
    Usage {
        bytes,
        nodes: count_nodes(value),
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Discoveries {
    id: String,
    acts: Vec<DiscoveryAct>,
    #[serde(default)]
    show_progress: bool,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct DiscoveryAct {
    id: String,
    domain: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Spatial {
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
        "blocks" => limits.max_blocks,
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
    replaced_owners: BTreeMap<(String, String), String>,
    preset_order: Vec<(String, String)>,
    preset_kinds: BTreeMap<String, String>,
    current_preset: Option<String>,
    edge_owners: Vec<String>,
    usage: Usage,
    limits: Limits,
    /// Records lowered so far, for presets declared after them (such as a record desk).
    records: BTreeMap<String, records::RecordInfo>,
}

impl Composer {
    fn new(world_id: String, mut raw: Map<String, Value>, limits: Limits) -> LowerResult<Self> {
        check_id(&world_id)?;
        for key in raw.keys() {
            let known =
                MAPS.contains(&key.as_str()) || ARRAYS.contains(&key.as_str()) || key == "blocks";
            if !known {
                return Err(format!("unknown core fragment section {key:?}"));
            }
        }
        if let Some(blocks) = raw.get("blocks") {
            let map = blocks
                .as_object()
                .ok_or_else(|| String::from("core.blocks must be an object"))?;
            if map.len() > limits.max_blocks {
                return Err(String::from("core.blocks count limit exceeded"));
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
        let initial_edge_count = raw
            .get("initial_relations")
            .and_then(Value::as_array)
            .map_or(0, Vec::len);
        raw.insert(
            "schema_version".to_owned(),
            json!(EXPERIMENTAL_SCHEMA_VERSION_1),
        );
        raw.insert("world_id".to_owned(), json!(world_id));
        let core = Value::Object(raw);
        let usage = measure(&core, &limits)?;
        Ok(Self {
            core,
            owners: BTreeMap::new(),
            replaced_owners: BTreeMap::new(),
            preset_order: Vec::new(),
            preset_kinds: BTreeMap::new(),
            current_preset: None,
            edge_owners: vec!["core".to_owned(); initial_edge_count],
            usage,
            limits,
            records: BTreeMap::new(),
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

    /// Create an empty `blocks` map on first use, charging its bytes.
    fn ensure_blocks(&mut self) -> LowerResult<()> {
        if self.core.get("blocks").is_none() {
            let empty = json!({});
            self.usage = self.usage.grow(
                measure(&empty, &self.limits)?,
                "blocks".len() + 4,
                &self.limits,
            )?;
            self.core["blocks"] = empty;
        }
        Ok(())
    }

    /// Owner of a generated declaration, if a preset created it.
    fn owner(&self, section: &str, id: &str) -> Option<&str> {
        self.owners
            .get(&(section.to_owned(), id.to_owned()))
            .map(String::as_str)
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
        self.edge_owners.push(
            self.current_preset
                .clone()
                .unwrap_or_else(|| "core".to_owned()),
        );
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
        self.replaced_owners.insert(key, owner);
        Ok(())
    }

    fn finish_with_metadata(self) -> Result<(Vec<u8>, CompiledWorldMeta), EmitError> {
        // Account for root depth and check actual emitted bytes independently.
        measure(&self.core, &self.limits)?;
        let bytes = serde_json::to_vec(&self.core).map_err(|e| EmitError::from(e.to_string()))?;
        validate_core_detailed(&bytes, &self.limits)?;
        let meta = CompiledWorldMeta {
            core: self.core,
            owners: self.owners,
            replaced_owners: self.replaced_owners,
            preset_order: self.preset_order,
            preset_kinds: self.preset_kinds,
            edge_owners: self.edge_owners,
        };
        Ok((bytes, meta))
    }
}

pub(crate) struct EmitError {
    pub(crate) message: String,
    pub(crate) core_diagnostics: Vec<thinkbrain_core::CompileDiagnostic>,
}

impl From<String> for EmitError {
    fn from(message: String) -> Self {
        Self {
            message,
            core_diagnostics: Vec::new(),
        }
    }
}

fn validate_core_detailed(bytes: &[u8], limits: &Limits) -> Result<(), EmitError> {
    compile_world_bytes_with_limits(bytes, limits.clone())
        .map(|_| ())
        .map_err(|error| {
            let message = error
                .diagnostics
                .iter()
                .map(|d| format!("{:?} {}: {}", d.code, d.path, d.message))
                .collect::<Vec<_>>()
                .join("\n");
            EmitError {
                message,
                core_diagnostics: error.diagnostics,
            }
        })
}

struct CompiledWorldMeta {
    core: Value,
    owners: BTreeMap<(String, String), String>,
    replaced_owners: BTreeMap<(String, String), String>,
    preset_order: Vec<(String, String)>,
    preset_kinds: BTreeMap<String, String>,
    edge_owners: Vec<String>,
}

struct LoweredBundle {
    bytes: Vec<u8>,
    world_id: String,
    input_schema: String,
    authored_bytes: usize,
    authored_nodes: usize,
    meta: CompiledWorldMeta,
}

fn lower_bundle(raw: &[u8], limits: &Limits) -> Result<LoweredBundle, EmitError> {
    let parsed = parse_strict_json(
        raw,
        limits.max_source_bytes,
        limits.max_json_depth,
        limits.max_json_nodes,
    )
    .map_err(|e| EmitError::from(e.to_string()))?;
    let authored_nodes = count_json_val_nodes(&parsed);
    let schema = parsed
        .as_obj()
        .and_then(|root| root.get("schema_version"))
        .and_then(thinkbrain_core::JsonVal::as_str)
        .map(str::to_owned);
    if schema.as_deref() == Some(EXPERIMENTAL_SCHEMA_VERSION_1) {
        validate_core_detailed(raw, limits)?;
        let core: Value =
            serde_json::from_slice(raw).map_err(|e| EmitError::from(e.to_string()))?;
        let world_id = core
            .get("world_id")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_owned();
        let edge_count = core
            .get("initial_relations")
            .and_then(Value::as_array)
            .map_or(0, Vec::len);
        return Ok(LoweredBundle {
            bytes: raw.to_vec(),
            world_id,
            input_schema: EXPERIMENTAL_SCHEMA_VERSION_1.to_owned(),
            authored_bytes: raw.len(),
            authored_nodes,
            meta: CompiledWorldMeta {
                core,
                owners: BTreeMap::new(),
                replaced_owners: BTreeMap::new(),
                preset_order: Vec::new(),
                preset_kinds: BTreeMap::new(),
                edge_owners: vec!["core".to_owned(); edge_count],
            },
        });
    }
    let Document {
        schema_version,
        world_id,
        core,
        presets,
        replacements,
    } = serde_json::from_slice(raw).map_err(|e| EmitError::from(e.to_string()))?;
    if schema_version != AUTHOR_VERSION_1 {
        return Err(EmitError::from(format!(
            "unsupported authoring schema {schema_version:?}"
        )));
    }
    let mut composer = Composer::new(world_id.clone(), core, limits.clone())?;
    let mut instances = BTreeSet::new();
    for preset in presets {
        let preset_id = preset.id().to_owned();
        let preset_kind = preset.kind_name().to_owned();
        check_id(&preset_id)?;
        if !instances.insert(preset_id.clone()) {
            return Err(EmitError::from(format!(
                "duplicate preset instance {:?}",
                preset_id
            )));
        }
        composer
            .preset_order
            .push((preset_id.clone(), preset_kind.clone()));
        composer.preset_kinds.insert(preset_id.clone(), preset_kind);
        composer.current_preset = Some(preset_id);
        match preset {
            Preset::Spatial(spec) => lower_spatial(&mut composer, spec)?,
            Preset::Discoveries(spec) => lower_discoveries(&mut composer, spec)?,
            Preset::Record(spec) => records::lower_record(&mut composer, spec)?,
            Preset::Deductions(spec) => records::lower_deductions(&mut composer, spec)?,
            Preset::Journal(spec) => journal::lower_journal(&mut composer, spec)?,
            Preset::RecordDesk(spec) => desk::lower_desk(&mut composer, spec)?,
        }
        composer.current_preset = None;
    }
    for replacement in replacements {
        composer.replace(replacement)?;
    }
    let (bytes, meta) = composer.finish_with_metadata()?;
    Ok(LoweredBundle {
        bytes,
        world_id,
        input_schema: schema_version,
        authored_bytes: raw.len(),
        authored_nodes,
        meta,
    })
}

/// Raw core worlds are a supported bypass; author documents lower once, offline.
pub fn emit_core(raw: &[u8], limits: &Limits) -> LowerResult<Vec<u8>> {
    emit_core_detailed(raw, limits).map_err(|e| e.message)
}

pub(crate) fn emit_core_detailed(raw: &[u8], limits: &Limits) -> Result<Vec<u8>, EmitError> {
    lower_bundle(raw, limits).map(|bundle| bundle.bytes)
}

pub(crate) fn list_actions(
    raw: &[u8],
    limits: &Limits,
    admission_tier: &str,
) -> Result<ActionListOutput, EmitError> {
    let bundle = lower_bundle(raw, limits)?;
    let mut actions = Vec::new();
    if let Some(items) = bundle.meta.core.get("actions").and_then(Value::as_array) {
        for item in items {
            let id = item
                .get("id")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_owned();
            let category = item
                .get("category")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_owned();
            let label = item
                .get("label")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_owned();
            let mut params = Vec::new();
            if let Some(pmap) = item.get("params").and_then(Value::as_object) {
                for (name, pval) in pmap {
                    let (kind, scoped) = match pval {
                        Value::String(k) => (k.clone(), false),
                        Value::Object(obj) => (
                            obj.get("kind")
                                .and_then(Value::as_str)
                                .unwrap_or("")
                                .to_owned(),
                            obj.contains_key("scope"),
                        ),
                        _ => (String::new(), false),
                    };
                    params.push(ActionParamInfo {
                        name: name.clone(),
                        kind,
                        scoped,
                    });
                }
            }
            let key = ("actions".to_owned(), id.clone());
            let (owner, replaced) = if let Some(owner) = bundle.meta.owners.get(&key) {
                (owner.clone(), false)
            } else if let Some(owner) = bundle.meta.replaced_owners.get(&key) {
                (owner.clone(), true)
            } else {
                ("core".to_owned(), false)
            };
            let preset_kind = bundle.meta.preset_kinds.get(&owner).cloned();
            actions.push(ActionInfo {
                id,
                category,
                label,
                params,
                owner,
                preset_kind,
                replaced,
            });
        }
    }
    Ok(ActionListOutput {
        world_id: bundle.world_id,
        input_schema: bundle.input_schema,
        admission_tier: admission_tier.to_owned(),
        action_count: actions.len(),
        actions,
    })
}

pub(crate) fn compile_report(
    raw: &[u8],
    limits: &Limits,
    admission_tier: &str,
) -> Result<CompileReportOutput, EmitError> {
    let bundle = lower_bundle(raw, limits)?;
    let lowered_usage = measure_unchecked(&bundle.meta.core);

    let mut sections = BTreeMap::new();
    let mut owner_totals: BTreeMap<String, (usize, usize, usize)> = BTreeMap::new();
    let mut record_owner = |owner: &str, u: Usage| {
        let entry = owner_totals.entry(owner.to_owned()).or_insert((0, 0, 0));
        entry.0 += 1;
        entry.1 += u.bytes;
        entry.2 += u.nodes;
    };

    let all_sections: [(&str, Option<usize>); 10] = [
        ("kinds", Some(limits.max_kinds)),
        ("relations", Some(limits.max_relations)),
        ("predicates", None),
        ("blocks", Some(limits.max_blocks)),
        ("entities", Some(limits.max_entities)),
        ("initial_relations", None),
        ("actions", Some(limits.max_actions)),
        ("triggers", Some(limits.max_triggers)),
        ("views", Some(limits.max_views)),
        ("endings", Some(limits.max_endings)),
    ];

    for (section, limit) in all_sections {
        let Some(val) = bundle.meta.core.get(section) else {
            sections.insert(
                section.to_owned(),
                SectionUsage {
                    count: 0,
                    limit,
                    bytes: 0,
                    nodes: 0,
                },
            );
            continue;
        };
        let sec_usage = measure_unchecked(val);
        let count = if let Some(map) = val.as_object() {
            for (id, decl) in map {
                let key = (section.to_owned(), id.clone());
                let owner = if let Some(o) = bundle.meta.owners.get(&key) {
                    o.as_str()
                } else if bundle.meta.replaced_owners.contains_key(&key) {
                    "replacements"
                } else {
                    "core"
                };
                record_owner(owner, measure_unchecked(decl));
            }
            map.len()
        } else if let Some(items) = val.as_array() {
            if section == "initial_relations" {
                for (idx, item) in items.iter().enumerate() {
                    let owner = bundle
                        .meta
                        .edge_owners
                        .get(idx)
                        .map(String::as_str)
                        .unwrap_or("core");
                    record_owner(owner, measure_unchecked(item));
                }
            } else {
                for item in items {
                    let id = item
                        .get("id")
                        .and_then(Value::as_str)
                        .unwrap_or("")
                        .to_owned();
                    let key = (section.to_owned(), id);
                    let owner = if let Some(o) = bundle.meta.owners.get(&key) {
                        o.as_str()
                    } else if bundle.meta.replaced_owners.contains_key(&key) {
                        "replacements"
                    } else {
                        "core"
                    };
                    record_owner(owner, measure_unchecked(item));
                }
            }
            items.len()
        } else {
            0
        };
        sections.insert(
            section.to_owned(),
            SectionUsage {
                count,
                limit,
                bytes: sec_usage.bytes,
                nodes: sec_usage.nodes,
            },
        );
    }

    let mut by_owner = Vec::new();
    let (core_decls, core_bytes, core_nodes) = owner_totals.remove("core").unwrap_or((0, 0, 0));
    by_owner.push(OwnerUsage {
        owner: "core".to_owned(),
        preset_kind: None,
        declarations: core_decls,
        bytes: core_bytes,
        nodes: core_nodes,
    });
    for (preset_id, preset_kind) in &bundle.meta.preset_order {
        let (decls, bytes, nodes) = owner_totals.remove(preset_id).unwrap_or((0, 0, 0));
        by_owner.push(OwnerUsage {
            owner: preset_id.clone(),
            preset_kind: Some(preset_kind.clone()),
            declarations: decls,
            bytes,
            nodes,
        });
    }
    if let Some((decls, bytes, nodes)) = owner_totals.remove("replacements") {
        by_owner.push(OwnerUsage {
            owner: "replacements".to_owned(),
            preset_kind: None,
            declarations: decls,
            bytes,
            nodes,
        });
    }

    let mut views = Vec::new();
    if let Some(items) = bundle.meta.core.get("views").and_then(Value::as_array) {
        for item in items {
            let id = item
                .get("id")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_owned();
            let title = item
                .get("title")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_owned();
            let section_count = item
                .get("sections")
                .and_then(Value::as_array)
                .map_or(0, Vec::len);
            let key = ("views".to_owned(), id.clone());
            let (owner, preset_kind) = if let Some(o) = bundle.meta.owners.get(&key) {
                (o.clone(), bundle.meta.preset_kinds.get(o).cloned())
            } else if let Some(o) = bundle.meta.replaced_owners.get(&key) {
                (
                    format!("{o} (replaced)"),
                    bundle.meta.preset_kinds.get(o).cloned(),
                )
            } else {
                ("core".to_owned(), None)
            };
            let u = measure_unchecked(item);
            views.push(ViewUsage {
                id,
                title,
                sections: section_count,
                owner,
                preset_kind,
                bytes: u.bytes,
                nodes: u.nodes,
            });
        }
    }

    Ok(CompileReportOutput {
        world_id: bundle.world_id,
        input_schema: bundle.input_schema,
        admission_tier: admission_tier.to_owned(),
        authored_bytes: bundle.authored_bytes,
        authored_nodes: bundle.authored_nodes,
        lowered_bytes: LimitUsage {
            used: bundle.bytes.len(),
            limit: limits.max_source_bytes,
        },
        lowered_nodes: LimitUsage {
            used: lowered_usage.nodes,
            limit: limits.max_json_nodes,
        },
        sections,
        by_owner,
        views,
    })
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

// A bounded proof slice: ten distinct authored acts (including an 8-of-10
// threshold) keep the generated predicate DAG within default depth/budgets.
// The flags are the ONLY persisted discovery state. Counts and domain
// membership are pure projections, never duplicate mutable counters.
const MAX_DISCOVERY_ACTS: usize = 10;

fn pred_call(name: &str) -> Value {
    json!({"op": "call_pred", "name": name})
}

fn seen_flag(state: &str, prop: &str) -> Value {
    json!({"op": "prop_eq", "entity": state, "prop": prop, "value": true})
}

fn threshold_id(owner: &str, group: &str, prefix: usize, need: usize, total: usize) -> String {
    if prefix == total {
        format!("{owner}_{group}_at_least_{need}")
    } else {
        format!("{owner}_{group}_prefix_{prefix}_{need}")
    }
}

// Acyclic prefix predicates. The two guarded branches are mutually exclusive,
// so at runtime only one recursive branch can be evaluated per level.
// Every generated declaration is metered by Composer::add.
fn lower_thresholds(
    c: &mut Composer,
    owner: &str,
    group: &str,
    atoms: &[Value],
) -> LowerResult<Vec<String>> {
    let total = atoms.len();
    let mut public = Vec::with_capacity(total);
    for prefix in 1..=total {
        for need in 1..=prefix {
            let id = threshold_id(owner, group, prefix, need, total);
            let expr = if need == prefix {
                json!({"op": "and", "items": &atoms[..prefix]})
            } else if need == 1 {
                json!({"op": "or", "items": &atoms[..prefix]})
            } else {
                let yes = threshold_id(owner, group, prefix - 1, need - 1, total);
                let no = threshold_id(owner, group, prefix - 1, need, total);
                let last = &atoms[prefix - 1];
                json!({"op": "or", "items": [
                    both(last.clone(), pred_call(&yes)),
                    both(json!({"op": "not", "item": last}), pred_call(&no))
                ]})
            };
            c.add(owner, "predicates", &id, json!({"expr": expr}))?;
            if prefix == total {
                public.push(id);
            }
        }
    }
    Ok(public)
}

fn count_section(predicates: &[String], label: &str, limits: &Limits) -> LowerResult<Value> {
    let mut variants = BoundedList::new();
    for (i, id) in predicates.iter().enumerate().rev() {
        variants.push(
            json!({
                "when": pred_call(id),
                "text": format!("{label}: {} / {}", i + 1, predicates.len())
            }),
            limits,
        )?;
    }
    Ok(json!({
        "kind": "text", "variants": variants.finish(),
        "fallback": format!("{label}: 0 / {}", predicates.len())
    }))
}

fn lower_discoveries(c: &mut Composer, spec: Discoveries) -> LowerResult<()> {
    let Discoveries {
        id,
        acts,
        show_progress,
    } = spec;
    if acts.is_empty()
        || acts.len() > MAX_DISCOVERY_ACTS
        || acts.len() > c.limits.max_props_per_kind
    {
        return Err(format!(
            "discoveries requires 1..={MAX_DISCOVERY_ACTS} distinct acts"
        ));
    }
    let state = format!("{id}_state");
    let kind = format!("{id}_discovery_kind");
    check_id(&state)?;
    check_id(&kind)?;
    let mut props = Map::new();
    let mut act_atoms = Vec::with_capacity(acts.len());
    let mut domains: BTreeMap<String, Vec<Value>> = BTreeMap::new();

    for act in acts {
        check_id(&act.id)?;
        check_id(&act.domain)?;
        let prop = format!("seen_{}", act.id);
        check_id(&prop)?;
        if props
            .insert(prop.clone(), json!({"type": "bool", "default": false}))
            .is_some()
        {
            return Err(format!("duplicate discovery act {:?}", act.id));
        }
        let atom = seen_flag(&state, &prop);
        let unseen = format!("{id}_unseen_{}", act.id);
        c.add(
            &id,
            "predicates",
            &unseen,
            json!({"expr": {"op": "not", "item": atom}}),
        )?;
        act_atoms.push(atom.clone());
        domains.entry(act.domain).or_default().push(atom);
    }
    c.add(&id, "kinds", &kind, json!({"properties": props}))?;
    c.add(&id, "entities", &state, json!({"id": state, "kind": kind}))?;
    let mut domain_atoms = Vec::with_capacity(domains.len());
    for (domain, members) in domains {
        let name = format!("{id}_domain_{domain}_seen");
        c.add(
            &id,
            "predicates",
            &name,
            json!({"expr": {"op": "or", "items": members}}),
        )?;
        domain_atoms.push(pred_call(&name));
    }
    let act_thresholds = lower_thresholds(c, &id, "acts", &act_atoms)?;
    let domain_thresholds = lower_thresholds(c, &id, "domains", &domain_atoms)?;
    if show_progress {
        let view_id = format!("{id}_progress");
        let acts = count_section(&act_thresholds, "Discoveries", &c.limits)?;
        let domains = count_section(&domain_thresholds, "Domains", &c.limits)?;
        c.add(
            &id,
            "views",
            &view_id,
            json!({"id": view_id, "title": "Curiosity", "sections": [acts, domains]}),
        )?;
    }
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
    fn explicit_exp1_authoring_keeps_shared_blocks_and_validates_admission() {
        let source = include_bytes!("../../../fixtures/second_pint/secret.json");
        let core = emit_core(source, &Limits::default()).unwrap();
        let lowered: Value = serde_json::from_slice(&core).unwrap();
        assert_eq!(lowered["schema_version"], EXPERIMENTAL_SCHEMA_VERSION_1);
        assert_eq!(lowered["blocks"].as_object().unwrap().len(), 3);
        assert_eq!(emit_core(&core, &Limits::default()).unwrap(), core);

        let tight = Limits {
            max_blocks: 2,
            ..Limits::default()
        };
        assert_eq!(
            emit_core(source, &tight).unwrap_err(),
            "core.blocks count limit exceeded"
        );

        let mut old: Value = serde_json::from_slice(source).unwrap();
        old["schema_version"] = json!("thinkbrain-author-exp-0");
        let err = emit_core(&serde_json::to_vec(&old).unwrap(), &Limits::default()).unwrap_err();
        assert!(err.contains("unsupported authoring schema"), "{err}");

        // Raw Core exp-0 is retired as well, not silently translated.
        let mut old_core: Value = serde_json::from_slice(&core).unwrap();
        old_core["schema_version"] = json!("thinkbrain-core-exp-0");
        assert!(emit_core(&serde_json::to_vec(&old_core).unwrap(), &Limits::default()).is_err());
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
