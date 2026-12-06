//! Experimental lossless JSON snapshot export and invariant-validated restoration.

use crate::json_strict::{JsonVal, parse_strict_json};
use crate::model::{PropType, Value};
use crate::profile::is_well_formed_profile_id;
use crate::rng::{DecimalI64, DecimalU64, parse_canonical_i64};
use crate::session::Session;
use crate::state::{RelStore, WorldState};
use serde::{Serialize, Serializer};
use std::collections::BTreeMap;
use std::fmt;

/// Experimental snapshot contract version. `exp-1` adds the required `execution_profile_id`.
/// `exp-0` snapshots are refused as `UnsupportedSnapshotVersion`; there is no migration and no
/// compatibility claim for them.
pub const EXPERIMENTAL_SNAPSHOT_VERSION: &str = "thinkbrain-snapshot-exp-1";

/// EXPERIMENT (Palimpsest): sparse snapshot version. Only produced and accepted by a session whose
/// execution profile selects sparse persistence; a dense session refuses it and a sparse session
/// refuses `thinkbrain-snapshot-exp-1`, both as `UnsupportedSnapshotVersion`. No migration.
pub const EXPERIMENTAL_SPARSE_SNAPSHOT_VERSION: &str = "thinkbrain-snapshot-exp-2";

/// Name of the snapshot header field carrying the execution-profile identity.
pub(crate) const PROFILE_ID_FIELD: &str = "execution_profile_id";

/// Worst-case pretty-printed bytes of the profile-identity header line:
/// 2 indent + quoted key + `: ` + quoted 64-hex id + `,\n`.
pub(crate) const PROFILE_ID_FIELD_WORST_BYTES: usize =
    2 + (PROFILE_ID_FIELD.len() + 2) + 2 + (64 + 2) + 2;

