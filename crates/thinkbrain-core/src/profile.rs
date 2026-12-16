//! Execution-profile identity and the split between execution budgets and admission limits (ADR-003 D1-D3).
//!
//! `Limits` stays one flat struct so existing callers are unaffected. This module names the
//! three roles its fields play:
//!
//! * [`ExecutionBudgets`]: bounds that decide transactional *outcomes* (a step may succeed under a
//!   larger budget and fail with `BudgetExceeded` under a smaller one).
//! * [`PersistenceParameters`]: bounds that decide whether a saved snapshot can be parsed back.
//! * [`AdmissionLimits`]: bounds on what a host will *load*. They never change what a loaded world does.
//!
//! The first two together form an [`ExecutionProfile`], whose [`ExecutionProfile::id`] is the
//! execution-profile identity. `AdmissionLimits` are deliberately excluded from it.
//!
//! This is experimental and not a frozen format. There is exactly one profile identity: sparse
//! persistence (`thinkbrain-snapshot-exp-2`) over `thinkbrain-core-exp-1` worlds.

use crate::model::{DEFAULT_MAX_EFFECT_DEPTH, Limits};
use sha2::{Digest, Sha256};

/// Domain-separation prefix hashed ahead of the canonical profile bytes. Changing the canonical
/// form or the field set requires a new prefix version.
pub const EXECUTION_PROFILE_ID_PREFIX: &str =
    "thinkbrain/execution-profile/exp-2-sparse-persistence\n";

/// Snapshot wire-format number carried in the profile identity as `snapshot_format`, so the field
/// names the format (`thinkbrain-snapshot-exp-2`) rather than a flag.
pub const SNAPSHOT_FORMAT_NUMBER: u64 = 2;

/// Fixed JSON nesting bound for snapshot parsing. A valid sparse snapshot is at most four levels
/// deep (`rels.<name>[i][0]`), so this is a hostile-input bound, not a tunable. It is a constant
/// and not a world admission limit, so a world's AST depth can never change which saves restore.
pub const SNAPSHOT_MAX_JSON_DEPTH: usize = 8;
const _: () = assert!(SNAPSHOT_MAX_JSON_DEPTH >= 4);

/// `max_source_bytes` of the explicitly selectable, **experimental workshop** admission profile.
/// Not a qualified Reader profile (ADR-003: 700,000 nodes exceeds the 256 MiB review threshold).
pub const WORKSHOP_EXPERIMENTAL_MAX_SOURCE_BYTES: usize = 10 * 1024 * 1024;
/// `max_json_nodes` of the experimental workshop admission profile. See above.
pub const WORKSHOP_EXPERIMENTAL_MAX_JSON_NODES: usize = 700_000;

/// `max_source_bytes` of the explicitly selectable `workshop-large` admission profile.
pub const WORKSHOP_LARGE_MAX_SOURCE_BYTES: usize = 2 * 1024 * 1024;
/// `max_json_nodes` of `workshop-large`: 150,000 nodes x ~744 B/node worst measured (ADR-003 4.3) is ~106 MiB,
/// inside the 128 MiB additional-peak target. Not yet qualified on a reference device.
pub const WORKSHOP_LARGE_MAX_JSON_NODES: usize = 150_000;
/// Structural caps of `workshop-large` (about 2x the largest measured adventure world; props per kind 64 (Secret needs 38)).
pub const WORKSHOP_LARGE_MAX_ACTIONS: usize = 512;
pub const WORKSHOP_LARGE_MAX_BLOCKS: usize = 128;
pub const WORKSHOP_LARGE_MAX_ENTITIES: usize = 512;
pub const WORKSHOP_LARGE_MAX_PROPS_PER_KIND: usize = 64;

/// Budgets that can change the outcome of a step or observation (ADR-003 class 2).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ExecutionBudgets {
    pub max_mutable_edges: usize,
    pub max_predicate_depth: usize,
    pub max_predicate_evals_step: usize,
    pub max_effect_steps: usize,
    pub max_rng_samples_step: usize,
    pub max_media_cues_step: usize,
    pub max_narrative_bytes: usize,
    pub max_predicate_evals_observe: usize,
    pub max_candidates_per_action: usize,
    pub max_affordances_total: usize,
    pub max_observe_bytes: usize,
    pub max_effect_depth: usize,
}

