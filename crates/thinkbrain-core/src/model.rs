//! Opaque compiled world model and typed declarative ASTs for ADR-002.

use crate::profile::ProfileMismatch;
use crate::rng::DecimalI64;
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

/// RETIRED: `thinkbrain-core-exp-0`. No compiler accepts it any more (it is refused as an
/// unsupported schema version). The constant remains only so the authoring layer, which still names
/// it, keeps compiling until it emits [`EXPERIMENTAL_SCHEMA_VERSION_1`] directly.
pub const EXPERIMENTAL_SCHEMA_VERSION: &str = "thinkbrain-core-exp-0";

/// The one Core schema: `thinkbrain-core-exp-1` (named effect `blocks`, the `call` / `first_match`
/// effects and `emit.select` with bounded integer expressions).
pub const EXPERIMENTAL_SCHEMA_VERSION_1: &str = "thinkbrain-core-exp-1";

/// Default `max_effect_depth`.
pub const DEFAULT_MAX_EFFECT_DEPTH: usize = 8;

/// Maximum UTF-8 byte length permitted for a declarative `MediaCue`'s accessible `alt_text`.
pub const MAX_CUE_ALT_TEXT_BYTES: usize = 512;

/// Bounds enforced during compilation, execution, observation, and snapshot restoration.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Limits {
    pub max_source_bytes: usize,
    pub max_json_depth: usize,
    pub max_json_nodes: usize,
    pub max_kinds: usize,
    pub max_props_per_kind: usize,
    pub max_entities: usize,
    pub max_relations: usize,
    pub max_mutable_edges: usize,
    pub max_actions: usize,
    pub max_triggers: usize,
    pub max_views: usize,
    pub max_endings: usize,
    /// Admission limit on named effect blocks (exp-1 worlds only; does not affect identity).
    pub max_blocks: usize,
    /// Effect-container nesting bound (`call`, `first_match`, `choose_weighted`). Part of the
    /// execution-profile identity. Default [`DEFAULT_MAX_EFFECT_DEPTH`].
    pub max_effect_depth: usize,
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
    pub max_snapshot_bytes: usize,
    pub max_snapshot_nodes: usize,
}

impl Default for Limits {
    /// Proposed expanded development admission. Runtime and snapshot budgets remain conservative.
    /// Hosts may explicitly select tighter admission; this is not a qualified Reader tier.
    fn default() -> Self {
        Self::expanded()
    }
}

/// Machine-readable diagnostic codes emitted during strict compilation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DiagnosticCode {
    InvalidJson,
    UnsupportedSchemaVersion,
    InvalidSchema,
    InvalidIdentifier,
    DuplicateIdentifier,
    UnknownReference,
    TypeMismatch,
    InvalidBoundPolicy,
    OutOfBounds,
    CircularPredicate,
    CircularScope,
    CircularBlock,
    InvalidTemplate,
    ImmutableMutation,
    CardinalityViolation,
    LimitExceeded,
}

/// Structured compilation diagnostic.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CompileDiagnostic {
    pub code: DiagnosticCode,
    pub path: String,
    pub message: String,
}

/// Error returned when a world fails compilation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CompileError {
    pub diagnostics: Vec<CompileDiagnostic>,
}

impl fmt::Display for CompileError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "world compilation failed with {} diagnostic(s)",
            self.diagnostics.len()
        )
    }
}

impl std::error::Error for CompileError {}

/// Closed set of declarative presentation channels permitted in `MediaCue`.
///
/// Explicitly excludes arbitrary URLs, scripts, HTML, or host commands.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MediaChannel {
    Sfx,
    Ambience,
    Music,
    Voice,
    Image,
}

impl MediaChannel {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Sfx => "sfx",
            Self::Ambience => "ambience",
            Self::Music => "music",
            Self::Voice => "voice",
            Self::Image => "image",
        }
    }
}

/// Overflow/underflow handling for bounded `int` properties.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BoundPolicy {
    Clamp,
    Reject,
}

/// Relation cardinality constraint.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Cardinality {
    OneToOne,
    ManyToOne,
    ManyToMany,
}

/// Typed property value.
///
/// External JSON serialization is explicitly tagged (`{"type":"bool"|"int"|"text","value":...}`)
/// and encodes signed `i64` as a lossless canonical decimal string (`DecimalI64`) so external
/// DTOs and WASM/JS boundaries never confuse `Int` with `Text` or lose precision beyond `±(2^53 - 1)`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Value {
    Bool(bool),
    Int(i64),
    Text(String),
}