const ALLOWED_SNAPSHOT_KEYS: &[&str] = &[
    "snapshot_schema_version",
    "world_id",
    "world_digest",
    "execution_profile_id",
    "step",
    "rng_seed",
    "rng_state",
    "ended",
    "props",
    "rels",
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RestoreError {
    InvalidJson(String),
    UnsupportedSnapshotVersion(String),
    InvalidSchema(String),
    WorldIdMismatch {
        expected: String,
        found: String,
    },
    WorldDigestMismatch {
        expected: String,
        found: String,
    },
    /// The snapshot was written under a different execution profile than the active session's.
    ExecutionProfileMismatch {
        expected: String,
        found: String,
    },
    ImmutableRelationModified(String),
    /// Sparse only: a property the compiler proves no rule can write was present in `props`,
    /// even if it equals its initial value.
    ImmutablePropertyModified {
        entity: String,
        prop: String,
    },
    /// Sparse only: a non-canonical encoding (empty entity object, or a writable value equal to
    /// the entity's initial value). The canonical form omits both.
    NonCanonicalProperty {
        entity: String,
        prop: String,
        reason: String,
    },
    /// Sparse only: a mutable relation was not present in `rels` (it must appear exactly once).
    MissingRelation(String),
    /// Sparse only: the snapshot parsed and validated but its bytes are not the canonical
    /// rendering of the state they describe (whitespace, key order, escapes, integer spelling).
    NonCanonicalEncoding,
    /// Sparse only: an edge list that is not exactly the exported form (each edge in its canonical
    /// endpoint order, strictly ascending, no duplicates), so one state has one encoding.
    NonCanonicalRelation {
        rel: String,
        reason: String,
    },
    UnknownEntity(String),
    MissingEntity(String),
    UnknownProperty {
        entity: String,
        prop: String,
    },
    MissingProperty {
        entity: String,
        prop: String,
    },
    InvalidPropertyValue {
        entity: String,
        prop: String,
        reason: String,
    },
    UnknownRelation(String),
    RelationKindMismatch {
        rel: String,
        from: String,
        to: String,
    },
    CardinalityViolation(String),
    MutableEdgeLimitExceeded {
        count: usize,
        max: usize,
    },
    InvalidEnding(String),
    InvalidU64 {
        field: String,
        reason: String,
    },
}

impl fmt::Display for RestoreError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidJson(m) => write!(f, "invalid snapshot JSON: {m}"),
            Self::UnsupportedSnapshotVersion(v) => {
                write!(f, "unsupported snapshot_schema_version {v:?}")
            }
            Self::InvalidSchema(m) => write!(f, "invalid snapshot schema: {m}"),
            Self::WorldIdMismatch { expected, found } => {
                write!(
                    f,
                    "world_id mismatch: expected {expected:?}, found {found:?}"
                )
            }
            Self::WorldDigestMismatch { expected, found } => {
                write!(
                    f,
                    "world_digest mismatch: expected {expected:?}, found {found:?}"
                )
            }
            Self::ExecutionProfileMismatch { expected, found } => {
                write!(
                    f,
                    "execution_profile_id mismatch: expected {expected:?}, found {found:?}"
                )
            }
            Self::ImmutableRelationModified(rel) => {
                write!(f, "snapshot attempts to supply immutable relation {rel:?}")
            }
            Self::ImmutablePropertyModified { entity, prop } => write!(
                f,
                "snapshot supplies property {prop:?} of {entity:?}, which no rule can write"
            ),
            Self::NonCanonicalProperty {
                entity,
                prop,
                reason,
            } => write!(f, "non-canonical snapshot for {entity}.{prop}: {reason}"),
            Self::NonCanonicalRelation { rel, reason } => {
                write!(f, "non-canonical edge list for relation {rel:?}: {reason}")
            }
            Self::NonCanonicalEncoding => write!(
                f,
                "snapshot is valid but not byte-identical to the canonical rendering of its state"
            ),
            Self::MissingRelation(rel) => {
                write!(f, "mutable relation {rel:?} missing from snapshot rels")
            }
            Self::UnknownEntity(id) => write!(f, "unknown entity {id:?} in snapshot"),
            Self::MissingEntity(id) => write!(f, "missing entity {id:?} in snapshot"),
            Self::UnknownProperty { entity, prop } => {
                write!(f, "unknown property {prop:?} on entity {entity:?}")
            }
            Self::MissingProperty { entity, prop } => {
                write!(f, "missing property {prop:?} on entity {entity:?}")
            }
            Self::InvalidPropertyValue {
                entity,
                prop,
                reason,
            } => write!(f, "invalid value for {entity}.{prop}: {reason}"),
            Self::UnknownRelation(rel) => write!(f, "unknown relation {rel:?} in snapshot"),
            Self::RelationKindMismatch { rel, from, to } => {
                write!(
                    f,
                    "relation {rel:?} endpoint kind mismatch for ({from:?}, {to:?})"
                )
            }
            Self::CardinalityViolation(m) => write!(f, "relation cardinality violation: {m}"),
            Self::MutableEdgeLimitExceeded { count, max } => {
                write!(f, "mutable edge count {count} exceeds limit {max}")
            }
            Self::InvalidEnding(id) => write!(f, "unknown ending id {id:?} in snapshot"),
            Self::InvalidU64 { field, reason } => {
                write!(f, "invalid u64 field {field:?}: {reason}")
            }
        }
    }
}

impl std::error::Error for RestoreError {}

struct SnapshotValue<'a>(&'a Value);

impl Serialize for SnapshotValue<'_> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        match self.0 {
            Value::Bool(b) => serializer.serialize_bool(*b),
            Value::Int(i) => DecimalI64(*i).serialize(serializer),
            Value::Text(s) => serializer.serialize_str(s),
        }
    }
}

#[derive(Serialize)]
struct SnapshotDto<'a> {
    snapshot_schema_version: &'static str,
    world_id: &'a str,
    world_digest: &'a str,
    execution_profile_id: &'a str,
    step: DecimalU64,
    rng_seed: DecimalU64,
    rng_state: DecimalU64,
    ended: Option<&'a str>,
    props: BTreeMap<&'a str, BTreeMap<&'a str, SnapshotValue<'a>>>,
    rels: BTreeMap<String, Vec<(String, String)>>,
}

