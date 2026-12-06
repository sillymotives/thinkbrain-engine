//! Strict compiler from untrusted JSON bytes into an opaque `CompiledWorld`.

use crate::compiler_expr::CompileCtx;
use crate::json_strict::{JsonObj, JsonVal, parse_strict_json};
use crate::model::{
    ActionDef, ActionRule, BlockDef, BoundPolicy, Cardinality, CompileDiagnostic, CompileError,
    CompiledWorld, DEFAULT_MAX_EFFECT_DEPTH, DiagnosticCode, EXPERIMENTAL_SCHEMA_VERSION,
    EXPERIMENTAL_SCHEMA_VERSION_1, Effect, EndingDef, EntityDef, KindDef, Limits, ParamScope,
    PredDef, PropType, PropertyEntryDef, RelDef, RelEdge, TriggerDef, Value, ViewDef,
    ViewSectionDef, WorldData, WriteSet,
};
use crate::profile::SnapshotFormat;
use crate::snapshot::PROFILE_ID_FIELD_WORST_BYTES;
use crate::state::{RelStore, StrictTargets};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};

const ALLOWED_ROOT_KEYS: &[&str] = &[
    "schema_version",
    "world_id",
    "kinds",
    "relations",
    "entities",
    "initial_relations",
    "predicates",
    "blocks",
    "actions",
    "triggers",
    "views",
    "endings",
];

pub fn compile_world_bytes(raw: &[u8]) -> Result<CompiledWorld, CompileError> {
    compile_world_bytes_with_limits(raw, Limits::default())
}

pub fn compile_world_bytes_with_limits(
    raw: &[u8],
    limits: Limits,
) -> Result<CompiledWorld, CompileError> {
    // The parsed JSON tree is the largest transient allocation. `compile_world_data` owns it
    // and drops it on return, so it is gone before canonical serialization and hashing.
    let (data, limits) = compile_world_data(raw, limits)?;

    let canonical = serde_json::to_vec(&data).map_err(|e| CompileError {
        diagnostics: vec![diag(
            DiagnosticCode::InvalidSchema,
            "$",
            format!("canonical digest serialization failed: {e}"),
        )],
    })?;
    let digest = hex_lower(&Sha256::digest(&canonical));

    // Palimpsest: under sparse persistence the snapshot closure is charged only for slots the
    // compiler proves writable, so it needs the compiled actions, triggers and blocks.
    let writable = if limits.snapshot_format == SnapshotFormat::SparseExp2 {
        // Sparse persistence is defined for exp-1 worlds only (no multiplication of legacy
        // exp-0 identities). `max_effect_depth` is `Some` exactly for exp-1 worlds.
        if limits.max_effect_depth.is_none() {
            return Err(CompileError {
                diagnostics: vec![diag(
                    DiagnosticCode::UnsupportedSchemaVersion,
                    "$.schema_version",
                    format!(
                        "sparse persistence (thinkbrain-snapshot-exp-2) requires schema_version {EXPERIMENTAL_SCHEMA_VERSION_1:?}"
                    ),
                )],
            });
        }
        let ws = crate::writeset::derive_write_set(&data);
        let mut diags = Vec::new();
        check_sparse_snapshot_closure(&data, &limits, &ws, &mut diags);
        if !diags.is_empty() {
            return Err(CompileError { diagnostics: diags });
        }
        Some(ws)
    } else {
        None
    };

    Ok(CompiledWorld {
        digest,
        data,
        limits,
        writable,
    })
}

fn compile_world_data(raw: &[u8], mut limits: Limits) -> Result<(WorldData, Limits), CompileError> {
    let parsed = match parse_strict_json(
        raw,
        limits.max_source_bytes,
        limits.max_json_depth,
        limits.max_json_nodes,
    ) {
        Ok(v) => v,
        Err(e) => {
            return Err(CompileError {
                diagnostics: vec![CompileDiagnostic {
                    code: DiagnosticCode::InvalidJson,
                    path: "$".to_owned(),
                    message: e.to_string(),
                }],
            });
        }
    };

    let Some(root) = parsed.as_obj() else {
        return Err(CompileError {
            diagnostics: vec![diag(
                DiagnosticCode::InvalidSchema,
                "$",
                "world root must be a JSON object",
            )],
        });
    };

    let mut diags = Vec::new();

    let mut exp1 = false;
    match root.get("schema_version").and_then(JsonVal::as_str) {
        Some(v) if v == EXPERIMENTAL_SCHEMA_VERSION => {}
        Some(v) if v == EXPERIMENTAL_SCHEMA_VERSION_1 => exp1 = true,
        Some(v) => {
            diags.push(diag(
                DiagnosticCode::UnsupportedSchemaVersion,
                "$.schema_version",
                format!(
                    "unsupported schema_version {v:?}; expected {EXPERIMENTAL_SCHEMA_VERSION:?}"
                ),
            ));
            return Err(CompileError { diagnostics: diags });
        }
        None => {
            diags.push(diag(
                DiagnosticCode::InvalidSchema,
                "$.schema_version",
                "missing or non-string schema_version",
            ));
            return Err(CompileError { diagnostics: diags });
        }
    }

    if exp1 && limits.max_effect_depth.is_none() {
        limits.max_effect_depth = Some(DEFAULT_MAX_EFFECT_DEPTH);
    }
    if !exp1 && limits.max_effect_depth.is_some() {
        // An exp-0 world must never acquire the exp-1 profile identity or depth pass.
        diags.push(diag(
            DiagnosticCode::UnsupportedSchemaVersion,
            "$.schema_version",
            "max_effect_depth is an exp-1 profile field; refused for an exp-0 world",
        ));
        return Err(CompileError { diagnostics: diags });
    }

    for key in root.keys() {
        if !ALLOWED_ROOT_KEYS.contains(&key.as_str()) || (key == "blocks" && !exp1) {
            diags.push(diag(
                DiagnosticCode::InvalidSchema,
                format!("$.{key}"),
                format!("unknown root key {key:?}"),
            ));
        }
    }

    let world_id = match root.get("world_id").and_then(JsonVal::as_str) {
        Some(id) if is_lower_ident(id) => id.to_owned(),
        _ => {
            diags.push(diag(
                DiagnosticCode::InvalidIdentifier,
                "$.world_id",
                "world_id must match [a-z][a-z0-9_]{0,63}",
            ));
            String::new()
        }
    };

    let kinds = parse_kinds(root.get("kinds"), &limits, &mut diags);
    let relations = parse_relations(root.get("relations"), &kinds, &limits, &mut diags);
    let entities = parse_entities(root.get("entities"), &kinds, &limits, &mut diags);
    let (initial_mutable_edges, immutable_edges) = parse_initial_relations(
        root.get("initial_relations"),
        &relations,
        &entities,
        &limits,
        &mut diags,
    );

    if !diags.is_empty() {
        return Err(CompileError { diagnostics: diags });
    }

    // Snapshot closure check: guarantee worst-case expanded valid state + max_mutable_edges
    // fits within `max_snapshot_bytes` and `max_snapshot_nodes` so every reachable session
    // can export and restore cleanly within limits.
    if limits.snapshot_format == SnapshotFormat::DenseExp1 {
        check_snapshot_closure(&kinds, &entities, &relations, &limits, &mut diags);
    }
    if !diags.is_empty() {
        return Err(CompileError { diagnostics: diags });
    }

    let (pred_sigs, raw_preds) = parse_pred_signatures(root.get("predicates"), &kinds, &mut diags);
    if !diags.is_empty() {
        return Err(CompileError { diagnostics: diags });
    }

    let (block_sigs, raw_blocks) =
        parse_block_signatures(root.get("blocks"), &kinds, &limits, &mut diags);
    if !diags.is_empty() {
        return Err(CompileError { diagnostics: diags });
    }

    let mut ctx = CompileCtx {
        kinds: &kinds,
        relations: &relations,
        entities: &entities,
        pred_sigs: &pred_sigs,
        block_sigs: &block_sigs,
        exp1,
        max_expr_depth: limits.max_predicate_depth,
        diagnostics: Vec::new(),
    };

    let predicates = parse_pred_bodies(&raw_preds, &pred_sigs, &mut ctx);
    let blocks = parse_block_bodies(&raw_blocks, &block_sigs, &mut ctx);
    let actions = parse_actions(root.get("actions"), &limits, &mut ctx);
    let triggers = parse_triggers(root.get("triggers"), &limits, &mut ctx);
    if ctx.diagnostics.is_empty() {
        analyze_blocks(&blocks, &actions, &triggers, &limits, &mut ctx);
    }
    let views = parse_views(root.get("views"), &limits, &mut ctx);
    let endings = parse_endings(root.get("endings"), &limits, &mut ctx);

    if !ctx.diagnostics.is_empty() {
        return Err(CompileError {
            diagnostics: ctx.diagnostics,
        });
    }

    let data = WorldData {
        schema_version: if exp1 {
            EXPERIMENTAL_SCHEMA_VERSION_1
        } else {
            EXPERIMENTAL_SCHEMA_VERSION
        }
        .to_owned(),
        world_id,
        kinds,
        relations,
        entities,
        initial_mutable_edges,
        immutable_edges,
        predicates,
        blocks,
        actions,
        triggers,
        views,
        endings,
    };

    Ok((data, limits))
}

fn diag(
    code: DiagnosticCode,
    path: impl Into<String>,
    msg: impl Into<String>,
) -> CompileDiagnostic {
    CompileDiagnostic {
        code,
        path: path.into(),
        message: msg.into(),
    }
}

fn check_keys(
    obj: &JsonObj,
    allowed: &[&str],
    path: &str,
    diags: &mut Vec<CompileDiagnostic>,
) -> bool {
    let mut ok = true;
    for key in obj.keys() {
        if !allowed.contains(&key.as_str()) {
            diags.push(diag(
                DiagnosticCode::InvalidSchema,
                format!("{path}.{key}"),
                format!("unknown key {key:?}"),
            ));
            ok = false;
        }
    }
    ok
}