/// Parameters that decide whether a snapshot can be exported and restored. The snapshot JSON
/// nesting bound is the constant [`SNAPSHOT_MAX_JSON_DEPTH`], not a parameter.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PersistenceParameters {
    pub max_snapshot_bytes: usize,
    pub max_snapshot_nodes: usize,
}

/// Everything the execution-profile identity covers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ExecutionProfile {
    pub budgets: ExecutionBudgets,
    pub persistence: PersistenceParameters,
}

/// What a host is willing to load (ADR-003 class 3). Never part of the execution-profile identity.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AdmissionLimits {
    /// Bounds the nesting of a world or authoring document being loaded. It does not bound
    /// snapshots (see [`SNAPSHOT_MAX_JSON_DEPTH`]) and is not part of the profile identity.
    pub max_json_depth: usize,
    pub max_source_bytes: usize,
    pub max_json_nodes: usize,
    pub max_kinds: usize,
    pub max_props_per_kind: usize,
    pub max_entities: usize,
    pub max_relations: usize,
    pub max_actions: usize,
    pub max_triggers: usize,
    pub max_views: usize,
    pub max_endings: usize,
    pub max_blocks: usize,
}

impl ExecutionBudgets {
    /// The pinned conservative budgets. These are unchanged from before ADR-003.
    pub const fn conservative() -> Self {
        Self {
            max_mutable_edges: 2_048,
            max_predicate_depth: 32,
            max_predicate_evals_step: 2_000,
            max_effect_steps: 256,
            max_rng_samples_step: 64,
            max_media_cues_step: 16,
            max_narrative_bytes: 16 * 1024,
            max_predicate_evals_observe: 4_000,
            max_candidates_per_action: 256,
            max_affordances_total: 64,
            max_observe_bytes: 32 * 1024,
            max_effect_depth: DEFAULT_MAX_EFFECT_DEPTH,
        }
    }
}

impl PersistenceParameters {
    pub const fn conservative() -> Self {
        Self {
            max_snapshot_bytes: 2 * 1024 * 1024,
            max_snapshot_nodes: 131_072,
        }
    }
}

impl ExecutionProfile {
    pub const fn conservative() -> Self {
        Self {
            budgets: ExecutionBudgets::conservative(),
            persistence: PersistenceParameters::conservative(),
        }
    }

    /// Every covered field as `(name, value)`, sorted by name (byte order).
    ///
    /// Values are widened to `u64` so the result is independent of the platform's `usize`.
    fn fields(&self) -> Vec<(&'static str, u64)> {
        let b = &self.budgets;
        let p = &self.persistence;
        let mut v = vec![
            ("max_affordances_total", widen(b.max_affordances_total)),
            (
                "max_candidates_per_action",
                widen(b.max_candidates_per_action),
            ),
            ("max_effect_steps", widen(b.max_effect_steps)),
            ("max_effect_depth", widen(b.max_effect_depth)),
            ("max_media_cues_step", widen(b.max_media_cues_step)),
            ("max_mutable_edges", widen(b.max_mutable_edges)),
            ("max_narrative_bytes", widen(b.max_narrative_bytes)),
            ("max_observe_bytes", widen(b.max_observe_bytes)),
            ("max_predicate_depth", widen(b.max_predicate_depth)),
            (
                "max_predicate_evals_observe",
                widen(b.max_predicate_evals_observe),
            ),
            (
                "max_predicate_evals_step",
                widen(b.max_predicate_evals_step),
            ),
            ("max_rng_samples_step", widen(b.max_rng_samples_step)),
            ("max_snapshot_bytes", widen(p.max_snapshot_bytes)),
            ("max_snapshot_nodes", widen(p.max_snapshot_nodes)),
            ("snapshot_format", SNAPSHOT_FORMAT_NUMBER),
        ];
        v.sort_by(|a, c| a.0.cmp(c.0));
        v
    }