/// The sparse (`exp-2`) wire shape. Field order is the ASCII order of the key names, so the
/// serializer's output is already sorted at every level (maps are `BTreeMap`s) and equals
/// `serde_json::to_string` of the same data parsed into a sorted `Value`. Compact: no whitespace
/// outside strings, no trailing newline. Every identifier is `[a-z][a-z0-9_]*`, so keys never
/// need escaping; only text values can.
#[derive(Serialize)]
struct SparseSnapshotDto<'a> {
    ended: Option<&'a str>,
    execution_profile_id: &'a str,
    props: BTreeMap<&'a str, BTreeMap<&'a str, SnapshotValue<'a>>>,
    rels: BTreeMap<&'a str, Vec<(&'a str, &'a str)>>,
    rng_seed: DecimalU64,
    rng_state: DecimalU64,
    snapshot_schema_version: &'static str,
    step: DecimalU64,
    world_digest: &'a str,
    world_id: &'a str,
}

/// An `io::Write` that holds the bytes a snapshot must be and compares each chunk against them as
/// it is produced. It never buffers the rendering. A mismatch, an overrun or (checked by the
/// caller) a short rendering means the input was not the canonical encoding.
struct EqWriter<'a> {
    expected: &'a [u8],
    pos: usize,
    mismatch: bool,
}

impl<'a> EqWriter<'a> {
    fn new(expected: &'a [u8]) -> Self {
        Self {
            expected,
            pos: 0,
            mismatch: false,
        }
    }

    /// True only if every produced byte matched and the expected bytes are fully consumed.
    fn is_complete_match(&self) -> bool {
        !self.mismatch && self.pos == self.expected.len()
    }
}

impl std::io::Write for EqWriter<'_> {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        if buf.is_empty() {
            return Ok(0);
        }
        let end = self.pos.checked_add(buf.len());
        match end {
            Some(end) if end <= self.expected.len() && self.expected[self.pos..end] == *buf => {
                self.pos = end;
                Ok(buf.len())
            }
            _ => {
                self.mismatch = true;
                Err(std::io::Error::other("non-canonical"))
            }
        }
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

impl Session {
    /// Stream the one canonical sparse (`exp-2`) rendering of `state` into `w`: fixed key order,
    /// compact layout, deviation-only `props`, every mutable relation. `restore` accepts exactly
    /// the bytes this produces for the state it parsed, and nothing else.
    fn write_sparse<W: std::io::Write>(
        &self,
        state: &WorldState,
        w: W,
    ) -> Result<(), serde_json::Error> {
        let profile_id = self.world.execution_profile_id();
        // Internal state is already deviation-only and, by the write guard and restore
        // validation, every deviation is a writable slot.
        let props = state
            .props
            .iter()
            .filter(|(_, m)| !m.is_empty())
            .map(|(eid, m)| {
                (
                    eid.as_str(),
                    m.iter()
                        .map(|(p, v)| (p.as_str(), SnapshotValue(v)))
                        .collect::<BTreeMap<_, _>>(),
                )
            })
            .collect();
        let dto = SparseSnapshotDto {
            ended: state.ended.as_deref(),
            execution_profile_id: &profile_id,
            props,
            rels: state.mutable_rels.export_sorted_ref(),
            rng_seed: DecimalU64(state.rng_seed),
            rng_state: DecimalU64(state.rng_state),
            snapshot_schema_version: EXPERIMENTAL_SPARSE_SNAPSHOT_VERSION,
            step: DecimalU64(state.step),
            world_digest: &self.world.digest,
            world_id: &self.world.data.world_id,
        };
        serde_json::to_writer(w, &dto)
    }
}

impl Session {
    /// Export deterministic, lossless experimental snapshot JSON (mutable state only).
    pub fn export_snapshot_json(&self) -> Result<String, serde_json::Error> {
        let profile_id = self.world.execution_profile_id();
        if self.world.writable.is_some() {
            let mut out = Vec::new();
            self.write_sparse(&self.state, &mut out)?;
            // serde_json writes valid UTF-8 only.
            return Ok(String::from_utf8(out).expect("serde_json emits UTF-8"));
        }
        let props = self
            .world
            .data
            .entities
            .iter()
            .map(|(eid, edef)| {
                let inner = edef
                    .initial_props
                    .iter()
                    .map(|(pname, base)| {
                        let val = self
                            .state
                            .props
                            .get(eid)
                            .and_then(|m| m.get(pname))
                            .unwrap_or(base);
                        (pname.as_str(), SnapshotValue(val))
                    })
                    .collect();
                (eid.as_str(), inner)
            })
            .collect();
        let dto = SnapshotDto {
            snapshot_schema_version: EXPERIMENTAL_SNAPSHOT_VERSION,
            world_id: &self.world.data.world_id,
            world_digest: &self.world.digest,
            execution_profile_id: &profile_id,
            step: DecimalU64(self.state.step),
            rng_seed: DecimalU64(self.state.rng_seed),
            rng_state: DecimalU64(self.state.rng_state),
            ended: self.state.ended.as_deref(),
            props,
            rels: self.state.mutable_rels.export_sorted(),
        };
        serde_json::to_string_pretty(&dto)
    }