fn check_snapshot_closure(
    kinds: &BTreeMap<String, KindDef>,
    entities: &BTreeMap<String, EntityDef>,
    relations: &BTreeMap<String, RelDef>,
    limits: &Limits,
    diags: &mut Vec<CompileDiagnostic>,
) {
    let has_mutable_rel = relations.values().any(|r| r.mutable);
    let has_any_prop = entities
        .values()
        .any(|e| kinds.get(&e.kind).is_some_and(|k| !k.properties.is_empty()));
    // Exact JSON nesting depth required to parse a valid snapshot:
    // - depth 4: `rels.<rel>[i][0]` (when any mutable relation exists)
    // - depth 3: `props.<entity>.<prop>` (when any entity has properties)
    // - depth 2: `props.<entity>` (minimal property-less, mutable-relation-less world)
    let required_depth = if has_mutable_rel {
        4
    } else if has_any_prop {
        3
    } else {
        2
    };
    if limits.max_json_depth < required_depth {
        diags.push(diag(
            DiagnosticCode::LimitExceeded,
            "$",
            format!(
                "max_json_depth ({}) is below required snapshot nesting depth ({required_depth})",
                limits.max_json_depth
            ),
        ));
    }

    // Mathematically conservative upper bound on pretty-printed JSON bytes and JSON AST nodes
    // for the largest reachable valid snapshot of this world.
    // Envelope covers root object + top-level keys (`snapshot_schema_version`, `world_id`,
    // `world_digest`, `execution_profile_id`, `step`, `rng_seed`, `rng_state`, `ended`, `props`,
    // `rels`) + formatting. The profile-identity line is accounted explicitly (one string node).
    let mut worst_bytes: usize = 1024usize.saturating_add(PROFILE_ID_FIELD_WORST_BYTES);
    let mut worst_nodes: usize = 16 + 1;

    for (eid, edef) in entities {
        // Pretty-printed entity entry: `    "<eid>": {\n    },\n`
        worst_bytes = worst_bytes.saturating_add(eid.len().saturating_add(32));
        worst_nodes = worst_nodes.saturating_add(1);
        if let Some(kdef) = kinds.get(&edef.kind) {
            for (pname, pt) in &kdef.properties {
                worst_nodes = worst_nodes.saturating_add(1);
                let val_bound = match pt {
                    PropType::Bool { .. } => 5, // "false"
                    PropType::Int { .. } => 22, // "\"-9223372036854775808\"" (canonical DecimalI64 string)
                    PropType::Enum { values, .. } => {
                        // Enum variants are ASCII identifiers [a-z0-9_], zero JSON escaping.
                        values
                            .iter()
                            .map(String::len)
                            .max()
                            .unwrap_or(0)
                            .saturating_add(2)
                    }
                    // JSON escaping can expand any ASCII control byte (0x00..=0x1F) to 6 bytes
                    // (`\u00XX`), plus 2 enclosing quote bytes.
                    PropType::Text { max_bytes, .. } => {
                        max_bytes.saturating_mul(6).saturating_add(2)
                    }
                };
                // Pretty-printed property entry: `      "<pname>": <val>,\n`
                worst_bytes = worst_bytes
                    .saturating_add(pname.len())
                    .saturating_add(val_bound)
                    .saturating_add(24);
            }
        }
    }

    for rel in relations.values() {
        if rel.mutable {
            // Relation-map entry metadata: `    "<rel>": [\n    ],\n` + 1 JSON array node.
            worst_bytes = worst_bytes.saturating_add(rel.name.len().saturating_add(32));
            worst_nodes = worst_nodes.saturating_add(1);
        }
    }

    if has_mutable_rel {
        // Entity IDs are ASCII [a-z0-9_] (zero JSON escaping). Each pretty-printed edge
        // `      [\n        "<from>",\n        "<to>"\n      ],\n` uses <= 2*max_eid_len + 48 bytes
        // and 3 JSON AST nodes (pair array + 2 strings).
        let max_eid_len = entities.keys().map(String::len).max().unwrap_or(0);
        let edge_bytes = max_eid_len.saturating_mul(2).saturating_add(48);
        worst_bytes =
            worst_bytes.saturating_add(limits.max_mutable_edges.saturating_mul(edge_bytes));
        worst_nodes = worst_nodes.saturating_add(limits.max_mutable_edges.saturating_mul(3));
    }

    if worst_bytes > limits.max_snapshot_bytes {
        diags.push(diag(
            DiagnosticCode::LimitExceeded,
            "$",
            format!(
                "worst-case expanded snapshot size ({worst_bytes} bytes) exceeds max_snapshot_bytes ({})",
                limits.max_snapshot_bytes
            ),
        ));
    }
    if worst_nodes > limits.max_snapshot_nodes {
        diags.push(diag(
            DiagnosticCode::LimitExceeded,
            "$",
            format!(
                "worst-case expanded snapshot node count ({worst_nodes}) exceeds max_snapshot_nodes ({})",
                limits.max_snapshot_nodes
            ),
        ));
    }
}

/// Fixed bytes of the compact exp-2 envelope, before the world id and the ending id. The exact
/// worst case is `372 + world_id.len() + max(4, max_ending_len + 2)`: braces and commas, all ten
/// keys, three `u64::MAX` strings (22 B each), two 64-hex strings (66 B each), the 25-byte
/// schema version, and empty `props` and `rels`. 512 leaves a margin of at least 134 bytes for a
/// 64-byte world id and ending id, so a later change to those lengths cannot silently undercut it.
/// Identifiers are `[a-z][a-z0-9_]{0,63}`, so no key or identifier is ever escaped.
const SPARSE_ENVELOPE_FIXED_BYTES: usize = 512;

/// One kind's contribution to the worst-case sparse snapshot: how many entities it has, the sum of
/// their id lengths, and for each writable slot `(property-name length, value bound)`. A value
/// bound of `None` means the bound itself overflowed `usize`.
struct SparseKindBound {
    count: usize,
    id_len_sum: usize,
    slots: Vec<(usize, Option<usize>)>,
}

struct SparseBoundInputs {
    envelope: usize,
    world_id_len: usize,
    max_ending_len: usize,
    kinds: Vec<SparseKindBound>,
    mutable_rel_name_lens: Vec<usize>,
    has_mutable_rel: bool,
    max_eid_len: usize,
    max_mutable_edges: usize,
}

/// Worst-case `(bytes, nodes)` of a sparse snapshot. Every operation is checked, so an overflow
/// returns `None` (the caller refuses the world) instead of panicking in debug or wrapping in
/// release. Constants mirror the pretty exporter's layout.
fn sparse_worst_case(i: &SparseBoundInputs) -> Option<(usize, usize)> {
    let mut bytes = i
        .envelope
        .checked_add(i.world_id_len)?
        .checked_add(i.max_ending_len)?;
    // root object + its ten values.
    let mut nodes = 17usize;
    for k in &i.kinds {
        let (mut slot_bytes, mut slot_nodes) = (0usize, 0usize);
        for (pname_len, val_bound) in &k.slots {
            // `,"<pname>":<value>` = name + value + comma + two quotes + colon.
            let one = pname_len.checked_add((*val_bound)?)?.checked_add(4)?;
            slot_bytes = slot_bytes.checked_add(one)?;
            slot_nodes = slot_nodes.checked_add(1)?;
        }
        // `,"<eid>":{<slots>}` = id + 6 per entity (comma, quotes, colon, braces), one object node.
        let kind_bytes = k
            .count
            .checked_mul(slot_bytes.checked_add(6)?)?
            .checked_add(k.id_len_sum)?;
        let kind_nodes = k.count.checked_mul(slot_nodes.checked_add(1)?)?;
        bytes = bytes.checked_add(kind_bytes)?;
        nodes = nodes.checked_add(kind_nodes)?;
    }
    for name_len in &i.mutable_rel_name_lens {
        // `,"<rname>":[]` = name + 6, one array node.
        bytes = bytes.checked_add(name_len.checked_add(6)?)?;
        nodes = nodes.checked_add(1)?;
    }
    if i.has_mutable_rel {
        // `,["<from>","<to>"]` = 2 ids + 8 (comma, brackets, four quotes, inner comma); nodes: the
        // pair array and its two strings.
        let edge_bytes = i.max_eid_len.checked_mul(2)?.checked_add(8)?;
        bytes = bytes.checked_add(i.max_mutable_edges.checked_mul(edge_bytes)?)?;
        nodes = nodes.checked_add(i.max_mutable_edges.checked_mul(3)?)?;
    }
    Some((bytes, nodes))
}

#[cfg(test)]
mod sparse_bound_tests {
    use super::*;

    fn one_kind(
        count: usize,
        id_len_sum: usize,
        slots: Vec<(usize, Option<usize>)>,
    ) -> SparseBoundInputs {
        SparseBoundInputs {
            envelope: SPARSE_ENVELOPE_FIXED_BYTES,
            world_id_len: 0,
            max_ending_len: 0,
            kinds: vec![SparseKindBound {
                count,
                id_len_sum,
                slots,
            }],
            mutable_rel_name_lens: vec![],
            has_mutable_rel: false,
            max_eid_len: 0,
            max_mutable_edges: 0,
        }
    }

    #[test]
    fn ordinary_inputs_are_exact() {
        // 2 entities, ids total 6, one slot: name 4 + value 5 + 4 = 13 per entity, +6 each.
        let (b, n) = sparse_worst_case(&one_kind(2, 6, vec![(4, Some(5))])).unwrap();
        assert_eq!(b, SPARSE_ENVELOPE_FIXED_BYTES + 2 * (13 + 6) + 6);
        assert_eq!(n, 17 + 2 * (1 + 1));
        // a mutable relation and edges: name 3 + 6; each edge 2*4 + 8.
        let mut r = one_kind(0, 0, vec![]);
        r.mutable_rel_name_lens = vec![3];
        r.has_mutable_rel = true;
        r.max_eid_len = 4;
        r.max_mutable_edges = 10;
        r.world_id_len = 5;
        r.max_ending_len = 7;
        let (b, n) = sparse_worst_case(&r).unwrap();
        assert_eq!(b, SPARSE_ENVELOPE_FIXED_BYTES + 5 + 7 + (3 + 6) + 10 * 16);
        assert_eq!(n, 17 + 1 + 30);
    }

    #[test]
    fn every_overflow_site_fails_closed_without_panicking() {
        let m = usize::MAX;
        // value bound that already overflowed
        assert!(sparse_worst_case(&one_kind(1, 0, vec![(1, None)])).is_none());
        // name + value + 24
        assert!(sparse_worst_case(&one_kind(1, 0, vec![(1, Some(m - 1))])).is_none());
        // slot_bytes accumulation
        assert!(
            sparse_worst_case(&one_kind(1, 0, vec![(0, Some(m - 30)), (0, Some(m - 30))]))
                .is_none()
        );
        // slot_bytes + 32
        assert!(sparse_worst_case(&one_kind(1, 0, vec![(0, Some(m - 24 - 20))])).is_none());
        // count * per-entity
        assert!(sparse_worst_case(&one_kind(m, 0, vec![(1, Some(5))])).is_none());
        // + id_len_sum
        assert!(sparse_worst_case(&one_kind(1, m, vec![(1, Some(5))])).is_none());
        // + running total across kinds
        let mut two = one_kind(1, m / 2, vec![]);
        two.kinds.push(SparseKindBound {
            count: 1,
            id_len_sum: m / 2,
            slots: vec![],
        });
        assert!(sparse_worst_case(&two).is_none());
        // relation names
        let mut r = one_kind(0, 0, vec![]);
        r.mutable_rel_name_lens = vec![m];
        assert!(sparse_worst_case(&r).is_none());
        // edge terms
        let mut e = one_kind(0, 0, vec![]);
        e.has_mutable_rel = true;
        e.max_eid_len = m / 2;
        assert!(sparse_worst_case(&e).is_none());
        e.max_eid_len = 8;
        e.max_mutable_edges = m;
        assert!(sparse_worst_case(&e).is_none());
        e.max_mutable_edges = m / 3 + 1;
        assert!(sparse_worst_case(&e).is_none());
    }
}