    /// Canonical bytes: one JSON object, keys sorted, every value a bare unsigned decimal integer,
    /// no whitespace. Built by hand so no serializer or `usize` width can influence it.
    pub fn canonical_bytes(&self) -> Vec<u8> {
        let mut out = String::from("{");
        for (i, (name, value)) in self.fields().into_iter().enumerate() {
            if i > 0 {
                out.push(',');
            }
            out.push('"');
            out.push_str(name);
            out.push_str("\":");
            out.push_str(&value.to_string());
        }
        out.push('}');
        out.into_bytes()
    }

    /// Execution-profile identity: lowercase hex SHA-256 over
    /// [`EXECUTION_PROFILE_ID_PREFIX`] followed by [`Self::canonical_bytes`].
    pub fn id(&self) -> String {
        let mut h = Sha256::new();
        h.update(EXECUTION_PROFILE_ID_PREFIX.as_bytes());
        h.update(self.canonical_bytes());
        lower_hex(&h.finalize())
    }
}

impl AdmissionLimits {
    /// Conservative admission limits: the trust boundary for hostile input. Unchanged from before ADR-003.
    pub const fn conservative() -> Self {
        Self {
            max_json_depth: 32,
            max_source_bytes: 256 * 1024,
            max_json_nodes: 20_000,
            max_kinds: 32,
            max_props_per_kind: 32,
            max_entities: 256,
            max_relations: 64,
            max_actions: 64,
            max_triggers: 64,
            max_views: 32,
            max_endings: 32,
            max_blocks: 64,
        }
    }

    /// **Experimental workshop admission**: 10 MiB / 700,000 JSON nodes with the structural caps
    /// unchanged. For creator experiments only. It is not a qualified Reader profile and must not
    /// be a default. Execution budgets are untouched by this choice.
    pub const fn workshop_experimental() -> Self {
        Self {
            max_source_bytes: WORKSHOP_EXPERIMENTAL_MAX_SOURCE_BYTES,
            max_json_nodes: WORKSHOP_EXPERIMENTAL_MAX_JSON_NODES,
            ..Self::conservative()
        }
    }

    /// **Large-world workshop admission** (proposal UNABRIDGED-009): 2 MiB / 150,000 JSON nodes with
    /// raised action, block and entity caps for large adventure worlds. Not a default and not yet a
    /// qualified Reader profile. Execution budgets are untouched by this choice.
    pub const fn workshop_large() -> Self {
        Self {
            max_source_bytes: WORKSHOP_LARGE_MAX_SOURCE_BYTES,
            max_json_nodes: WORKSHOP_LARGE_MAX_JSON_NODES,
            max_actions: WORKSHOP_LARGE_MAX_ACTIONS,
            max_blocks: WORKSHOP_LARGE_MAX_BLOCKS,
            max_entities: WORKSHOP_LARGE_MAX_ENTITIES,
            max_props_per_kind: WORKSHOP_LARGE_MAX_PROPS_PER_KIND,
            ..Self::conservative()
        }
    }
}

impl Limits {
    /// Compose limits from an execution profile and an admission policy.
    pub const fn from_parts(profile: ExecutionProfile, admission: AdmissionLimits) -> Self {
        let b = profile.budgets;
        let p = profile.persistence;
        Self {
            max_source_bytes: admission.max_source_bytes,
            max_json_depth: admission.max_json_depth,
            max_json_nodes: admission.max_json_nodes,
            max_kinds: admission.max_kinds,
            max_props_per_kind: admission.max_props_per_kind,
            max_entities: admission.max_entities,
            max_relations: admission.max_relations,
            max_mutable_edges: b.max_mutable_edges,
            max_actions: admission.max_actions,
            max_triggers: admission.max_triggers,
            max_views: admission.max_views,
            max_endings: admission.max_endings,
            max_blocks: admission.max_blocks,
            max_effect_depth: b.max_effect_depth,
            max_predicate_depth: b.max_predicate_depth,
            max_predicate_evals_step: b.max_predicate_evals_step,
            max_effect_steps: b.max_effect_steps,
            max_rng_samples_step: b.max_rng_samples_step,
            max_media_cues_step: b.max_media_cues_step,
            max_narrative_bytes: b.max_narrative_bytes,
            max_predicate_evals_observe: b.max_predicate_evals_observe,
            max_candidates_per_action: b.max_candidates_per_action,
            max_affordances_total: b.max_affordances_total,
            max_observe_bytes: b.max_observe_bytes,
            max_snapshot_bytes: p.max_snapshot_bytes,
            max_snapshot_nodes: p.max_snapshot_nodes,
        }
    }