    /// Restore mutable session state from untrusted snapshot JSON bytes.
    ///
    /// Fails closed on any schema, digest, immutable-relation, or invariant violation,
    /// leaving the existing session bit-for-bit untouched.
    pub fn restore_snapshot_bytes(&mut self, raw: &[u8]) -> Result<(), RestoreError> {
        let lim = &self.world.limits;
        let parsed = parse_strict_json(
            raw,
            lim.max_snapshot_bytes,
            lim.max_json_depth,
            lim.max_snapshot_nodes,
        )
        .map_err(|e| RestoreError::InvalidJson(e.to_string()))?;

        let Some(root) = parsed.as_obj() else {
            return Err(RestoreError::InvalidSchema(
                "snapshot root must be a JSON object".to_owned(),
            ));
        };

        for k in root.keys() {
            if !ALLOWED_SNAPSHOT_KEYS.contains(&k.as_str()) {
                return Err(RestoreError::InvalidSchema(format!(
                    "unknown snapshot field {k:?}"
                )));
            }
        }

        let sparse = self.world.writable.is_some();
        let expected_version = if sparse {
            EXPERIMENTAL_SPARSE_SNAPSHOT_VERSION
        } else {
            EXPERIMENTAL_SNAPSHOT_VERSION
        };
        match root
            .get("snapshot_schema_version")
            .and_then(JsonVal::as_str)
        {
            Some(v) if v == expected_version => {}
            Some(v) => return Err(RestoreError::UnsupportedSnapshotVersion(v.to_owned())),
            None => {
                return Err(RestoreError::InvalidSchema(
                    "missing snapshot_schema_version".to_owned(),
                ));
            }
        }

        let found_world_id = root
            .get("world_id")
            .and_then(JsonVal::as_str)
            .ok_or_else(|| RestoreError::InvalidSchema("missing world_id".to_owned()))?;
        if found_world_id != self.world.data.world_id {
            return Err(RestoreError::WorldIdMismatch {
                expected: self.world.data.world_id.clone(),
                found: found_world_id.to_owned(),
            });
        }

        let found_digest = root
            .get("world_digest")
            .and_then(JsonVal::as_str)
            .ok_or_else(|| RestoreError::InvalidSchema("missing world_digest".to_owned()))?;
        if found_digest != self.world.digest {
            return Err(RestoreError::WorldDigestMismatch {
                expected: self.world.digest.clone(),
                found: found_digest.to_owned(),
            });
        }

        let found_profile = root
            .get(PROFILE_ID_FIELD)
            .and_then(JsonVal::as_str)
            .ok_or_else(|| {
                RestoreError::InvalidSchema(format!("missing or non-string {PROFILE_ID_FIELD}"))
            })?;
        if !is_well_formed_profile_id(found_profile) {
            return Err(RestoreError::InvalidSchema(format!(
                "malformed {PROFILE_ID_FIELD}: expected 64 lowercase hex digits"
            )));
        }
        let expected_profile = self.world.execution_profile_id();
        if found_profile != expected_profile {
            return Err(RestoreError::ExecutionProfileMismatch {
                expected: expected_profile,
                found: found_profile.to_owned(),
            });
        }

        let step = parse_decimal_u64(root.get("step"), "step")?;
        let rng_seed = parse_decimal_u64(root.get("rng_seed"), "rng_seed")?;
        let rng_state = parse_decimal_u64(root.get("rng_state"), "rng_state")?;

        if sparse && root.get("ended").is_none() {
            // Canonical form: `ended` is always present (null or an ending id), so an absent
            // field and an explicit null are not two encodings of one state.
            return Err(RestoreError::InvalidSchema(
                "ended is required (null or an ending id)".to_owned(),
            ));
        }
        let ended = match root.get("ended") {
            Some(JsonVal::Null) | None => None,
            Some(JsonVal::Str(eid)) => {
                if self.world.data.endings.iter().any(|e| &e.id == eid) {
                    Some(eid.clone())
                } else {
                    return Err(RestoreError::InvalidEnding(eid.clone()));
                }
            }
            Some(_) => {
                return Err(RestoreError::InvalidSchema(
                    "ended must be string or null".to_owned(),
                ));
            }
        };

        let new_state_props = if sparse {
            self.parse_sparse_props(root)?
        } else {
            // Dense exp-1: validate properties completely (every entity and every declared property).
            let raw_props = root
                .get("props")
                .and_then(JsonVal::as_obj)
                .ok_or_else(|| RestoreError::InvalidSchema("props must be an object".to_owned()))?;

            for eid in raw_props.keys() {
                if !self.world.data.entities.contains_key(eid) {
                    return Err(RestoreError::UnknownEntity(eid.clone()));
                }
            }

            let mut new_props: BTreeMap<String, BTreeMap<String, Value>> = BTreeMap::new();
            for (eid, edef) in &self.world.data.entities {
                let Some(ent_raw) = raw_props.get(eid) else {
                    return Err(RestoreError::MissingEntity(eid.clone()));
                };
                let Some(ent_obj) = ent_raw.as_obj() else {
                    return Err(RestoreError::InvalidSchema(format!(
                        "props.{eid} must be an object"
                    )));
                };
                let kdef = &self.world.data.kinds[&edef.kind];
                for pname in ent_obj.keys() {
                    if !kdef.properties.contains_key(pname) {
                        return Err(RestoreError::UnknownProperty {
                            entity: eid.clone(),
                            prop: pname.clone(),
                        });
                    }
                }
                let mut validated_map = BTreeMap::new();
                for (pname, pt) in &kdef.properties {
                    let Some(raw_v) = ent_obj.get(pname) else {
                        return Err(RestoreError::MissingProperty {
                            entity: eid.clone(),
                            prop: pname.clone(),
                        });
                    };
                    let val = match (pt, raw_v) {
                        (PropType::Bool { .. }, JsonVal::Bool(b)) => Value::Bool(*b),
                        (PropType::Int { .. }, JsonVal::Str(s)) => match parse_canonical_i64(s) {
                            Ok(i) => Value::Int(i),
                            Err(reason) => {
                                return Err(RestoreError::InvalidPropertyValue {
                                    entity: eid.clone(),
                                    prop: pname.clone(),
                                    reason,
                                });
                            }
                        },
                        (PropType::Int { .. }, _) => {
                            return Err(RestoreError::InvalidPropertyValue {
                                entity: eid.clone(),
                                prop: pname.clone(),
                                reason: "int snapshot value must be a canonical DecimalI64 string"
                                    .to_owned(),
                            });
                        }
                        (PropType::Enum { .. } | PropType::Text { .. }, JsonVal::Str(s)) => {
                            Value::Text(s.clone())
                        }
                        _ => {
                            return Err(RestoreError::InvalidPropertyValue {
                                entity: eid.clone(),
                                prop: pname.clone(),
                                reason: format!("expected {}", pt.type_tag()),
                            });
                        }
                    };
                    if let Err(reason) = pt.validate_value(&val) {
                        return Err(RestoreError::InvalidPropertyValue {
                            entity: eid.clone(),
                            prop: pname.clone(),
                            reason,
                        });
                    }
                    validated_map.insert(pname.clone(), val);
                }
                new_props.insert(eid.clone(), validated_map);
            }
            WorldState::sparse_from_full(&self.world, new_props)
        };

        // Validate relations: strictly reject any immutable relation; validate mutable edges.
        let raw_rels = root
            .get("rels")
            .and_then(JsonVal::as_obj)
            .ok_or_else(|| RestoreError::InvalidSchema("rels must be an object".to_owned()))?;

        let mut new_mutable_rels = RelStore::default();
        let mut strict_targets = crate::state::StrictTargets::default();
        for rdef in self.world.data.relations.values() {
            if rdef.mutable {
                new_mutable_rels.edges.entry(rdef.name.clone()).or_default();
            }
        }

        for (rname, edge_val) in raw_rels {
            let Some(rdef) = self.world.data.relations.get(rname) else {
                return Err(RestoreError::UnknownRelation(rname.clone()));
            };
            if !rdef.mutable {
                return Err(RestoreError::ImmutableRelationModified(rname.clone()));
            }
            let Some(edges_arr) = edge_val.as_arr() else {
                return Err(RestoreError::InvalidSchema(format!(
                    "rels.{rname} must be an array of [from, to] pairs"
                )));
            };
            let mut previous: Option<(String, String)> = None;
            for pair in edges_arr {
                let Some(pair_arr) = pair.as_arr() else {
                    return Err(RestoreError::InvalidSchema(format!(
                        "rels.{rname} entries must be 2-element arrays"
                    )));
                };
                if pair_arr.len() != 2 {
                    return Err(RestoreError::InvalidSchema(format!(
                        "rels.{rname} entries must have length 2"
                    )));
                }
                let (Some(from), Some(to)) = (pair_arr[0].as_str(), pair_arr[1].as_str()) else {
                    return Err(RestoreError::InvalidSchema(format!(
                        "rels.{rname} endpoints must be strings"
                    )));
                };
                let Some(fe) = self.world.data.entities.get(from) else {
                    return Err(RestoreError::UnknownEntity(from.to_owned()));
                };
                let Some(te) = self.world.data.entities.get(to) else {
                    return Err(RestoreError::UnknownEntity(to.to_owned()));
                };
                if !rdef.from_kinds.contains(&fe.kind) || !rdef.to_kinds.contains(&te.kind) {
                    return Err(RestoreError::RelationKindMismatch {
                        rel: rname.clone(),
                        from: from.to_owned(),
                        to: to.to_owned(),
                    });
                }
                if sparse {
                    let canon = RelStore::canonical_pair(rdef, from, to);
                    if (from, to) != (canon.0.as_str(), canon.1.as_str()) {
                        return Err(RestoreError::NonCanonicalRelation {
                            rel: rname.clone(),
                            reason: format!(
                                "edge [{from:?}, {to:?}] is not in canonical endpoint order"
                            ),
                        });
                    }
                    if previous.as_ref().is_some_and(|p| *p >= canon) {
                        return Err(RestoreError::NonCanonicalRelation {
                            rel: rname.clone(),
                            reason: "edges must be strictly ascending with no duplicates"
                                .to_owned(),
                        });
                    }
                    previous = Some(canon);
                }
                new_mutable_rels
                    .insert_strict_initial(rdef, from, to, &mut strict_targets)
                    .map_err(RestoreError::CardinalityViolation)?;
                // Abort the moment the cap is crossed, not after the whole list is loaded.
                let loaded = new_mutable_rels.total_edges();
                if loaded > lim.max_mutable_edges {
                    return Err(RestoreError::MutableEdgeLimitExceeded {
                        count: loaded,
                        max: lim.max_mutable_edges,
                    });
                }
            }
        }

        if sparse {
            // Every mutable relation must appear exactly once (strict JSON already forbids a
            // duplicate key). An omitted relation must not mean "initial edges" or "empty".
            for rdef in self.world.data.relations.values() {
                if rdef.mutable && !raw_rels.contains_key(&rdef.name) {
                    return Err(RestoreError::MissingRelation(rdef.name.clone()));
                }
            }
        }

        let total_edges = new_mutable_rels.total_edges();
        if total_edges > lim.max_mutable_edges {
            return Err(RestoreError::MutableEdgeLimitExceeded {
                count: total_edges,
                max: lim.max_mutable_edges,
            });
        }

        // The parsed document is no longer needed; free it before verification so it never
        // overlaps the canonical comparison.
        drop(parsed);
        let candidate = WorldState {
            step,
            rng_seed,
            rng_state,
            ended,
            props: new_state_props,
            mutable_rels: new_mutable_rels,
        };
        if sparse {
            // Canonical-or-reject: exactly one byte string encodes a state. Re-render the
            // validated state straight into a comparator (no second copy of the text) and
            // require every byte to match with nothing left over. This closes whitespace, key
            // order, string escapes and integer spellings at once without enumerating them.
            let mut eq = EqWriter::new(raw);
            match self.write_sparse(&candidate, &mut eq) {
                Ok(()) if eq.is_complete_match() => {}
                // Rendered fine but the input was longer or shorter than the rendering.
                Ok(()) => return Err(RestoreError::NonCanonicalEncoding),
                // The comparator stopped serde at the first differing byte.
                Err(_) if eq.mismatch => return Err(RestoreError::NonCanonicalEncoding),
                Err(e) => {
                    return Err(RestoreError::InvalidSchema(format!(
                        "cannot re-render snapshot: {e}"
                    )));
                }
            }
        }
        // All invariants passed: swap atomically into active session.
        self.state = candidate;
        Ok(())
    }
}