/// Sparse (`thinkbrain-snapshot-exp-2`) worst-case snapshot closure. Aggregates per kind (the
/// writable-slot bytes and nodes of a kind are computed once, then multiplied by the entity
/// count and entity-id length sum of that kind), so cost is O(|K|*|P| + |E|). All arithmetic is
/// checked: an overflow is reported as `LimitExceeded`, so a huge custom `max_snapshot_*` cannot
/// admit a world through saturation.
fn check_sparse_snapshot_closure(
    data: &WorldData,
    limits: &Limits,
    ws: &WriteSet,
    diags: &mut Vec<CompileDiagnostic>,
) {
    let (world_id, endings) = (data.world_id.as_str(), data.endings.as_slice());
    let (kinds, entities, relations) = (&data.kinds, &data.entities, &data.relations);
    let overflow = |diags: &mut Vec<CompileDiagnostic>| {
        diags.push(diag(
            DiagnosticCode::LimitExceeded,
            "$",
            "worst-case expanded snapshot size overflows the platform integer width",
        ));
    };
    let has_mutable_rel = relations.values().any(|r| r.mutable);
    let has_any_writable_prop = kinds
        .iter()
        .any(|(k, d)| d.properties.keys().any(|p| ws.allows(k, p)));
    let required_depth = if has_mutable_rel {
        4
    } else if has_any_writable_prop {
        3
    } else {
        2
    };
    if limits.max_json_depth < required_depth {
        diags.push(diag(
            DiagnosticCode::LimitExceeded,
            "$",
            format!(
                "max_json_depth ({}) is below required snapshot nesting depth ({required_depth})",
                limits.max_json_depth
            ),
        ));
    }

    // Per kind with at least one writable slot: (entities, sum of entity-id lengths).
    let mut per_kind: BTreeMap<&str, (usize, usize)> = BTreeMap::new();
    for (eid, edef) in entities {
        if ws.kind_has_any(&edef.kind) {
            let e = per_kind.entry(edef.kind.as_str()).or_default();
            // Bounded by the entity count, but kept checked so no input can wrap.
            let (Some(n), Some(l)) = (e.0.checked_add(1), e.1.checked_add(eid.len())) else {
                overflow(diags);
                return;
            };
            *e = (n, l);
        }
    }
    let mut bounds = SparseBoundInputs {
        kinds: Vec::new(),
        envelope: SPARSE_ENVELOPE_FIXED_BYTES,
        world_id_len: world_id.len(),
        max_ending_len: endings.iter().map(|e| e.id.len()).max().unwrap_or(0),
        mutable_rel_name_lens: relations
            .values()
            .filter(|r| r.mutable)
            .map(|r| r.name.len())
            .collect(),
        has_mutable_rel,
        max_eid_len: entities.keys().map(String::len).max().unwrap_or(0),
        max_mutable_edges: limits.max_mutable_edges,
    };
    for (kind, (count, id_len_sum)) in &per_kind {
        let mut slots = Vec::new();
        if let Some(kdef) = kinds.get(*kind) {
            for (pname, pt) in &kdef.properties {
                if !ws.allows(kind, pname) {
                    continue;
                }
                let val_bound = match pt {
                    PropType::Bool { .. } => Some(5),
                    PropType::Int { .. } => Some(22),
                    PropType::Enum { values, .. } => values
                        .iter()
                        .map(String::len)
                        .max()
                        .unwrap_or(0)
                        .checked_add(2),
                    PropType::Text { max_bytes, .. } => {
                        max_bytes.checked_mul(6).and_then(|v| v.checked_add(2))
                    }
                };
                slots.push((pname.len(), val_bound));
            }
        }
        bounds.kinds.push(SparseKindBound {
            count: *count,
            id_len_sum: *id_len_sum,
            slots,
        });
    }
    let Some((worst_bytes, worst_nodes)) = sparse_worst_case(&bounds) else {
        overflow(diags);
        return;
    };

    if worst_bytes > limits.max_snapshot_bytes {
        diags.push(diag(
            DiagnosticCode::LimitExceeded,
            "$",
            format!(
                "worst-case expanded snapshot size ({worst_bytes} bytes) exceeds max_snapshot_bytes ({})",
                limits.max_snapshot_bytes
            ),
        ));
    }
    if worst_nodes > limits.max_snapshot_nodes {
        diags.push(diag(
            DiagnosticCode::LimitExceeded,
            "$",
            format!(
                "worst-case expanded snapshot node count ({worst_nodes}) exceeds max_snapshot_nodes ({})",
                limits.max_snapshot_nodes
            ),
        ));
    }
}

fn hex_lower(bytes: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(bytes.len() * 2);
    for &b in bytes {
        out.push(HEX[(b >> 4) as usize] as char);
        out.push(HEX[(b & 0x0f) as usize] as char);
    }
    out
}

pub(crate) fn is_lower_ident(s: &str) -> bool {
    let mut chars = s.chars();
    let Some(first) = chars.next() else {
        return false;
    };
    if !first.is_ascii_lowercase() || s.len() > 64 {
        return false;
    }
    chars.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
}

fn is_kind_ident(s: &str) -> bool {
    let mut chars = s.chars();
    let Some(first) = chars.next() else {
        return false;
    };
    if !first.is_ascii_alphabetic() || s.len() > 64 {
        return false;
    }
    chars.all(|c| c.is_ascii_alphanumeric() || c == '_')
}

fn parse_bound_policy(
    raw: &JsonVal,
    path: &str,
    diags: &mut Vec<CompileDiagnostic>,
) -> BoundPolicy {
    match raw.as_str() {
        Some("clamp") => BoundPolicy::Clamp,
        Some("reject") => BoundPolicy::Reject,
        Some(other) => {
            diags.push(diag(
                DiagnosticCode::InvalidBoundPolicy,
                path,
                format!("unknown bound policy {other:?}; expected \"clamp\" or \"reject\""),
            ));
            BoundPolicy::Clamp
        }
        None => {
            diags.push(diag(
                DiagnosticCode::InvalidBoundPolicy,
                path,
                "bound policy must be string \"clamp\" or \"reject\"",
            ));
            BoundPolicy::Clamp
        }
    }
}

fn parse_optional_bound_text(
    raw: Option<&JsonVal>,
    policy: BoundPolicy,
    policy_key: &str,
    path: &str,
    diags: &mut Vec<CompileDiagnostic>,
) -> Option<Option<String>> {
    let Some(val) = raw else {
        return Some(None);
    };
    let Some(s) = val.as_str() else {
        diags.push(diag(
            DiagnosticCode::TypeMismatch,
            path,
            "bound refusal text must be a non-empty string (<= 256 bytes)",
        ));
        return None;
    };
    if s.is_empty() || s.len() > 256 {
        diags.push(diag(
            DiagnosticCode::OutOfBounds,
            path,
            "bound refusal text must be non-empty and at most 256 bytes",
        ));
        return None;
    }
    if policy != BoundPolicy::Reject {
        diags.push(diag(
            DiagnosticCode::InvalidSchema,
            path,
            format!("bound refusal text is only permitted when {policy_key} is \"reject\""),
        ));
        return None;
    }
    Some(Some(s.to_owned()))
}

fn parse_kinds(
    raw: Option<&JsonVal>,
    limits: &Limits,
    diags: &mut Vec<CompileDiagnostic>,
) -> BTreeMap<String, KindDef> {
    let mut out = BTreeMap::new();
    let Some(obj) = raw.and_then(JsonVal::as_obj) else {
        diags.push(diag(
            DiagnosticCode::InvalidSchema,
            "$.kinds",
            "kinds must be an object",
        ));
        return out;
    };
    if obj.is_empty() {
        diags.push(diag(
            DiagnosticCode::InvalidSchema,
            "$.kinds",
            "kinds cannot be empty",
        ));
        return out;
    }
    if obj.len() > limits.max_kinds {
        diags.push(diag(
            DiagnosticCode::LimitExceeded,
            "$.kinds",
            format!(
                "kind count {} exceeds limit {}",
                obj.len(),
                limits.max_kinds
            ),
        ));
        return out;
    }
    for (kname, kval) in obj {
        let kpath = format!("$.kinds.{kname}");
        if !is_kind_ident(kname) {
            diags.push(diag(
                DiagnosticCode::InvalidIdentifier,
                &kpath,
                format!("invalid kind name {kname:?}"),
            ));
            continue;
        }
        let Some(kobj) = kval.as_obj() else {
            diags.push(diag(
                DiagnosticCode::InvalidSchema,
                &kpath,
                "kind definition must be an object",
            ));
            continue;
        };
        if !check_keys(kobj, &["properties"], &kpath, diags) {
            continue;
        }
        let mut properties = BTreeMap::new();
        if let Some(praw) = kobj.get("properties") {
            let Some(pobj) = praw.as_obj() else {
                diags.push(diag(
                    DiagnosticCode::InvalidSchema,
                    format!("{kpath}.properties"),
                    "properties must be an object",
                ));
                continue;
            };
            if pobj.len() > limits.max_props_per_kind {
                diags.push(diag(
                    DiagnosticCode::LimitExceeded,
                    format!("{kpath}.properties"),
                    format!(
                        "property count {} exceeds max_props_per_kind {}",
                        pobj.len(),
                        limits.max_props_per_kind
                    ),
                ));
                continue;
            }
            for (pname, pval) in pobj {
                let ppath = format!("{kpath}.properties.{pname}");
                if !is_lower_ident(pname) {
                    diags.push(diag(
                        DiagnosticCode::InvalidIdentifier,
                        &ppath,
                        format!("invalid property name {pname:?}"),
                    ));
                    continue;
                }
                if let Some(pt) = parse_prop_type(pval, &ppath, diags) {
                    properties.insert(pname.clone(), pt);
                }
            }
        }
        out.insert(
            kname.clone(),
            KindDef {
                name: kname.clone(),
                properties,
            },
        );
    }
    out
}