#[derive(Serialize, Deserialize)]
#[serde(tag = "type", content = "value", rename_all = "snake_case")]
enum ValueWire {
    Bool(bool),
    Int(DecimalI64),
    Text(String),
}

impl Serialize for Value {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let wire = match self {
            Self::Bool(b) => ValueWire::Bool(*b),
            Self::Int(i) => ValueWire::Int(DecimalI64(*i)),
            Self::Text(s) => ValueWire::Text(s.clone()),
        };
        wire.serialize(serializer)
    }
}

impl<'de> Deserialize<'de> for Value {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        match ValueWire::deserialize(deserializer)? {
            ValueWire::Bool(b) => Ok(Self::Bool(b)),
            ValueWire::Int(d) => Ok(Self::Int(d.0)),
            ValueWire::Text(s) => Ok(Self::Text(s)),
        }
    }
}

impl Value {
    pub fn as_bool(&self) -> Option<bool> {
        match self {
            Self::Bool(b) => Some(*b),
            _ => None,
        }
    }

    pub fn as_i64(&self) -> Option<i64> {
        match self {
            Self::Int(i) => Some(*i),
            _ => None,
        }
    }

    pub fn as_str(&self) -> Option<&str> {
        match self {
            Self::Text(s) => Some(s.as_str()),
            _ => None,
        }
    }

    pub fn display_text(&self) -> String {
        match self {
            Self::Bool(b) => b.to_string(),
            Self::Int(i) => i.to_string(),
            Self::Text(s) => s.clone(),
        }
    }
}

/// Declared property type & invariants.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub(crate) enum PropType {
    Bool {
        default: bool,
    },
    Int {
        default: i64,
        min: Option<i64>,
        max: Option<i64>,
        overflow_policy: BoundPolicy,
        underflow_policy: BoundPolicy,
        overflow_text: Option<String>,
        underflow_text: Option<String>,
    },
    Enum {
        values: Vec<String>,
        default: String,
    },
    Text {
        max_bytes: usize,
        default: String,
    },
}

impl PropType {
    pub(crate) fn default_value(&self) -> Value {
        match self {
            Self::Bool { default } => Value::Bool(*default),
            Self::Int { default, .. } => Value::Int(*default),
            Self::Enum { default, .. } => Value::Text(default.clone()),
            Self::Text { default, .. } => Value::Text(default.clone()),
        }
    }