impl Session {
    /// Sparse (`exp-2`) `props`: only nonempty entity objects holding writable slots whose value
    /// differs from that entity's own initial value. Everything else is rejected, never repaired.
    fn parse_sparse_props(
        &self,
        root: &crate::json_strict::JsonObj,
    ) -> Result<BTreeMap<String, BTreeMap<String, Value>>, RestoreError> {
        let raw_props = root
            .get("props")
            .and_then(JsonVal::as_obj)
            .ok_or_else(|| RestoreError::InvalidSchema("props must be an object".to_owned()))?;
        let Some(ws) = &self.world.writable else {
            return Err(RestoreError::InvalidSchema(
                "sparse restore without a write-set".to_owned(),
            ));
        };
        let mut out: BTreeMap<String, BTreeMap<String, Value>> = BTreeMap::new();
        for (eid, ent_raw) in raw_props {
            let Some(edef) = self.world.data.entities.get(eid) else {
                return Err(RestoreError::UnknownEntity(eid.clone()));
            };
            let Some(ent_obj) = ent_raw.as_obj() else {
                return Err(RestoreError::InvalidSchema(format!(
                    "props.{eid} must be an object"
                )));
            };
            if ent_obj.is_empty() {
                return Err(RestoreError::InvalidSchema(format!(
                    "props.{eid} is empty; the canonical form omits entities with no deviation"
                )));
            }
            let kdef = &self.world.data.kinds[&edef.kind];
            let mut m = BTreeMap::new();
            for (pname, raw_v) in ent_obj {
                let Some(pt) = kdef.properties.get(pname) else {
                    return Err(RestoreError::UnknownProperty {
                        entity: eid.clone(),
                        prop: pname.clone(),
                    });
                };
                if !ws.allows(&edef.kind, pname) {
                    return Err(RestoreError::ImmutablePropertyModified {
                        entity: eid.clone(),
                        prop: pname.clone(),
                    });
                }
                let val = parse_prop_value(pt, raw_v, eid, pname)?;
                if edef.initial_props.get(pname) == Some(&val) {
                    return Err(RestoreError::NonCanonicalProperty {
                        entity: eid.clone(),
                        prop: pname.clone(),
                        reason: "value equals the entity's initial value; omit it".to_owned(),
                    });
                }
                m.insert(pname.clone(), val);
            }
            out.insert(eid.clone(), m);
        }
        Ok(out)
    }
}