fn parse_prop_type(
    raw: &JsonVal,
    path: &str,
    diags: &mut Vec<CompileDiagnostic>,
) -> Option<PropType> {
    let Some(obj) = raw.as_obj() else {
        diags.push(diag(
            DiagnosticCode::InvalidSchema,
            path,
            "property definition must be an object",
        ));
        return None;
    };
    let Some(ty) = obj.get("type").and_then(JsonVal::as_str) else {
        diags.push(diag(
            DiagnosticCode::InvalidSchema,
            path,
            "property requires string 'type'",
        ));
        return None;
    };
    match ty {
        "bool" => {
            if !check_keys(obj, &["type", "default"], path, diags) {
                return None;
            }
            let Some(default) = obj.get("default").and_then(JsonVal::as_bool) else {
                diags.push(diag(
                    DiagnosticCode::TypeMismatch,
                    format!("{path}.default"),
                    "bool property requires boolean default",
                ));
                return None;
            };
            Some(PropType::Bool { default })
        }
        "int" => {
            if !check_keys(
                obj,
                &[
                    "type",
                    "default",
                    "min",
                    "max",
                    "overflow_policy",
                    "underflow_policy",
                    "overflow_text",
                    "underflow_text",
                ],
                path,
                diags,
            ) {
                return None;
            }
            let Some(default) = obj.get("default").and_then(JsonVal::as_author_i64) else {
                diags.push(diag(
                    DiagnosticCode::TypeMismatch,
                    format!("{path}.default"),
                    "int property requires strict int or canonical DecimalI64 string default",
                ));
                return None;
            };
            let min = match obj.get("min") {
                Some(v) => match v.as_author_i64() {
                    Some(i) => Some(i),
                    None => {
                        diags.push(diag(
                            DiagnosticCode::TypeMismatch,
                            format!("{path}.min"),
                            "min must be strict int or canonical DecimalI64 string",
                        ));
                        return None;
                    }
                },
                None => None,
            };
            let max = match obj.get("max") {
                Some(v) => match v.as_author_i64() {
                    Some(i) => Some(i),
                    None => {
                        diags.push(diag(
                            DiagnosticCode::TypeMismatch,
                            format!("{path}.max"),
                            "max must be strict int or canonical DecimalI64 string",
                        ));
                        return None;
                    }
                },
                None => None,
            };
            if let (Some(lo), Some(hi)) = (min, max)
                && lo > hi
            {
                diags.push(diag(
                    DiagnosticCode::OutOfBounds,
                    path,
                    format!("int min ({lo}) > max ({hi})"),
                ));
                return None;
            }
            if let Some(lo) = min
                && default < lo
            {
                diags.push(diag(
                    DiagnosticCode::OutOfBounds,
                    format!("{path}.default"),
                    format!("int default ({default}) < min ({lo})"),
                ));
                return None;
            }
            if let Some(hi) = max
                && default > hi
            {
                diags.push(diag(
                    DiagnosticCode::OutOfBounds,
                    format!("{path}.default"),
                    format!("int default ({default}) > max ({hi})"),
                ));
                return None;
            }
            let overflow_policy = match obj.get("overflow_policy") {
                Some(v) => parse_bound_policy(v, &format!("{path}.overflow_policy"), diags),
                None => BoundPolicy::Clamp,
            };
            let underflow_policy = match obj.get("underflow_policy") {
                Some(v) => parse_bound_policy(v, &format!("{path}.underflow_policy"), diags),
                None => BoundPolicy::Clamp,
            };
            let overflow_text = parse_optional_bound_text(
                obj.get("overflow_text"),
                overflow_policy,
                "overflow_policy",
                &format!("{path}.overflow_text"),
                diags,
            )?;
            let underflow_text = parse_optional_bound_text(
                obj.get("underflow_text"),
                underflow_policy,
                "underflow_policy",
                &format!("{path}.underflow_text"),
                diags,
            )?;
            Some(PropType::Int {
                default,
                min,
                max,
                overflow_policy,
                underflow_policy,
                overflow_text,
                underflow_text,
            })
        }
        "enum" => {
            if !check_keys(obj, &["type", "values", "default"], path, diags) {
                return None;
            }
            let Some(arr) = obj.get("values").and_then(JsonVal::as_arr) else {
                diags.push(diag(
                    DiagnosticCode::InvalidSchema,
                    format!("{path}.values"),
                    "enum requires non-empty array 'values'",
                ));
                return None;
            };
            if arr.is_empty() {
                diags.push(diag(
                    DiagnosticCode::InvalidSchema,
                    format!("{path}.values"),
                    "enum values cannot be empty",
                ));
                return None;
            }
            let mut values = Vec::with_capacity(arr.len());
            let mut seen = BTreeSet::new();
            for (i, item) in arr.iter().enumerate() {
                let Some(s) = item.as_str() else {
                    diags.push(diag(
                        DiagnosticCode::TypeMismatch,
                        format!("{path}.values[{i}]"),
                        "enum variant must be string",
                    ));
                    return None;
                };
                if !is_lower_ident(s) {
                    diags.push(diag(
                        DiagnosticCode::InvalidIdentifier,
                        format!("{path}.values[{i}]"),
                        format!("invalid enum variant {s:?}"),
                    ));
                    return None;
                }
                if !seen.insert(s.to_owned()) {
                    diags.push(diag(
                        DiagnosticCode::DuplicateIdentifier,
                        format!("{path}.values[{i}]"),
                        format!("duplicate enum variant {s:?}"),
                    ));
                    return None;
                }
                values.push(s.to_owned());
            }
            let Some(default) = obj.get("default").and_then(JsonVal::as_str) else {
                diags.push(diag(
                    DiagnosticCode::TypeMismatch,
                    format!("{path}.default"),
                    "enum requires string default",
                ));
                return None;
            };
            if !seen.contains(default) {
                diags.push(diag(
                    DiagnosticCode::OutOfBounds,
                    format!("{path}.default"),
                    format!("enum default {default:?} not in declared values"),
                ));
                return None;
            }
            Some(PropType::Enum {
                values,
                default: default.to_owned(),
            })
        }
        "text" => {
            if !check_keys(obj, &["type", "max_bytes", "default"], path, diags) {
                return None;
            }
            let Some(mb) = obj.get("max_bytes").and_then(JsonVal::as_i64) else {
                diags.push(diag(
                    DiagnosticCode::InvalidSchema,
                    format!("{path}.max_bytes"),
                    "text property requires positive int max_bytes",
                ));
                return None;
            };
            if mb <= 0 || mb > 4096 {
                diags.push(diag(
                    DiagnosticCode::OutOfBounds,
                    format!("{path}.max_bytes"),
                    "text max_bytes must be within 1..=4096",
                ));
                return None;
            }
            let max_bytes = mb as usize;
            let Some(default) = obj.get("default").and_then(JsonVal::as_str) else {
                diags.push(diag(
                    DiagnosticCode::TypeMismatch,
                    format!("{path}.default"),
                    "text property requires string default",
                ));
                return None;
            };
            if default.len() > max_bytes {
                diags.push(diag(
                    DiagnosticCode::OutOfBounds,
                    format!("{path}.default"),
                    "text default exceeds max_bytes",
                ));
                return None;
            }
            Some(PropType::Text {
                max_bytes,
                default: default.to_owned(),
            })
        }
        other => {
            diags.push(diag(
                DiagnosticCode::InvalidSchema,
                format!("{path}.type"),
                format!("unsupported property type {other:?}; allowed: bool, int, enum, text"),
            ));
            None
        }
    }
}

fn parse_kind_set(
    raw: Option<&JsonVal>,
    kinds: &BTreeMap<String, KindDef>,
    path: &str,
    diags: &mut Vec<CompileDiagnostic>,
) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    let Some(arr) = raw.and_then(JsonVal::as_arr) else {
        diags.push(diag(
            DiagnosticCode::InvalidSchema,
            path,
            "kind set must be a non-empty array of kind names",
        ));
        return out;
    };
    if arr.is_empty() {
        diags.push(diag(
            DiagnosticCode::InvalidSchema,
            path,
            "kind set cannot be empty",
        ));
        return out;
    }
    for (i, v) in arr.iter().enumerate() {
        let Some(k) = v.as_str() else {
            diags.push(diag(
                DiagnosticCode::TypeMismatch,
                format!("{path}[{i}]"),
                "kind name must be a string",
            ));
            continue;
        };
        if !kinds.contains_key(k) {
            diags.push(diag(
                DiagnosticCode::UnknownReference,
                format!("{path}[{i}]"),
                format!("unknown kind {k:?}"),
            ));
            continue;
        }
        out.insert(k.to_owned());
    }
    out
}

fn parse_relations(
    raw: Option<&JsonVal>,
    kinds: &BTreeMap<String, KindDef>,
    limits: &Limits,
    diags: &mut Vec<CompileDiagnostic>,
) -> BTreeMap<String, RelDef> {
    let mut out = BTreeMap::new();
    let Some(rval) = raw else {
        return out;
    };
    let Some(obj) = rval.as_obj() else {
        diags.push(diag(
            DiagnosticCode::InvalidSchema,
            "$.relations",
            "relations must be an object",
        ));
        return out;
    };
    if obj.len() > limits.max_relations {
        diags.push(diag(
            DiagnosticCode::LimitExceeded,
            "$.relations",
            "relation count exceeds limit",
        ));
        return out;
    }
    for (rname, val) in obj {
        let rpath = format!("$.relations.{rname}");
        if !is_lower_ident(rname) {
            diags.push(diag(
                DiagnosticCode::InvalidIdentifier,
                &rpath,
                format!("invalid relation name {rname:?}"),
            ));
            continue;
        }
        let Some(robj) = val.as_obj() else {
            diags.push(diag(
                DiagnosticCode::InvalidSchema,
                &rpath,
                "relation definition must be an object",
            ));
            continue;
        };
        if !check_keys(
            robj,
            &[
                "from_kinds",
                "to_kinds",
                "cardinality",
                "symmetric",
                "mutable",
            ],
            &rpath,
            diags,
        ) {
            continue;
        }
        let from_kinds = parse_kind_set(
            robj.get("from_kinds"),
            kinds,
            &format!("{rpath}.from_kinds"),
            diags,
        );
        let to_kinds = parse_kind_set(
            robj.get("to_kinds"),
            kinds,
            &format!("{rpath}.to_kinds"),
            diags,
        );
        let cardinality = match robj.get("cardinality").and_then(JsonVal::as_str) {
            Some("one_to_one") => Cardinality::OneToOne,
            Some("many_to_one") => Cardinality::ManyToOne,
            Some("many_to_many") => Cardinality::ManyToMany,
            _ => {
                diags.push(diag(
                    DiagnosticCode::InvalidSchema,
                    format!("{rpath}.cardinality"),
                    "cardinality must be one_to_one, many_to_one, or many_to_many",
                ));
                continue;
            }
        };
        let symmetric = match robj.get("symmetric") {
            Some(v) => match v.as_bool() {
                Some(b) => b,
                None => {
                    diags.push(diag(
                        DiagnosticCode::TypeMismatch,
                        format!("{rpath}.symmetric"),
                        "symmetric must be boolean",
                    ));
                    continue;
                }
            },
            None => false,
        };
        if symmetric && (cardinality != Cardinality::ManyToMany || from_kinds != to_kinds) {
            diags.push(diag(
                DiagnosticCode::InvalidSchema,
                format!("{rpath}.symmetric"),
                "symmetric relations require cardinality many_to_many and from_kinds == to_kinds",
            ));
            continue;
        }
        let Some(mutable) = robj.get("mutable").and_then(JsonVal::as_bool) else {
            diags.push(diag(
                DiagnosticCode::InvalidSchema,
                format!("{rpath}.mutable"),
                "relation requires boolean 'mutable'",
            ));
            continue;
        };
        out.insert(
            rname.clone(),
            RelDef {
                name: rname.clone(),
                from_kinds,
                to_kinds,
                cardinality,
                symmetric,
                mutable,
            },
        );
    }
    out
}

fn parse_entities(
    raw: Option<&JsonVal>,
    kinds: &BTreeMap<String, KindDef>,
    limits: &Limits,
    diags: &mut Vec<CompileDiagnostic>,
) -> BTreeMap<String, EntityDef> {
    let mut out = BTreeMap::new();
    let Some(arr) = raw.and_then(JsonVal::as_arr) else {
        diags.push(diag(
            DiagnosticCode::InvalidSchema,
            "$.entities",
            "entities must be an array",
        ));
        return out;
    };
    if arr.len() > limits.max_entities {
        diags.push(diag(
            DiagnosticCode::LimitExceeded,
            "$.entities",
            "entity count exceeds limit",
        ));
        return out;
    }
    for (i, item) in arr.iter().enumerate() {
        let epath = format!("$.entities[{i}]");
        let Some(obj) = item.as_obj() else {
            diags.push(diag(
                DiagnosticCode::InvalidSchema,
                &epath,
                "entity must be an object",
            ));
            continue;
        };
        if !check_keys(obj, &["id", "kind", "props"], &epath, diags) {
            continue;
        }
        let Some(id) = obj.get("id").and_then(JsonVal::as_str) else {
            diags.push(diag(
                DiagnosticCode::InvalidIdentifier,
                format!("{epath}.id"),
                "entity requires string id",
            ));
            continue;
        };
        if !is_lower_ident(id) {
            diags.push(diag(
                DiagnosticCode::InvalidIdentifier,
                format!("{epath}.id"),
                format!("invalid entity id {id:?}"),
            ));
            continue;
        }
        if out.contains_key(id) {
            diags.push(diag(
                DiagnosticCode::DuplicateIdentifier,
                format!("{epath}.id"),
                format!("duplicate entity id {id:?}"),
            ));
            continue;
        }
        let Some(kname) = obj.get("kind").and_then(JsonVal::as_str) else {
            diags.push(diag(
                DiagnosticCode::InvalidSchema,
                format!("{epath}.kind"),
                "entity requires string kind",
            ));
            continue;
        };
        let Some(kdef) = kinds.get(kname) else {
            diags.push(diag(
                DiagnosticCode::UnknownReference,
                format!("{epath}.kind"),
                format!("unknown kind {kname:?}"),
            ));
            continue;
        };
        let mut initial_props = BTreeMap::new();
        for (pname, pt) in &kdef.properties {
            initial_props.insert(pname.clone(), pt.default_value());
        }
        if let Some(praw) = obj.get("props") {
            let Some(pobj) = praw.as_obj() else {
                diags.push(diag(
                    DiagnosticCode::InvalidSchema,
                    format!("{epath}.props"),
                    "entity props must be an object",
                ));
                continue;
            };
            for (pname, pval) in pobj {
                let ppath = format!("{epath}.props.{pname}");
                let Some(pt) = kdef.properties.get(pname) else {
                    diags.push(diag(
                        DiagnosticCode::UnknownReference,
                        &ppath,
                        format!("kind {kname:?} has no property {pname:?}"),
                    ));
                    continue;
                };
                let parsed_val = match (pt, pval) {
                    (PropType::Bool { .. }, JsonVal::Bool(b)) => Some(Value::Bool(*b)),
                    (PropType::Int { .. }, _) if pval.as_author_i64().is_some() => {
                        pval.as_author_i64().map(Value::Int)
                    }
                    (PropType::Enum { .. } | PropType::Text { .. }, JsonVal::Str(s)) => {
                        Some(Value::Text(s.clone()))
                    }
                    _ => None,
                };
                match parsed_val {
                    Some(v) => {
                        if let Err(msg) = pt.validate_value(&v) {
                            diags.push(diag(DiagnosticCode::OutOfBounds, &ppath, msg));
                        } else {
                            initial_props.insert(pname.clone(), v);
                        }
                    }
                    None => diags.push(diag(
                        DiagnosticCode::TypeMismatch,
                        &ppath,
                        format!("property {pname:?} expected {}", pt.type_tag()),
                    )),
                }
            }
        }
        out.insert(
            id.to_owned(),
            EntityDef {
                id: id.to_owned(),
                kind: kname.to_owned(),
                initial_props,
            },
        );
    }
    out
}