    /// The conservative profile with conservative admission. Identical to `Limits::default()`.
    pub const fn conservative() -> Self {
        Self::from_parts(
            ExecutionProfile::conservative(),
            AdmissionLimits::conservative(),
        )
    }

    /// Conservative execution profile with **experimental workshop admission** (10 MiB / 700,000
    /// nodes). Same execution-profile identity as [`Limits::conservative`]; only what may be loaded differs.
    pub const fn workshop_experimental() -> Self {
        Self::from_parts(
            ExecutionProfile::conservative(),
            AdmissionLimits::workshop_experimental(),
        )
    }

    /// Conservative execution profile with **large-world workshop admission**. Same execution-profile
    /// identity as [`Limits::conservative`]; only what may be loaded differs.
    pub const fn workshop_large() -> Self {
        Self::from_parts(
            ExecutionProfile::conservative(),
            AdmissionLimits::workshop_large(),
        )
    }

    pub const fn execution_profile(&self) -> ExecutionProfile {
        ExecutionProfile {
            budgets: ExecutionBudgets {
                max_mutable_edges: self.max_mutable_edges,
                max_predicate_depth: self.max_predicate_depth,
                max_predicate_evals_step: self.max_predicate_evals_step,
                max_effect_steps: self.max_effect_steps,
                max_rng_samples_step: self.max_rng_samples_step,
                max_media_cues_step: self.max_media_cues_step,
                max_narrative_bytes: self.max_narrative_bytes,
                max_predicate_evals_observe: self.max_predicate_evals_observe,
                max_candidates_per_action: self.max_candidates_per_action,
                max_affordances_total: self.max_affordances_total,
                max_observe_bytes: self.max_observe_bytes,
                max_effect_depth: self.max_effect_depth,
            },
            persistence: PersistenceParameters {
                max_snapshot_bytes: self.max_snapshot_bytes,
                max_snapshot_nodes: self.max_snapshot_nodes,
            },
        }
    }

    pub const fn admission(&self) -> AdmissionLimits {
        AdmissionLimits {
            max_json_depth: self.max_json_depth,
            max_source_bytes: self.max_source_bytes,
            max_json_nodes: self.max_json_nodes,
            max_kinds: self.max_kinds,
            max_props_per_kind: self.max_props_per_kind,
            max_entities: self.max_entities,
            max_relations: self.max_relations,
            max_actions: self.max_actions,
            max_triggers: self.max_triggers,
            max_views: self.max_views,
            max_endings: self.max_endings,
            max_blocks: self.max_blocks,
        }
    }

    /// Execution-profile identity of these limits (admission-only fields do not contribute).
    pub fn execution_profile_id(&self) -> String {
        self.execution_profile().id()
    }
}

/// Widen to `u64`. `usize` is at most 64 bits on every supported target, so this never truncates.
fn widen(v: usize) -> u64 {
    u64::try_from(v).unwrap_or(u64::MAX)
}

fn lower_hex(bytes: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(bytes.len() * 2);
    for &b in bytes {
        out.push(HEX[(b >> 4) as usize] as char);
        out.push(HEX[(b & 0x0f) as usize] as char);
    }
    out
}

/// True if `s` is a well-formed profile id: exactly 64 lowercase hex digits.
pub fn is_well_formed_profile_id(s: &str) -> bool {
    s.len() == 64 && s.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

/// A world or snapshot was refused because its execution profile is not the one required.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProfileMismatch {
    pub expected: String,
    pub found: String,
}

impl std::fmt::Display for ProfileMismatch {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "execution profile mismatch: expected {}, found {}",
            self.expected, self.found
        )
    }
}

impl std::error::Error for ProfileMismatch {}