fn parse_prop_value(
    pt: &PropType,
    raw_v: &JsonVal,
    eid: &str,
    pname: &str,
) -> Result<Value, RestoreError> {
    let bad = |reason: String| RestoreError::InvalidPropertyValue {
        entity: eid.to_owned(),
        prop: pname.to_owned(),
        reason,
    };
    let val = match (pt, raw_v) {
        (PropType::Bool { .. }, JsonVal::Bool(b)) => Value::Bool(*b),
        (PropType::Int { .. }, JsonVal::Str(s)) => match parse_canonical_i64(s) {
            Ok(i) => Value::Int(i),
            Err(reason) => return Err(bad(reason)),
        },
        (PropType::Int { .. }, _) => {
            return Err(bad(
                "int snapshot value must be a canonical DecimalI64 string".to_owned(),
            ));
        }
        (PropType::Enum { .. } | PropType::Text { .. }, JsonVal::Str(s)) => Value::Text(s.clone()),
        _ => return Err(bad(format!("expected {}", pt.type_tag()))),
    };
    pt.validate_value(&val).map_err(bad)?;
    Ok(val)
}

fn parse_decimal_u64(raw: Option<&JsonVal>, field: &str) -> Result<u64, RestoreError> {
    let Some(v) = raw else {
        return Err(RestoreError::InvalidU64 {
            field: field.to_owned(),
            reason: "missing field".to_owned(),
        });
    };
    let Some(s) = v.as_str() else {
        return Err(RestoreError::InvalidU64 {
            field: field.to_owned(),
            reason: "must be a lossless decimal string".to_owned(),
        });
    };
    crate::rng::parse_canonical_u64(s).map_err(|reason| RestoreError::InvalidU64 {
        field: field.to_owned(),
        reason,
    })
}