fn parse_initial_relations(
    raw: Option<&JsonVal>,
    relations: &BTreeMap<String, RelDef>,
    entities: &BTreeMap<String, EntityDef>,
    limits: &Limits,
    diags: &mut Vec<CompileDiagnostic>,
) -> (Vec<RelEdge>, Vec<RelEdge>) {
    let mut mutable_store = RelStore::default();
    let mut immutable_store = RelStore::default();
    let mut mutable_targets = StrictTargets::default();
    let mut immutable_targets = StrictTargets::default();
    let Some(rval) = raw else {
        return (Vec::new(), Vec::new());
    };
    let Some(arr) = rval.as_arr() else {
        diags.push(diag(
            DiagnosticCode::InvalidSchema,
            "$.initial_relations",
            "initial_relations must be an array",
        ));
        return (Vec::new(), Vec::new());
    };
    for (i, item) in arr.iter().enumerate() {
        let ipath = format!("$.initial_relations[{i}]");
        let Some(obj) = item.as_obj() else {
            diags.push(diag(
                DiagnosticCode::InvalidSchema,
                &ipath,
                "initial relation entry must be an object",
            ));
            continue;
        };
        if !check_keys(obj, &["rel", "from", "to"], &ipath, diags) {
            continue;
        }
        let (Some(rel), Some(from), Some(to)) = (
            obj.get("rel").and_then(JsonVal::as_str),
            obj.get("from").and_then(JsonVal::as_str),
            obj.get("to").and_then(JsonVal::as_str),
        ) else {
            diags.push(diag(
                DiagnosticCode::InvalidSchema,
                &ipath,
                "initial relation requires string rel, from, to",
            ));
            continue;
        };
        let Some(rdef) = relations.get(rel) else {
            diags.push(diag(
                DiagnosticCode::UnknownReference,
                format!("{ipath}.rel"),
                format!("unknown relation {rel:?}"),
            ));
            continue;
        };
        let Some(fe) = entities.get(from) else {
            diags.push(diag(
                DiagnosticCode::UnknownReference,
                format!("{ipath}.from"),
                format!("unknown entity {from:?}"),
            ));
            continue;
        };
        let Some(te) = entities.get(to) else {
            diags.push(diag(
                DiagnosticCode::UnknownReference,
                format!("{ipath}.to"),
                format!("unknown entity {to:?}"),
            ));
            continue;
        };
        if !rdef.from_kinds.contains(&fe.kind) {
            diags.push(diag(
                DiagnosticCode::TypeMismatch,
                format!("{ipath}.from"),
                format!(
                    "entity {from:?} of kind {:?} not allowed in from_kinds of {rel:?}",
                    fe.kind
                ),
            ));
            continue;
        }
        if !rdef.to_kinds.contains(&te.kind) {
            diags.push(diag(
                DiagnosticCode::TypeMismatch,
                format!("{ipath}.to"),
                format!(
                    "entity {to:?} of kind {:?} not allowed in to_kinds of {rel:?}",
                    te.kind
                ),
            ));
            continue;
        }
        let (store, targets) = if rdef.mutable {
            // Stop loading past the cap: the count diagnostic below already reports it, and an
            // unbounded hostile list must not keep costing work.
            if mutable_store.total_edges() > limits.max_mutable_edges {
                continue;
            }
            (&mut mutable_store, &mut mutable_targets)
        } else {
            (&mut immutable_store, &mut immutable_targets)
        };
        if let Err(msg) = store.insert_strict_initial(rdef, from, to, targets) {
            diags.push(diag(DiagnosticCode::CardinalityViolation, &ipath, msg));
        }
    }

    let mut mut_edges = Vec::new();
    for (rel, set) in mutable_store.edges {
        for (from, to) in set {
            mut_edges.push(RelEdge {
                rel: rel.clone(),
                from,
                to,
            });
        }
    }
    if mut_edges.len() > limits.max_mutable_edges {
        diags.push(diag(
            DiagnosticCode::LimitExceeded,
            "$.initial_relations",
            format!(
                "initial mutable edge count {} exceeds max_mutable_edges {}",
                mut_edges.len(),
                limits.max_mutable_edges
            ),
        ));
    }
    let mut imm_edges = Vec::new();
    for (rel, set) in immutable_store.edges {
        for (from, to) in set {
            imm_edges.push(RelEdge {
                rel: rel.clone(),
                from,
                to,
            });
        }
    }
    (mut_edges, imm_edges)
}

/// Predicate name -> (param name -> kind).
type PredSigs = BTreeMap<String, BTreeMap<String, String>>;
/// Predicate name -> its raw `expr`, borrowed from the parsed document (never cloned).
type PredBodies<'a> = BTreeMap<String, &'a JsonVal>;

fn parse_pred_signatures<'a>(
    raw: Option<&'a JsonVal>,
    kinds: &BTreeMap<String, KindDef>,
    diags: &mut Vec<CompileDiagnostic>,
) -> (PredSigs, PredBodies<'a>) {
    let mut sigs = BTreeMap::new();
    let mut bodies = BTreeMap::new();
    let Some(pval) = raw else {
        return (sigs, bodies);
    };
    let Some(obj) = pval.as_obj() else {
        diags.push(diag(
            DiagnosticCode::InvalidSchema,
            "$.predicates",
            "predicates must be an object",
        ));
        return (sigs, bodies);
    };
    for (name, def) in obj {
        let ppath = format!("$.predicates.{name}");
        if !is_lower_ident(name) {
            diags.push(diag(
                DiagnosticCode::InvalidIdentifier,
                &ppath,
                format!("invalid predicate name {name:?}"),
            ));
            continue;
        }
        let Some(dobj) = def.as_obj() else {
            diags.push(diag(
                DiagnosticCode::InvalidSchema,
                &ppath,
                "predicate definition must be an object",
            ));
            continue;
        };
        if !check_keys(dobj, &["params", "expr"], &ppath, diags) {
            continue;
        }
        let mut params = BTreeMap::new();
        if let Some(praw) = dobj.get("params") {
            let Some(pobj) = praw.as_obj() else {
                diags.push(diag(
                    DiagnosticCode::InvalidSchema,
                    format!("{ppath}.params"),
                    "predicate params must be an object",
                ));
                continue;
            };
            for (param_name, kval) in pobj {
                if !is_lower_ident(param_name) {
                    diags.push(diag(
                        DiagnosticCode::InvalidIdentifier,
                        format!("{ppath}.params.{param_name}"),
                        format!("invalid param name {param_name:?}"),
                    ));
                    continue;
                }
                let Some(k) = kval.as_str() else {
                    diags.push(diag(
                        DiagnosticCode::TypeMismatch,
                        format!("{ppath}.params.{param_name}"),
                        "predicate param kind must be string",
                    ));
                    continue;
                };
                if !kinds.contains_key(k) {
                    diags.push(diag(
                        DiagnosticCode::UnknownReference,
                        format!("{ppath}.params.{param_name}"),
                        format!("unknown kind {k:?}"),
                    ));
                    continue;
                }
                params.insert(param_name.clone(), k.to_owned());
            }
        }
        let Some(expr) = dobj.get("expr") else {
            diags.push(diag(
                DiagnosticCode::InvalidSchema,
                format!("{ppath}.expr"),
                "predicate requires 'expr'",
            ));
            continue;
        };
        sigs.insert(name.clone(), params);
        bodies.insert(name.clone(), expr);
    }
    (sigs, bodies)
}

fn parse_pred_bodies(
    raw_bodies: &BTreeMap<String, &JsonVal>,
    sigs: &BTreeMap<String, BTreeMap<String, String>>,
    ctx: &mut CompileCtx<'_>,
) -> BTreeMap<String, PredDef> {
    let mut out = BTreeMap::new();
    let mut deps: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for (name, raw_expr) in raw_bodies {
        let params = &sigs[name];
        let mut called = BTreeSet::new();
        if let Some(expr) = ctx.parse_pred(
            raw_expr,
            params,
            &format!("$.predicates.{name}.expr"),
            &mut called,
        ) {
            deps.insert(name.clone(), called);
            out.insert(
                name.clone(),
                PredDef {
                    name: name.clone(),
                    params: params.clone(),
                    expr,
                },
            );
        }
    }
    // 3-color DFS cycle detection (0=unvisited, 1=visiting, 2=done)
    let mut color: BTreeMap<String, u8> = BTreeMap::new();
    for name in deps.keys() {
        if color.get(name).copied().unwrap_or(0) == 0 && has_cycle(name, &deps, &mut color) {
            ctx.err(
                DiagnosticCode::CircularPredicate,
                format!("$.predicates.{name}"),
                format!("circular predicate dependency involving {name:?}"),
            );
        }
    }
    out
}

/// Three-colour cycle detection (0 = unvisited, 1 = on the current path, 2 = finished) from `root`.
///
/// Iterative: the path lives in a heap `Vec` bounded by the number of distinct predicates (each
/// is pushed at most once, when its colour changes from 0 to 1), so a long acyclic chain can no
/// longer exhaust the native stack. Neighbour order, early return and the colours left behind on
/// a detected cycle are identical to the former recursive version, so diagnostics are unchanged.
fn has_cycle<'a>(
    root: &'a str,
    deps: &'a BTreeMap<String, BTreeSet<String>>,
    color: &mut BTreeMap<String, u8>,
) -> bool {
    type Neighbors<'a> = Option<std::collections::btree_set::Iter<'a, String>>;
    let mut path: Vec<(&'a str, Neighbors<'a>)> = Vec::new();
    color.insert(root.to_owned(), 1);
    path.push((root, deps.get(root).map(BTreeSet::iter)));
    while let Some((node, neighbors)) = path.last_mut() {
        match neighbors.as_mut().and_then(Iterator::next) {
            Some(next) => match color.get(next.as_str()).copied().unwrap_or(0) {
                1 => return true,
                0 => {
                    color.insert(next.clone(), 1);
                    path.push((next.as_str(), deps.get(next).map(BTreeSet::iter)));
                }
                _ => {}
            },
            None => {
                let finished = *node;
                color.insert(finished.to_owned(), 2);
                path.pop();
            }
        }
    }
    false
}

type BlockSigs = BTreeMap<String, BTreeMap<String, String>>;