    pub(crate) fn type_tag(&self) -> &'static str {
        match self {
            Self::Bool { .. } => "bool",
            Self::Int { .. } => "int",
            Self::Enum { .. } => "enum",
            Self::Text { .. } => "text",
        }
    }

    pub(crate) fn compatible_for_copy(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Bool { .. }, Self::Bool { .. }) => true,
            (Self::Int { .. }, Self::Int { .. }) => true,
            (Self::Text { .. }, Self::Text { .. }) => true,
            (Self::Enum { values: a, .. }, Self::Enum { values: b, .. }) => a == b,
            _ => false,
        }
    }

    /// Narrow the literal-validation bounds to the intersection with `other`, so that a literal
    /// accepted for a reference that may resolve to any of several kinds is valid for every one of
    /// them, independent of the order the kinds are visited. Other fields keep `self`'s values
    /// (they are not used to validate literals). Both must already be `compatible_for_copy`.
    pub(crate) fn narrow_bounds(&mut self, other: &Self) {
        match (self, other) {
            (
                Self::Int { min, max, .. },
                Self::Int {
                    min: omin,
                    max: omax,
                    ..
                },
            ) => {
                *min = match (*min, *omin) {
                    (Some(a), Some(b)) => Some(a.max(b)),
                    (a, b) => a.or(b),
                };
                *max = match (*max, *omax) {
                    (Some(a), Some(b)) => Some(a.min(b)),
                    (a, b) => a.or(b),
                };
            }
            (
                Self::Text { max_bytes, .. },
                Self::Text {
                    max_bytes: omax, ..
                },
            ) => *max_bytes = (*max_bytes).min(*omax),
            _ => {}
        }
    }

    pub(crate) fn validate_value(&self, val: &Value) -> Result<(), String> {
        match (self, val) {
            (Self::Bool { .. }, Value::Bool(_)) => Ok(()),
            (Self::Int { min, max, .. }, Value::Int(i)) => {
                if let Some(lo) = min
                    && *i < *lo
                {
                    return Err(format!("int value {i} below min {lo}"));
                }
                if let Some(hi) = max
                    && *i > *hi
                {
                    return Err(format!("int value {i} above max {hi}"));
                }
                Ok(())
            }
            (Self::Enum { values, .. }, Value::Text(s)) => {
                if values.iter().any(|v| v == s) {
                    Ok(())
                } else {
                    Err(format!("invalid enum variant {s:?}"))
                }
            }
            (Self::Text { max_bytes, .. }, Value::Text(s)) => {
                if s.len() <= *max_bytes {
                    Ok(())
                } else {
                    Err(format!(
                        "text byte length {} exceeds max_bytes {max_bytes}",
                        s.len()
                    ))
                }
            }
            _ => Err(format!(
                "value does not match declared type {}",
                self.type_tag()
            )),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub(crate) struct KindDef {
    pub(crate) name: String,
    pub(crate) properties: BTreeMap<String, PropType>,
    /// Each property's default as a `Value`, built once at compile time so a read never has to
    /// rebuild it. Derived from `properties`, so it is not serialized and not part of the digest.
    #[serde(skip)]
    pub(crate) default_values: BTreeMap<String, Value>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub(crate) struct RelDef {
    pub(crate) name: String,
    pub(crate) from_kinds: BTreeSet<String>,
    pub(crate) to_kinds: BTreeSet<String>,
    pub(crate) cardinality: Cardinality,
    pub(crate) symmetric: bool,
    pub(crate) mutable: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub(crate) struct EntityDef {
    pub(crate) id: String,
    pub(crate) kind: String,
    /// Only the properties whose initial value differs from the kind's default. An omitted
    /// property and one written equal to its default are the same world, so they share one
    /// digest. Read initial values through [`CompiledWorld::initial_prop`].
    pub(crate) prop_overrides: BTreeMap<String, Value>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub(crate) struct RelEdge {
    pub(crate) rel: String,
    pub(crate) from: String,
    pub(crate) to: String,
}

/// Bounded entity reference (literal, `$param`, or strictly 1-hop `rel_target`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub(crate) enum EntityRefExpr {
    Literal(String),
    Param(String),
    RelTarget {
        rel: String,
        of: Box<DirectEntityRef>,
    },
}

/// Depth-0 entity reference (no chaining inside `rel_target`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub(crate) enum DirectEntityRef {
    Literal(String),
    Param(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum CmpOp {
    Lt,
    Lte,
    Gt,
    Gte,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum ArithMode {
    Add,
    Sub,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum RelOccupancyAnchor {
    From(EntityRefExpr),
    To(EntityRefExpr),
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub(crate) enum ParamScope {
    RelTo { rel: String, target: EntityRefExpr },
    RelFrom { rel: String, source: EntityRefExpr },
    PropEq { prop: String, value: Value },
    And(Vec<ParamScope>),
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub(crate) enum PredExpr {
    True,
    False,
    And(Vec<PredExpr>),
    Or(Vec<PredExpr>),
    Not(Box<PredExpr>),
    EntityNeq {
        a: EntityRefExpr,
        b: EntityRefExpr,
    },
    EntityLt {
        a: EntityRefExpr,
        b: EntityRefExpr,
    },
    PropEq {
        entity: EntityRefExpr,
        prop: String,
        value: Value,
    },
    PropCmp {
        entity: EntityRefExpr,
        prop: String,
        op: CmpOp,
        value: i64,
    },
    PropEqProp {
        a_entity: EntityRefExpr,
        a_prop: String,
        b_entity: EntityRefExpr,
        b_prop: String,
    },
    PropCmpProp {
        a_entity: EntityRefExpr,
        a_prop: String,
        op: CmpOp,
        b_entity: EntityRefExpr,
        b_prop: String,
    },
    RelHas {
        rel: String,
        from: EntityRefExpr,
        to: EntityRefExpr,
    },
    RelHasAny {
        rel: String,
        anchor: RelOccupancyAnchor,
    },
    SameRelTarget {
        rel_a: String,
        a: EntityRefExpr,
        rel_b: String,
        b: EntityRefExpr,
    },
    CallPred {
        name: String,
        args: BTreeMap<String, EntityRefExpr>,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub(crate) struct PredDef {
    pub(crate) name: String,
    pub(crate) params: BTreeMap<String, String>,
    pub(crate) expr: PredExpr,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub(crate) enum TemplatePart {
    Literal(String),
    Slot { entity: EntityRefExpr, prop: String },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub(crate) struct Template {
    pub(crate) parts: Vec<TemplatePart>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub(crate) struct TextVariant {
    pub(crate) when: PredExpr,
    pub(crate) template: Template,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub(crate) struct TextSpec {
    pub(crate) variants: Vec<TextVariant>,
    pub(crate) fallback: Template,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub(crate) struct WeightedOption {
    pub(crate) weight: u32,
    pub(crate) effects: Vec<Effect>,
}

/// Bounded integer expression (exp-1). One pure typed evaluator; `Int` is the only type for now.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub(crate) enum Expr {
    Int(i64),
    Prop { entity: EntityRefExpr, prop: String },
    Sub(Box<Expr>, Box<Expr>),
    Rem(Box<Expr>, Box<Expr>),
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub(crate) struct FirstMatchArm {
    pub(crate) when: PredExpr,
    pub(crate) effects: Vec<Effect>,
}

/// Named, parameterised, acyclic effect block (exp-1).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub(crate) struct BlockDef {
    pub(crate) name: String,
    pub(crate) params: BTreeMap<String, String>,
    pub(crate) effects: Vec<Effect>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub(crate) enum Effect {
    /// exp-1: run a named block inline in the same provisional transaction.
    Call {
        block: String,
        args: BTreeMap<String, EntityRefExpr>,
    },
    /// exp-1: ordered conditional group. At most one arm runs; an absent `else` is a no-op.
    FirstMatch {
        arms: Vec<FirstMatchArm>,
        otherwise: Vec<Effect>,
    },
    /// exp-1: emit exactly one of `texts`, chosen by a zero-based integer expression.
    EmitSelect {
        index: Expr,
        texts: Vec<Template>,
    },
    SetProp {
        entity: EntityRefExpr,
        prop: String,
        value: Value,
    },
    CopyProp {
        from_entity: EntityRefExpr,
        from_prop: String,
        to_entity: EntityRefExpr,
        to_prop: String,
    },
    AdjustInt {
        entity: EntityRefExpr,
        prop: String,
        delta: i64,
    },
    AdjustIntByProp {
        entity: EntityRefExpr,
        prop: String,
        mode: ArithMode,
        by_entity: EntityRefExpr,
        by_prop: String,
    },
    SetRel {
        rel: String,
        from: EntityRefExpr,
        to: EntityRefExpr,
    },
    ClearRel {
        rel: String,
        from: EntityRefExpr,
        to: Option<EntityRefExpr>,
    },
    RollInt {
        entity: EntityRefExpr,
        prop: String,
        min: i64,
        max: i64,
    },
    ChooseWeighted {
        options: Vec<WeightedOption>,
    },
    Emit {
        text: TextSpec,
    },
    EmitCue {
        asset_id: String,
        channel: MediaChannel,
        alt_text: Template,
    },
    Reject {
        code: String,
        text: TextSpec,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub(crate) struct ActionRule {
    pub(crate) when: Option<PredExpr>,
    pub(crate) effects: Vec<Effect>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub(crate) struct ActionDef {
    pub(crate) id: String,
    pub(crate) category: String,
    pub(crate) label: Template,
    pub(crate) params: BTreeMap<String, String>,
    pub(crate) param_scopes: BTreeMap<String, ParamScope>,
    pub(crate) param_eval_order: Vec<String>,
    pub(crate) allow_when: PredExpr,
    pub(crate) discover_when: PredExpr,
    pub(crate) rules: Vec<ActionRule>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub(crate) struct TriggerDef {
    pub(crate) id: String,
    pub(crate) when: PredExpr,
    pub(crate) effects: Vec<Effect>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub(crate) struct PropertyEntryDef {
    pub(crate) entity: EntityRefExpr,
    pub(crate) prop: String,
    pub(crate) label: String,
    pub(crate) visible_when: Option<PredExpr>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub(crate) enum ViewSectionDef {
    Text {
        title: Option<String>,
        text: TextSpec,
    },
    EntityList {
        title: String,
        entity_kind: String,
        filter: PredExpr,
        label: Template,
    },
    PropertyList {
        title: String,
        entries: Vec<PropertyEntryDef>,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub(crate) struct ViewDef {
    pub(crate) id: String,
    pub(crate) title: String,
    pub(crate) sections: Vec<ViewSectionDef>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub(crate) struct EndingDef {
    pub(crate) id: String,
    pub(crate) when: PredExpr,
    pub(crate) text: TextSpec,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub(crate) struct WorldData {
    pub(crate) schema_version: String,
    pub(crate) world_id: String,
    pub(crate) kinds: BTreeMap<String, KindDef>,
    pub(crate) relations: BTreeMap<String, RelDef>,
    pub(crate) entities: BTreeMap<String, EntityDef>,
    pub(crate) initial_mutable_edges: Vec<RelEdge>,
    pub(crate) immutable_edges: Vec<RelEdge>,
    pub(crate) predicates: BTreeMap<String, PredDef>,
    pub(crate) blocks: BTreeMap<String, BlockDef>,
    pub(crate) actions: Vec<ActionDef>,
    pub(crate) triggers: Vec<TriggerDef>,
    pub(crate) views: Vec<ViewDef>,
    pub(crate) endings: Vec<EndingDef>,
}

/// Opaque, compiler-validated world definition.
///
/// Fields are private so callers cannot bypass validation or forge invalid schemas.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CompiledWorld {
    pub(crate) digest: String,
    pub(crate) data: WorldData,
    pub(crate) limits: Limits,
    /// Compiler-derived conservative write-set. `Some` only under sparse persistence. Derived
    /// from `data` alone, never serialised, never read from any input.
    pub(crate) writable: WriteSet,
}

/// `(kind, property)` pairs any action rule or trigger could ever write (conservative superset).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub(crate) struct WriteSet {
    pub(crate) by_kind: BTreeMap<String, BTreeSet<String>>,
}

impl WriteSet {
    pub(crate) fn allows(&self, kind: &str, prop: &str) -> bool {
        self.by_kind.get(kind).is_some_and(|s| s.contains(prop))
    }

    pub(crate) fn kind_has_any(&self, kind: &str) -> bool {
        self.by_kind.get(kind).is_some_and(|s| !s.is_empty())
    }

    pub(crate) fn slot_count(&self) -> usize {
        self.by_kind.values().map(BTreeSet::len).sum()
    }
}

impl CompiledWorld {
    /// The initial value of `entity.prop`: the entity's own override if it has one, else the kind's
    /// default. `None` for an unknown entity or a property the entity's kind does not declare.
    pub(crate) fn initial_prop(&self, entity: &str, prop: &str) -> Option<&Value> {
        let edef = self.data.entities.get(entity)?;
        edef.prop_overrides.get(prop).or_else(|| {
            self.data
                .kinds
                .get(&edef.kind)
                .and_then(|k| k.default_values.get(prop))
        })
    }

    /// Number of `(kind, property)` slots the compiler proves writable.
    pub fn writable_slot_count(&self) -> usize {
        self.writable.slot_count()
    }

    /// Whether `(kind, property)` is a writable slot, as proved by the compiler.
    pub fn is_writable_slot(&self, kind: &str, prop: &str) -> bool {
        self.writable.allows(kind, prop)
    }

    pub fn world_id(&self) -> &str {
        &self.data.world_id
    }

    pub fn schema_version(&self) -> &str {
        &self.data.schema_version
    }

    /// Canonical SHA-256 hex digest of the validated compiled representation.
    pub fn world_digest(&self) -> &str {
        &self.digest
    }

    pub fn limits(&self) -> &Limits {
        &self.limits
    }

    /// Execution-profile identity this world was compiled under (excludes admission-only limits).
    pub fn execution_profile_id(&self) -> String {
        self.limits.execution_profile_id()
    }

    /// Refuse, rather than substitute, if the world's execution profile is not `expected`.
    pub fn require_execution_profile(&self, expected: &str) -> Result<(), ProfileMismatch> {
        let found = self.execution_profile_id();
        if found == expected {
            Ok(())
        } else {
            Err(ProfileMismatch {
                expected: expected.to_owned(),
                found,
            })
        }
    }

    pub fn entity_count(&self) -> usize {
        self.data.entities.len()
    }

    pub fn kind_count(&self) -> usize {
        self.data.kinds.len()
    }

    pub fn relation_count(&self) -> usize {
        self.data.relations.len()
    }

    pub fn action_count(&self) -> usize {
        self.data.actions.len()
    }

    pub fn trigger_count(&self) -> usize {
        self.data.triggers.len()
    }

    pub fn view_count(&self) -> usize {
        self.data.views.len()
    }

    pub fn ending_count(&self) -> usize {
        self.data.endings.len()
    }

    pub(crate) fn action(&self, id: &str) -> Option<&ActionDef> {
        self.data.actions.iter().find(|a| a.id == id)
    }

    pub(crate) fn prop_def(&self, entity_id: &str, prop: &str) -> Option<&PropType> {
        let ent = self.data.entities.get(entity_id)?;
        let kind = self.data.kinds.get(&ent.kind)?;
        kind.properties.get(prop)
    }
}