#[cfg(test)]
mod eq_writer_tests {
    use super::EqWriter;
    use std::io::Write;

    fn feed(expected: &[u8], chunks: &[&[u8]]) -> (EqWriter<'static>, Vec<bool>) {
        // Leak the expected bytes so the writer can be returned; test-only.
        let expected: &'static [u8] = Box::leak(expected.to_vec().into_boxed_slice());
        let mut w = EqWriter::new(expected);
        let ok = chunks.iter().map(|c| w.write_all(c).is_ok()).collect();
        (w, ok)
    }

    #[test]
    fn exact_match_in_any_chunking_is_complete() {
        let (w, ok) = feed(b"abcdef", &[b"abc", b"", b"d", b"ef"]);
        assert!(ok.iter().all(|x| *x));
        assert!(w.is_complete_match());
        let bytes: Vec<&[u8]> = b"abcdef".chunks(1).collect();
        let (w, _) = feed(b"abcdef", &bytes);
        assert!(w.is_complete_match());
    }

    #[test]
    fn empty_writes_never_advance_or_fail() {
        let mut w = EqWriter::new(b"x");
        assert_eq!(w.write(b"").unwrap(), 0);
        assert_eq!(w.pos, 0);
        assert!(!w.mismatch);
        assert!(!w.is_complete_match(), "nothing consumed yet");
        let mut e = EqWriter::new(b"");
        assert_eq!(e.write(b"").unwrap(), 0);
        assert!(e.is_complete_match(), "empty equals empty");
    }