/// exp-1: parse block names and parameter signatures (entity-kind parameters only).
fn parse_block_signatures<'a>(
    raw: Option<&'a JsonVal>,
    kinds: &BTreeMap<String, KindDef>,
    limits: &Limits,
    diags: &mut Vec<CompileDiagnostic>,
) -> (BlockSigs, BTreeMap<String, &'a JsonVal>) {
    let mut sigs = BTreeMap::new();
    let mut bodies = BTreeMap::new();
    let Some(bval) = raw else {
        return (sigs, bodies);
    };
    let Some(obj) = bval.as_obj() else {
        diags.push(diag(
            DiagnosticCode::InvalidSchema,
            "$.blocks",
            "blocks must be an object",
        ));
        return (sigs, bodies);
    };
    if obj.len() > limits.max_blocks {
        diags.push(diag(
            DiagnosticCode::LimitExceeded,
            "$.blocks",
            "block count exceeds limit",
        ));
        return (sigs, bodies);
    }
    for (name, def) in obj {
        let bpath = format!("$.blocks.{name}");
        if !is_lower_ident(name) {
            diags.push(diag(
                DiagnosticCode::InvalidIdentifier,
                &bpath,
                format!("invalid block name {name:?}"),
            ));
            continue;
        }
        let Some(dobj) = def.as_obj() else {
            diags.push(diag(
                DiagnosticCode::InvalidSchema,
                &bpath,
                "block definition must be an object",
            ));
            continue;
        };
        if !check_keys(dobj, &["params", "effects"], &bpath, diags) {
            continue;
        }
        let mut params = BTreeMap::new();
        let mut ok = true;
        if let Some(praw) = dobj.get("params") {
            let Some(pobj) = praw.as_obj() else {
                diags.push(diag(
                    DiagnosticCode::InvalidSchema,
                    format!("{bpath}.params"),
                    "block params must be an object",
                ));
                continue;
            };
            for (pn, kval) in pobj {
                if !is_lower_ident(pn) {
                    diags.push(diag(
                        DiagnosticCode::InvalidIdentifier,
                        format!("{bpath}.params.{pn}"),
                        format!("invalid param name {pn:?}"),
                    ));
                    ok = false;
                    continue;
                }
                match kval.as_str() {
                    Some(k) if kinds.contains_key(k) => {
                        params.insert(pn.clone(), k.to_owned());
                    }
                    Some(k) => {
                        diags.push(diag(
                            DiagnosticCode::UnknownReference,
                            format!("{bpath}.params.{pn}"),
                            format!("unknown kind {k:?}"),
                        ));
                        ok = false;
                    }
                    None => {
                        diags.push(diag(
                            DiagnosticCode::TypeMismatch,
                            format!("{bpath}.params.{pn}"),
                            "block param kind must be string",
                        ));
                        ok = false;
                    }
                }
            }
        }
        let Some(eff) = dobj.get("effects") else {
            diags.push(diag(
                DiagnosticCode::InvalidSchema,
                format!("{bpath}.effects"),
                "block requires 'effects'",
            ));
            continue;
        };
        if ok {
            sigs.insert(name.clone(), params);
            bodies.insert(name.clone(), eff);
        }
    }
    (sigs, bodies)
}

fn parse_block_bodies(
    raw_bodies: &BTreeMap<String, &JsonVal>,
    sigs: &BlockSigs,
    ctx: &mut CompileCtx<'_>,
) -> BTreeMap<String, BlockDef> {
    let mut out = BTreeMap::new();
    let mut dummy = BTreeSet::new();
    for (name, raw) in raw_bodies {
        let params = &sigs[name];
        if let Some(effects) =
            ctx.parse_effects(raw, params, &format!("$.blocks.{name}.effects"), &mut dummy)
        {
            out.insert(
                name.clone(),
                BlockDef {
                    name: name.clone(),
                    params: params.clone(),
                    effects,
                },
            );
        }
    }
    out
}

/// Direct callees of an effect sequence (walks `first_match` arms/else and `choose_weighted` options).
fn collect_calls(effects: &[Effect], out: &mut BTreeSet<String>) {
    let mut stack: Vec<&[Effect]> = vec![effects];
    while let Some(seq) = stack.pop() {
        for e in seq {
            match e {
                Effect::Call { block, .. } => {
                    out.insert(block.clone());
                }
                Effect::FirstMatch { arms, otherwise } => {
                    for a in arms {
                        stack.push(&a.effects);
                    }
                    stack.push(otherwise);
                }
                Effect::ChooseWeighted { options } => {
                    for o in options {
                        stack.push(&o.effects);
                    }
                }
                _ => {}
            }
        }
    }
}

/// Container nesting depth of an effect sequence given each callee block's own depth.
/// Flat sequence = 0; each entered `call` / `first_match` / `choose_weighted` adds 1. Bounded
/// recursion: parsed effect trees are no deeper than `max_json_depth`.
fn seq_depth(effects: &[Effect], block_depth: &BTreeMap<String, usize>) -> usize {
    let mut d = 0;
    for e in effects {
        let ed = match e {
            Effect::Call { block, .. } => 1 + block_depth.get(block).copied().unwrap_or(0),
            Effect::FirstMatch { arms, otherwise } => {
                let a = arms
                    .iter()
                    .map(|a| seq_depth(&a.effects, block_depth))
                    .max()
                    .unwrap_or(0);
                1 + a.max(seq_depth(otherwise, block_depth))
            }
            Effect::ChooseWeighted { options } => {
                1 + options
                    .iter()
                    .map(|o| seq_depth(&o.effects, block_depth))
                    .max()
                    .unwrap_or(0)
            }
            _ => 0,
        };
        d = d.max(ed);
    }
    d
}

/// Block graph analysis: cycle detection over *all* blocks (including unused ones) and static
/// combined effect-nesting depth for every block body and every action-rule / trigger root,
/// computed once per block (the call DAG is never expanded). Work is linear in the call graph
/// plus a walk of each block / rule body tree.
fn analyze_blocks(
    blocks: &BTreeMap<String, BlockDef>,
    actions: &[ActionDef],
    triggers: &[TriggerDef],
    limits: &Limits,
    ctx: &mut CompileCtx<'_>,
) {
    let Some(max_depth) = limits.max_effect_depth else {
        return;
    };
    let mut deps: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for (name, b) in blocks {
        let mut c = BTreeSet::new();
        collect_calls(&b.effects, &mut c);
        deps.insert(name.clone(), c);
    }
    let mut color: BTreeMap<String, u8> = BTreeMap::new();
    let mut cyclic = false;
    for name in deps.keys() {
        if color.get(name).copied().unwrap_or(0) == 0 && has_cycle(name, &deps, &mut color) {
            ctx.err(
                DiagnosticCode::CircularBlock,
                format!("$.blocks.{name}"),
                format!("circular block call involving {name:?}"),
            );
            cyclic = true;
        }
    }
    if cyclic {
        return;
    }
    // Resolve block depths callee-first with Kahn's algorithm: every block and edge is visited
    // once (O(blocks + edges) map operations, each O(log blocks) in the ordered maps); the seed
    // queue and the caller lists are in sorted name order, so the traversal is deterministic.
    let mut remaining: BTreeMap<&str, usize> = BTreeMap::new();
    let mut callers: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
    for (name, callees) in &deps {
        remaining.insert(name.as_str(), callees.len());
        for c in callees {
            callers.entry(c.as_str()).or_default().push(name.as_str());
        }
    }
    let mut queue: std::collections::VecDeque<&str> = remaining
        .iter()
        .filter(|(_, n)| **n == 0)
        .map(|(k, _)| *k)
        .collect();
    let mut depth: BTreeMap<String, usize> = BTreeMap::new();
    while let Some(name) = queue.pop_front() {
        depth.insert(name.to_owned(), seq_depth(&blocks[name].effects, &depth));
        for caller in callers.get(name).into_iter().flatten() {
            if let Some(n) = remaining.get_mut(caller) {
                *n -= 1;
                if *n == 0 {
                    queue.push_back(caller);
                }
            }
        }
    }
    if depth.len() != blocks.len() {
        ctx.err(
            DiagnosticCode::CircularBlock,
            "$.blocks",
            "block graph traversal did not reach every block (unexpected cycle)",
        );
        return;
    }
    for (name, d) in &depth {
        if *d > max_depth {
            ctx.err(
                DiagnosticCode::LimitExceeded,
                format!("$.blocks.{name}"),
                format!("block {name:?} effect nesting {d} exceeds max_effect_depth {max_depth}"),
            );
        }
    }
    for (ai, a) in actions.iter().enumerate() {
        for (ri, r) in a.rules.iter().enumerate() {
            let d = seq_depth(&r.effects, &depth);
            if d > max_depth {
                ctx.err(
                    DiagnosticCode::LimitExceeded,
                    format!("$.actions[{ai}].rules[{ri}].effects"),
                    format!("effect nesting {d} exceeds max_effect_depth {max_depth}"),
                );
            }
        }
    }
    for (ti, t) in triggers.iter().enumerate() {
        let d = seq_depth(&t.effects, &depth);
        if d > max_depth {
            ctx.err(
                DiagnosticCode::LimitExceeded,
                format!("$.triggers[{ti}].effects"),
                format!("effect nesting {d} exceeds max_effect_depth {max_depth}"),
            );
        }
    }
}

fn parse_actions(
    raw: Option<&JsonVal>,
    limits: &Limits,
    ctx: &mut CompileCtx<'_>,
) -> Vec<ActionDef> {
    let mut out = Vec::new();
    let Some(arr) = raw.and_then(JsonVal::as_arr) else {
        ctx.err(
            DiagnosticCode::InvalidSchema,
            "$.actions",
            "actions must be an array",
        );
        return out;
    };
    if arr.len() > limits.max_actions {
        ctx.err(
            DiagnosticCode::LimitExceeded,
            "$.actions",
            "action count exceeds limit",
        );
        return out;
    }
    let mut seen_ids = BTreeSet::new();
    let mut dummy_calls = BTreeSet::new();
    for (i, item) in arr.iter().enumerate() {
        let apath = format!("$.actions[{i}]");
        let Some(obj) = item.as_obj() else {
            ctx.err(
                DiagnosticCode::InvalidSchema,
                &apath,
                "action must be an object",
            );
            continue;
        };
        if !ctx.check_allowed_keys(
            obj,
            &[
                "id",
                "category",
                "label",
                "params",
                "allow_when",
                "discover_when",
                "rules",
            ],
            &apath,
        ) {
            continue;
        }
        let Some(id) = obj.get("id").and_then(JsonVal::as_str) else {
            ctx.err(
                DiagnosticCode::InvalidIdentifier,
                format!("{apath}.id"),
                "action requires string id",
            );
            continue;
        };
        if !is_lower_ident(id) {
            ctx.err(
                DiagnosticCode::InvalidIdentifier,
                format!("{apath}.id"),
                format!("invalid action id {id:?}"),
            );
            continue;
        }
        if !seen_ids.insert(id.to_owned()) {
            ctx.err(
                DiagnosticCode::DuplicateIdentifier,
                format!("{apath}.id"),
                format!("duplicate action id {id:?}"),
            );
            continue;
        }
        let category = match obj.get("category") {
            None => "action".to_owned(),
            Some(v) => match v.as_str() {
                Some(s) if !s.is_empty() && s.len() <= 64 => s.to_owned(),
                _ => {
                    ctx.err(
                        DiagnosticCode::TypeMismatch,
                        format!("{apath}.category"),
                        "category must be a non-empty string (<= 64 bytes)",
                    );
                    continue;
                }
            },
        };
        let mut params = BTreeMap::new();
        let mut raw_param_scopes: BTreeMap<String, JsonVal> = BTreeMap::new();
        if let Some(praw) = obj.get("params") {
            let Some(pobj) = praw.as_obj() else {
                ctx.err(
                    DiagnosticCode::InvalidSchema,
                    format!("{apath}.params"),
                    "params must be an object",
                );
                continue;
            };
            for (pname, pdef) in pobj {
                let ppath = format!("{apath}.params.{pname}");
                if !is_lower_ident(pname) {
                    ctx.err(
                        DiagnosticCode::InvalidIdentifier,
                        &ppath,
                        "invalid param name",
                    );
                    continue;
                }
                let kind_str = if let Some(m) = pdef.as_obj() {
                    if !ctx.check_allowed_keys(m, &["kind", "scope"], &ppath) {
                        continue;
                    }
                    if let Some(sraw) = m.get("scope") {
                        raw_param_scopes.insert(pname.clone(), sraw.clone());
                    }
                    m.get("kind").and_then(JsonVal::as_str)
                } else {
                    pdef.as_str()
                };
                let Some(kname) = kind_str else {
                    ctx.err(
                        DiagnosticCode::InvalidSchema,
                        &ppath,
                        "param requires string 'kind' or kind object { \"kind\": \"...\" }",
                    );
                    continue;
                };
                if !ctx.kinds.contains_key(kname) {
                    ctx.err(
                        DiagnosticCode::UnknownReference,
                        &ppath,
                        format!("unknown kind {kname:?}"),
                    );
                    continue;
                }
                params.insert(pname.clone(), kname.to_owned());
            }
        }
        let mut param_scopes: BTreeMap<String, ParamScope> = BTreeMap::new();
        let mut scope_deps: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
        for pname in params.keys() {
            scope_deps.insert(pname.clone(), BTreeSet::new());
        }
        for (pname, raw_scope) in &raw_param_scopes {
            let Some(kname) = params.get(pname) else {
                continue;
            };
            let mut deps = BTreeSet::new();
            let spath = format!("{apath}.params.{pname}.scope");
            if let Some(parsed_scope) =
                ctx.parse_param_scope(raw_scope, pname, kname, &params, &spath, &mut deps)
            {
                param_scopes.insert(pname.clone(), parsed_scope);
                scope_deps.insert(pname.clone(), deps);
            }
        }
        let param_eval_order = match topo_sort_params(&scope_deps) {
            Some(order) => order,
            None => {
                ctx.err(
                    DiagnosticCode::CircularScope,
                    format!("{apath}.params"),
                    format!("circular parameter scope dependency in action {id:?}"),
                );
                continue;
            }
        };
        let Some(label_str) = obj.get("label").and_then(JsonVal::as_str) else {
            ctx.err(
                DiagnosticCode::InvalidSchema,
                format!("{apath}.label"),
                "action requires string label",
            );
            continue;
        };
        let Some(label) = ctx.parse_template(label_str, &params, &format!("{apath}.label")) else {
            continue;
        };
        let Some(allow_raw) = obj.get("allow_when") else {
            ctx.err(
                DiagnosticCode::InvalidSchema,
                format!("{apath}.allow_when"),
                "action requires allow_when",
            );
            continue;
        };
        let Some(allow_when) = ctx.parse_pred(
            allow_raw,
            &params,
            &format!("{apath}.allow_when"),
            &mut dummy_calls,
        ) else {
            continue;
        };
        let Some(disc_raw) = obj.get("discover_when") else {
            ctx.err(
                DiagnosticCode::InvalidSchema,
                format!("{apath}.discover_when"),
                "action requires discover_when",
            );
            continue;
        };
        let Some(discover_when) = ctx.parse_pred(
            disc_raw,
            &params,
            &format!("{apath}.discover_when"),
            &mut dummy_calls,
        ) else {
            continue;
        };
        let Some(rules_arr) = obj.get("rules").and_then(JsonVal::as_arr) else {
            ctx.err(
                DiagnosticCode::InvalidSchema,
                format!("{apath}.rules"),
                "action requires rules array",
            );
            continue;
        };
        if rules_arr.is_empty() {
            ctx.err(
                DiagnosticCode::InvalidSchema,
                format!("{apath}.rules"),
                "action rules cannot be empty",
            );
            continue;
        }
        let mut rules = Vec::with_capacity(rules_arr.len());
        for (ri, ritem) in rules_arr.iter().enumerate() {
            let rpath = format!("{apath}.rules[{ri}]");
            let Some(robj) = ritem.as_obj() else {
                ctx.err(
                    DiagnosticCode::InvalidSchema,
                    &rpath,
                    "rule must be an object",
                );
                continue;
            };
            if !ctx.check_allowed_keys(robj, &["when", "effects"], &rpath) {
                continue;
            }
            let when = match robj.get("when") {
                Some(w) => {
                    match ctx.parse_pred(w, &params, &format!("{rpath}.when"), &mut dummy_calls) {
                        Some(p) => Some(p),
                        None => continue,
                    }
                }
                None => None,
            };
            let Some(eff_raw) = robj.get("effects") else {
                ctx.err(
                    DiagnosticCode::InvalidSchema,
                    format!("{rpath}.effects"),
                    "rule requires effects",
                );
                continue;
            };
            if let Some(effects) = ctx.parse_effects(
                eff_raw,
                &params,
                &format!("{rpath}.effects"),
                &mut dummy_calls,
            ) {
                rules.push(ActionRule { when, effects });
            }
        }
        out.push(ActionDef {
            id: id.to_owned(),
            category,
            label,
            params,
            param_scopes,
            param_eval_order,
            allow_when,
            discover_when,
            rules,
        });
    }
    out
}

/// Deterministic topological sort of action parameters based on scope dependencies
/// (`param -> set of params its scope references`). Ties are broken lexicographically.
fn topo_sort_params(deps: &BTreeMap<String, BTreeSet<String>>) -> Option<Vec<String>> {
    let mut in_degree: BTreeMap<String, usize> = BTreeMap::new();
    let mut dependents: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for (node, node_deps) in deps {
        in_degree.insert(node.clone(), node_deps.len());
        for dep in node_deps {
            dependents
                .entry(dep.clone())
                .or_default()
                .push(node.clone());
        }
    }
    let mut ready: BTreeSet<String> = in_degree
        .iter()
        .filter(|(_, deg)| **deg == 0)
        .map(|(k, _)| k.clone())
        .collect();
    let mut order = Vec::with_capacity(deps.len());
    while let Some(next) = ready.pop_first() {
        order.push(next.clone());
        if let Some(children) = dependents.get(&next) {
            for child in children {
                if let Some(deg) = in_degree.get_mut(child) {
                    *deg -= 1;
                    if *deg == 0 {
                        ready.insert(child.clone());
                    }
                }
            }
        }
    }
    if order.len() == deps.len() {
        Some(order)
    } else {
        None
    }
}

fn parse_triggers(
    raw: Option<&JsonVal>,
    limits: &Limits,
    ctx: &mut CompileCtx<'_>,
) -> Vec<TriggerDef> {
    let mut out = Vec::new();
    let Some(tval) = raw else {
        return out;
    };
    let Some(arr) = tval.as_arr() else {
        ctx.err(
            DiagnosticCode::InvalidSchema,
            "$.triggers",
            "triggers must be an array",
        );
        return out;
    };
    if arr.len() > limits.max_triggers {
        ctx.err(
            DiagnosticCode::LimitExceeded,
            "$.triggers",
            "trigger count exceeds limit",
        );
        return out;
    }
    let empty_params = BTreeMap::new();
    let mut seen = BTreeSet::new();
    let mut dummy_calls = BTreeSet::new();
    for (i, item) in arr.iter().enumerate() {
        let tpath = format!("$.triggers[{i}]");
        let Some(obj) = item.as_obj() else {
            ctx.err(
                DiagnosticCode::InvalidSchema,
                &tpath,
                "trigger must be an object",
            );
            continue;
        };
        if !ctx.check_allowed_keys(obj, &["id", "activation", "when", "effects"], &tpath) {
            continue;
        }
        let Some(id) = obj.get("id").and_then(JsonVal::as_str) else {
            ctx.err(
                DiagnosticCode::InvalidIdentifier,
                format!("{tpath}.id"),
                "trigger requires string id",
            );
            continue;
        };
        if !is_lower_ident(id) || !seen.insert(id.to_owned()) {
            ctx.err(
                DiagnosticCode::DuplicateIdentifier,
                format!("{tpath}.id"),
                format!("invalid or duplicate trigger id {id:?}"),
            );
            continue;
        }
        match obj.get("activation").and_then(JsonVal::as_str) {
            Some("becomes_true") => {}
            other => {
                ctx.err(
                    DiagnosticCode::InvalidSchema,
                    format!("{tpath}.activation"),
                    format!("unsupported trigger activation {other:?}; Stage 2 supports only \"becomes_true\""),
                );
                continue;
            }
        }
        let Some(wraw) = obj.get("when") else {
            ctx.err(
                DiagnosticCode::InvalidSchema,
                format!("{tpath}.when"),
                "trigger requires when",
            );
            continue;
        };
        let Some(when) = ctx.parse_pred(
            wraw,
            &empty_params,
            &format!("{tpath}.when"),
            &mut dummy_calls,
        ) else {
            continue;
        };
        let Some(eraw) = obj.get("effects") else {
            ctx.err(
                DiagnosticCode::InvalidSchema,
                format!("{tpath}.effects"),
                "trigger requires effects",
            );
            continue;
        };
        let Some(effects) = ctx.parse_effects(
            eraw,
            &empty_params,
            &format!("{tpath}.effects"),
            &mut dummy_calls,
        ) else {
            continue;
        };
        out.push(TriggerDef {
            id: id.to_owned(),
            when,
            effects,
        });
    }
    out
}