    #[test]
    fn a_differing_byte_stops_at_once_and_is_not_a_match() {
        let (w, ok) = feed(b"abcdef", &[b"abX", b"def"]);
        assert_eq!(ok, vec![false, false]);
        assert!(w.mismatch && !w.is_complete_match());
    }

    #[test]
    fn mismatch_mid_stream_after_good_chunks() {
        let (w, ok) = feed(b"abcdef", &[b"abc", b"dXf"]);
        assert_eq!(ok, vec![true, false]);
        assert_eq!(w.pos, 3, "the failed chunk consumed nothing");
        assert!(w.mismatch);
    }

    #[test]
    fn input_longer_than_the_rendering_is_not_complete() {
        // The rendering is a strict prefix of the input: every write matches, EOF check fails.
        let (w, ok) = feed(b"abcdef", &[b"abc"]);
        assert!(ok[0]);
        assert!(!w.mismatch);
        assert!(!w.is_complete_match());
    }

    #[test]
    fn rendering_longer_than_the_input_overruns() {
        let (w, ok) = feed(b"abc", &[b"abc", b"d"]);
        assert_eq!(ok, vec![true, false]);
        assert!(w.mismatch);
        let (w, _) = feed(b"abc", &[b"abcd"]);
        assert!(w.mismatch, "one chunk crossing the end");
    }

    #[test]
    fn trailing_whitespace_in_the_input_is_caught_by_the_length_check() {
        let (w, ok) = feed(b"{}\n", &[b"{}"]);
        assert!(ok[0] && !w.mismatch);
        assert!(!w.is_complete_match());
    }

    #[test]
    fn a_failed_write_does_not_consume_and_flush_is_a_no_op() {
        let mut w = EqWriter::new(b"ab");
        assert!(w.write(b"zz").is_err());
        assert_eq!(w.pos, 0);
        assert!(w.flush().is_ok());
    }
}