fn parse_views(raw: Option<&JsonVal>, limits: &Limits, ctx: &mut CompileCtx<'_>) -> Vec<ViewDef> {
    let mut out = Vec::new();
    let Some(vval) = raw else {
        return out;
    };
    let Some(arr) = vval.as_arr() else {
        ctx.err(
            DiagnosticCode::InvalidSchema,
            "$.views",
            "views must be an array",
        );
        return out;
    };
    if arr.len() > limits.max_views {
        ctx.err(
            DiagnosticCode::LimitExceeded,
            "$.views",
            "view count exceeds limit",
        );
        return out;
    }
    let empty_params = BTreeMap::new();
    let mut seen = BTreeSet::new();
    let mut dummy_calls = BTreeSet::new();
    for (i, item) in arr.iter().enumerate() {
        let vpath = format!("$.views[{i}]");
        let Some(obj) = item.as_obj() else {
            ctx.err(
                DiagnosticCode::InvalidSchema,
                &vpath,
                "view must be an object",
            );
            continue;
        };
        if !ctx.check_allowed_keys(obj, &["id", "title", "sections"], &vpath) {
            continue;
        }
        let Some(id) = obj.get("id").and_then(JsonVal::as_str) else {
            ctx.err(
                DiagnosticCode::InvalidIdentifier,
                format!("{vpath}.id"),
                "view requires string id",
            );
            continue;
        };
        if !is_lower_ident(id) || !seen.insert(id.to_owned()) {
            ctx.err(
                DiagnosticCode::DuplicateIdentifier,
                format!("{vpath}.id"),
                format!("invalid or duplicate view id {id:?}"),
            );
            continue;
        }
        let Some(title) = obj.get("title").and_then(JsonVal::as_str) else {
            ctx.err(
                DiagnosticCode::InvalidSchema,
                format!("{vpath}.title"),
                "view requires string title",
            );
            continue;
        };
        let Some(sarr) = obj.get("sections").and_then(JsonVal::as_arr) else {
            ctx.err(
                DiagnosticCode::InvalidSchema,
                format!("{vpath}.sections"),
                "view requires sections array",
            );
            continue;
        };
        let mut sections = Vec::with_capacity(sarr.len());
        for (si, sitem) in sarr.iter().enumerate() {
            let spath = format!("{vpath}.sections[{si}]");
            let Some(sobj) = sitem.as_obj() else {
                ctx.err(
                    DiagnosticCode::InvalidSchema,
                    &spath,
                    "view section must be an object",
                );
                continue;
            };
            match sobj.get("kind").and_then(JsonVal::as_str) {
                Some("text") => {
                    if !ctx.check_allowed_keys(
                        sobj,
                        &["kind", "title", "text", "variants", "fallback"],
                        &spath,
                    ) {
                        continue;
                    }
                    let stitle = match sobj.get("title") {
                        None => None,
                        Some(v) => match v.as_str() {
                            Some(s) => Some(s.to_owned()),
                            None => {
                                ctx.err(
                                    DiagnosticCode::TypeMismatch,
                                    format!("{spath}.title"),
                                    "text section title must be a string",
                                );
                                continue;
                            }
                        },
                    };
                    if let Some(text) =
                        ctx.parse_text_spec(sobj, &empty_params, &spath, &mut dummy_calls)
                    {
                        sections.push(ViewSectionDef::Text {
                            title: stitle,
                            text,
                        });
                    }
                }
                Some("entity_list") => {
                    if !ctx.check_allowed_keys(
                        sobj,
                        &["kind", "title", "entity_kind", "filter", "label"],
                        &spath,
                    ) {
                        continue;
                    }
                    let Some(stitle) = sobj.get("title").and_then(JsonVal::as_str) else {
                        ctx.err(
                            DiagnosticCode::InvalidSchema,
                            format!("{spath}.title"),
                            "entity_list requires title",
                        );
                        continue;
                    };
                    let Some(ekind) = sobj.get("entity_kind").and_then(JsonVal::as_str) else {
                        ctx.err(
                            DiagnosticCode::InvalidSchema,
                            format!("{spath}.entity_kind"),
                            "entity_list requires entity_kind",
                        );
                        continue;
                    };
                    if !ctx.kinds.contains_key(ekind) {
                        ctx.err(
                            DiagnosticCode::UnknownReference,
                            format!("{spath}.entity_kind"),
                            format!("unknown kind {ekind:?}"),
                        );
                        continue;
                    }
                    let mut list_params = BTreeMap::new();
                    list_params.insert("self".to_owned(), ekind.to_owned());
                    let Some(fraw) = sobj.get("filter") else {
                        ctx.err(
                            DiagnosticCode::InvalidSchema,
                            format!("{spath}.filter"),
                            "entity_list requires filter",
                        );
                        continue;
                    };
                    let Some(filter) = ctx.parse_pred(
                        fraw,
                        &list_params,
                        &format!("{spath}.filter"),
                        &mut dummy_calls,
                    ) else {
                        continue;
                    };
                    let Some(lstr) = sobj.get("label").and_then(JsonVal::as_str) else {
                        ctx.err(
                            DiagnosticCode::InvalidSchema,
                            format!("{spath}.label"),
                            "entity_list requires label",
                        );
                        continue;
                    };
                    let Some(label) =
                        ctx.parse_template(lstr, &list_params, &format!("{spath}.label"))
                    else {
                        continue;
                    };
                    sections.push(ViewSectionDef::EntityList {
                        title: stitle.to_owned(),
                        entity_kind: ekind.to_owned(),
                        filter,
                        label,
                    });
                }
                Some("property_list") => {
                    if !ctx.check_allowed_keys(sobj, &["kind", "title", "entries"], &spath) {
                        continue;
                    }
                    let Some(stitle) = sobj.get("title").and_then(JsonVal::as_str) else {
                        ctx.err(
                            DiagnosticCode::InvalidSchema,
                            format!("{spath}.title"),
                            "property_list requires title",
                        );
                        continue;
                    };
                    let Some(earr) = sobj.get("entries").and_then(JsonVal::as_arr) else {
                        ctx.err(
                            DiagnosticCode::InvalidSchema,
                            format!("{spath}.entries"),
                            "property_list requires entries array",
                        );
                        continue;
                    };
                    let mut entries = Vec::with_capacity(earr.len());
                    for (ei, eitem) in earr.iter().enumerate() {
                        let epath = format!("{spath}.entries[{ei}]");
                        let Some(eobj) = eitem.as_obj() else {
                            ctx.err(
                                DiagnosticCode::InvalidSchema,
                                &epath,
                                "entry must be an object",
                            );
                            continue;
                        };
                        if !ctx.check_allowed_keys(
                            eobj,
                            &["entity", "prop", "label", "visible_when"],
                            &epath,
                        ) {
                            continue;
                        }
                        let Some(ent_raw) = eobj.get("entity") else {
                            ctx.err(
                                DiagnosticCode::InvalidSchema,
                                format!("{epath}.entity"),
                                "entry requires entity",
                            );
                            continue;
                        };
                        let Some(entity) = ctx.parse_entity_ref(
                            ent_raw,
                            &empty_params,
                            &format!("{epath}.entity"),
                        ) else {
                            continue;
                        };
                        let Some(prop) = eobj.get("prop").and_then(JsonVal::as_str) else {
                            ctx.err(
                                DiagnosticCode::InvalidSchema,
                                format!("{epath}.prop"),
                                "entry requires prop",
                            );
                            continue;
                        };
                        if ctx
                            .check_prop_ref(&entity, prop, &empty_params, &epath)
                            .is_none()
                        {
                            continue;
                        }
                        let Some(label) = eobj.get("label").and_then(JsonVal::as_str) else {
                            ctx.err(
                                DiagnosticCode::InvalidSchema,
                                format!("{epath}.label"),
                                "entry requires label",
                            );
                            continue;
                        };
                        let visible_when = match eobj.get("visible_when") {
                            Some(v) => match ctx.parse_pred(
                                v,
                                &empty_params,
                                &format!("{epath}.visible_when"),
                                &mut dummy_calls,
                            ) {
                                Some(p) => Some(p),
                                None => continue,
                            },
                            None => None,
                        };
                        entries.push(PropertyEntryDef {
                            entity,
                            prop: prop.to_owned(),
                            label: label.to_owned(),
                            visible_when,
                        });
                    }
                    sections.push(ViewSectionDef::PropertyList {
                        title: stitle.to_owned(),
                        entries,
                    });
                }
                other => {
                    ctx.err(
                        DiagnosticCode::InvalidSchema,
                        format!("{spath}.kind"),
                        format!("unknown view section kind {other:?}"),
                    );
                }
            }
        }
        out.push(ViewDef {
            id: id.to_owned(),
            title: title.to_owned(),
            sections,
        });
    }
    out
}

fn parse_endings(
    raw: Option<&JsonVal>,
    limits: &Limits,
    ctx: &mut CompileCtx<'_>,
) -> Vec<EndingDef> {
    let mut out = Vec::new();
    let Some(eval) = raw else {
        return out;
    };
    let Some(arr) = eval.as_arr() else {
        ctx.err(
            DiagnosticCode::InvalidSchema,
            "$.endings",
            "endings must be an array",
        );
        return out;
    };
    if arr.len() > limits.max_endings {
        ctx.err(
            DiagnosticCode::LimitExceeded,
            "$.endings",
            "ending count exceeds limit",
        );
        return out;
    }
    let empty_params = BTreeMap::new();
    let mut seen = BTreeSet::new();
    let mut dummy_calls = BTreeSet::new();
    for (i, item) in arr.iter().enumerate() {
        let epath = format!("$.endings[{i}]");
        let Some(obj) = item.as_obj() else {
            ctx.err(
                DiagnosticCode::InvalidSchema,
                &epath,
                "ending must be an object",
            );
            continue;
        };
        if !ctx.check_allowed_keys(obj, &["id", "when", "text", "variants", "fallback"], &epath) {
            continue;
        }
        let Some(id) = obj.get("id").and_then(JsonVal::as_str) else {
            ctx.err(
                DiagnosticCode::InvalidIdentifier,
                format!("{epath}.id"),
                "ending requires string id",
            );
            continue;
        };
        if !is_lower_ident(id) || !seen.insert(id.to_owned()) {
            ctx.err(
                DiagnosticCode::DuplicateIdentifier,
                format!("{epath}.id"),
                format!("invalid or duplicate ending id {id:?}"),
            );
            continue;
        }
        let Some(wraw) = obj.get("when") else {
            ctx.err(
                DiagnosticCode::InvalidSchema,
                format!("{epath}.when"),
                "ending requires when",
            );
            continue;
        };
        let Some(when) = ctx.parse_pred(
            wraw,
            &empty_params,
            &format!("{epath}.when"),
            &mut dummy_calls,
        ) else {
            continue;
        };
        let Some(text) = ctx.parse_text_spec(obj, &empty_params, &epath, &mut dummy_calls) else {
            continue;
        };
        out.push(EndingDef {
            id: id.to_owned(),
            when,
            text,
        });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The former recursive implementation, kept verbatim as the oracle for equivalence.
    fn has_cycle_recursive(
        node: &str,
        deps: &BTreeMap<String, BTreeSet<String>>,
        color: &mut BTreeMap<String, u8>,
    ) -> bool {
        color.insert(node.to_owned(), 1);
        if let Some(neighbors) = deps.get(node) {
            for next in neighbors {
                match color.get(next).copied().unwrap_or(0) {
                    1 => return true,
                    0 if has_cycle_recursive(next, deps, color) => return true,
                    _ => {}
                }
            }
        }
        color.insert(node.to_owned(), 2);
        false
    }

    fn graph(edges: &[(&str, &[&str])]) -> BTreeMap<String, BTreeSet<String>> {
        edges
            .iter()
            .map(|(k, v)| ((*k).to_owned(), v.iter().map(|s| (*s).to_owned()).collect()))
            .collect()
    }

    type Deps = BTreeMap<String, BTreeSet<String>>;
    type CycleCheck = fn(&str, &Deps, &mut BTreeMap<String, u8>) -> bool;

    /// Drive a detector exactly as `parse_pred_bodies` does and return the roots that reported a
    /// cycle plus the final colour map.
    fn drive(
        deps: &BTreeMap<String, BTreeSet<String>>,
        detect: CycleCheck,
    ) -> (Vec<String>, BTreeMap<String, u8>) {
        let mut color = BTreeMap::new();
        let mut reported = Vec::new();
        for name in deps.keys() {
            if color.get(name).copied().unwrap_or(0) == 0 && detect(name, deps, &mut color) {
                reported.push(name.clone());
            }
        }
        (reported, color)
    }

    #[test]
    fn iterative_cycle_check_matches_the_recursive_oracle_on_small_graphs() {
        // A shared dependency (diamond) is not a cycle.
        let diamond = graph(&[("a", &["b", "c"]), ("b", &["d"]), ("c", &["d"]), ("d", &[])]);
        assert!(drive(&diamond, has_cycle).0.is_empty());
        assert_eq!(drive(&graph(&[("a", &["a"])]), has_cycle).0, ["a"]);
        assert_eq!(
            drive(&graph(&[("a", &["b"]), ("b", &["a"])]), has_cycle).0,
            ["a"]
        );
        // Edge to a name with no entry in the map (its body failed to parse) is a leaf.
        assert!(drive(&graph(&[("a", &["ghost"])]), has_cycle).0.is_empty());
    }

    #[test]
    fn iterative_cycle_check_matches_the_recursive_oracle_on_random_graphs() {
        // Deterministic xorshift; no external RNG.
        let mut x: u64 = 0x9E37_79B9_7F4A_7C15;
        let mut next = move || {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            x
        };
        for case in 0..3_000 {
            let n = 1 + (next() % 12) as usize;
            let names: Vec<String> = (0..n + 2).map(|i| format!("p{i:02}")).collect();
            let mut deps: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
            for name in names.iter().take(n) {
                let mut set = BTreeSet::new();
                for _ in 0..(next() % 4) {
                    // Targets include two names that never get an entry.
                    set.insert(names[(next() % (n as u64 + 2)) as usize].clone());
                }
                deps.insert(name.clone(), set);
            }
            let old = drive(&deps, has_cycle_recursive);
            let new = drive(&deps, has_cycle);
            assert_eq!(old, new, "case {case}: {deps:?}");
        }
    }

    #[test]
    fn predicate_bodies_are_borrowed_from_the_parsed_tree_not_cloned() {
        let tree = parse_strict_json(
            br#"{"p":{"params":{},"expr":{"op":"true"}},"q":{"expr":{"op":"false"}}}"#,
            1024,
            8,
            64,
        )
        .unwrap();
        let kinds = BTreeMap::new();
        let mut diags = Vec::new();
        let (sigs, bodies) = parse_pred_signatures(Some(&tree), &kinds, &mut diags);
        assert!(diags.is_empty(), "{diags:?}");
        assert_eq!(sigs.len(), 2);
        for name in ["p", "q"] {
            let original = tree.as_obj().unwrap()[name].as_obj().unwrap()["expr"].clone();
            assert_eq!(*bodies[name], original, "same content");
            // Same address as the node inside `tree`: borrowed, not a deep copy.
            let inside = &tree.as_obj().unwrap()[name].as_obj().unwrap()["expr"];
            assert!(std::ptr::eq(bodies[name], inside), "{name} was cloned");
        }
    }
}
