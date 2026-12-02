//! Typed AST, diagnostics, and hard resource limits for the R1a narrow `declarative-story-v2` subset.

use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// Supported `declarative-story-v2` schema version.
pub const STORY_SCHEMA_VERSION: i64 = 2;

/// Maximum accepted raw command text length (in Unicode scalar values).
pub const MAX_COMMAND_LENGTH: usize = 1_024;

/// Capabilities implemented in the narrow R1a experimental slice.
pub const R1A_SUPPORTED_CAPABILITIES: &[&str] = &[
    "declarative_story_json",
    "declarative_lexicon_v1",
    "declarative_living_world_v1",
    "declarative_quartermaster_v1",
    "declarative_looking_glass_v1",
];

/// Machine-readable validation error codes aligned with the reference corpus.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum DiagnosticCode {
    #[serde(rename = "INVALID_STORY_SCHEMA")]
    InvalidStorySchema,
    #[serde(rename = "UNSUPPORTED_SCHEMA")]
    UnsupportedSchema,
    #[serde(rename = "UNSUPPORTED_CAPABILITY")]
    UnsupportedCapability,
    #[serde(rename = "INVALID_ADVENTURE_ID")]
    InvalidAdventureId,
    #[serde(rename = "ADVENTURE_ID_MISMATCH")]
    AdventureIdMismatch,
    #[serde(rename = "DUPLICATE_ID")]
    DuplicateId,
    #[serde(rename = "BROKEN_STORY_REFERENCE")]
    BrokenStoryReference,
    #[serde(rename = "DUPLICATE_PLACEMENT")]
    DuplicatePlacement,
}

impl DiagnosticCode {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::InvalidStorySchema => "INVALID_STORY_SCHEMA",
            Self::UnsupportedSchema => "UNSUPPORTED_SCHEMA",
            Self::UnsupportedCapability => "UNSUPPORTED_CAPABILITY",
            Self::InvalidAdventureId => "INVALID_ADVENTURE_ID",
            Self::AdventureIdMismatch => "ADVENTURE_ID_MISMATCH",
            Self::DuplicateId => "DUPLICATE_ID",
            Self::BrokenStoryReference => "BROKEN_STORY_REFERENCE",
            Self::DuplicatePlacement => "DUPLICATE_PLACEMENT",
        }
    }
}

/// One structured validation diagnostic.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Diagnostic {
    pub code: DiagnosticCode,
    pub path: String,
    pub message: String,
}

/// Hard static and runtime resource limits.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Limits {
    pub max_bytes: usize,
    pub max_json_depth: usize,
    pub max_json_nodes: usize,
    pub max_rooms: usize,
    pub max_exits_per_room: usize,
    pub max_items: usize,
    pub max_flags: usize,
    pub max_resources: usize,
    pub max_verbs: usize,
    pub max_endings: usize,
    pub max_condition_depth: usize,
    pub max_condition_children: usize,
    pub max_conditions_per_rule: usize,
    pub max_effects_per_rule: usize,
    pub max_lines_per_rule: usize,
    pub max_line_length: usize,
    pub max_eval_steps_per_turn: usize,
    pub max_effect_steps_per_turn: usize,
    pub max_view_lines: usize,
    pub max_view_sections: usize,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            max_bytes: 4 * 1024 * 1024,
            max_json_depth: 24,
            max_json_nodes: 40_000,
            max_rooms: 256,
            max_exits_per_room: 16,
            max_items: 512,
            max_flags: 256,
            max_resources: 64,
            max_verbs: 64,
            max_endings: 32,
            max_condition_depth: 6,
            max_condition_children: 8,
            max_conditions_per_rule: 32,
            max_effects_per_rule: 16,
            max_lines_per_rule: 16,
            max_line_length: 500,
            max_eval_steps_per_turn: 2_048,
            max_effect_steps_per_turn: 128,
            max_view_lines: 128,
            max_view_sections: 16,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum FlagType {
    Bool,
    Int,
    Str,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum FlagValue {
    Bool(bool),
    Int(i64),
    Str(String),
}

impl FlagValue {
    pub fn matches_type(&self, ty: FlagType) -> bool {
        matches!(
            (self, ty),
            (Self::Bool(_), FlagType::Bool)
                | (Self::Int(_), FlagType::Int)
                | (Self::Str(_), FlagType::Str)
        )
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FlagSpec {
    pub name: String,
    pub flag_type: FlagType,
    pub default: FlagValue,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum BoundPolicy {
    Clamp,
    Reject,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResourceSpec {
    pub id: String,
    pub display_name: String,
    pub initial: i64,
    pub min_value: i64,
    pub max_value: i64,
    pub unit: Option<String>,
    pub overflow_policy: BoundPolicy,
    pub underflow_policy: BoundPolicy,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ExitState {
    Open,
    Locked,
    Hidden,
    Disabled,
}

impl ExitState {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Open => "open",
            Self::Locked => "locked",
            Self::Hidden => "hidden",
            Self::Disabled => "disabled",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExitSpec {
    pub id: String,
    pub to: String,
    pub initial_state: ExitState,
    pub when: Option<Condition>,
    pub blocked_text: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RoomSpec {
    pub id: String,
    pub name: String,
    pub description: String,
    pub exits: BTreeMap<String, ExitSpec>,
    pub initial_items: Vec<String>,
    pub targets: BTreeMap<String, String>,
    pub target_aliases: BTreeMap<String, String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ItemSpec {
    pub id: String,
    pub name: String,
    pub description: String,
    pub takeable: bool,
    pub aliases: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EndingSpec {
    pub id: String,
    pub title: String,
    pub category: String,
    pub lines: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CmpOp {
    Eq,
    Ne,
    Lt,
    Le,
    Gt,
    Ge,
}

impl CmpOp {
    pub fn eval(self, lhs: i64, rhs: i64) -> bool {
        match self {
            Self::Eq => lhs == rhs,
            Self::Ne => lhs != rhs,
            Self::Lt => lhs < rhs,
            Self::Le => lhs <= rhs,
            Self::Gt => lhs > rhs,
            Self::Ge => lhs >= rhs,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Condition {
    All(Vec<Condition>),
    Any(Vec<Condition>),
    Not(Box<Condition>),
    InRoom(String),
    VisitedRoom(String),
    HasItem(String),
    ItemInRoom {
        item: String,
        room: String,
    },
    ItemAbsent(String),
    FlagIs {
        flag: String,
        value: FlagValue,
    },
    FlagCmp {
        flag: String,
        cmp: CmpOp,
        value: i64,
    },
    TurnCmp {
        cmp: CmpOp,
        value: i64,
    },
    ResourceCmp {
        resource: String,
        cmp: CmpOp,
        value: i64,
    },
    ExitStateIs {
        room: String,
        exit: String,
        state: ExitState,
    },
    DirectIs {
        kind: String,
        id: String,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Effect {
    SetFlag {
        flag: String,
        value: FlagValue,
    },
    IncFlag {
        flag: String,
        delta: i64,
    },
    GiveItem(String),
    RemoveItem(String),
    PlaceItem {
        item: String,
        room: String,
    },
    MovePlayer {
        room: String,
        describe: bool,
    },
    Say(Vec<String>),
    EndGame {
        ending_id: Option<String>,
    },
    SetExitState {
        room: String,
        exit: String,
        state: ExitState,
    },
    ModifyResource {
        resource: String,
        delta: i64,
        overflow: Option<BoundPolicy>,
        underflow: Option<BoundPolicy>,
    },
    SetResource {
        resource: String,
        value: i64,
    },
    Transaction {
        requires: Vec<Condition>,
        effects: Vec<Effect>,
        success_lines: Vec<String>,
        failure_lines: Vec<String>,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VerbPattern {
    pub arity: u8,
    pub direct_kinds: Vec<String>,
    pub direct_topics: BTreeMap<String, String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VerbRule {
    pub when: Option<Condition>,
    pub effects: Vec<Effect>,
    pub lines: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VerbSpec {
    pub id: String,
    pub aliases: Vec<String>,
    pub patterns: Vec<VerbPattern>,
    pub rules: Vec<VerbRule>,
    pub help_syntax: Option<String>,
    pub default_lines: Vec<String>,
}

/// Validated, immutable compiled story for R1a execution.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoryV2 {
    pub adventure_id: String,
    pub capabilities: BTreeSet<String>,
    pub start_room: String,
    pub opening_lines: Vec<String>,
    pub ended_lines: Vec<String>,
    pub initial_inventory: Vec<String>,
    pub flags: BTreeMap<String, FlagSpec>,
    pub resources: BTreeMap<String, ResourceSpec>,
    pub items: BTreeMap<String, ItemSpec>,
    pub rooms: BTreeMap<String, RoomSpec>,
    pub endings: BTreeMap<String, EndingSpec>,
    pub verbs: BTreeMap<String, VerbSpec>,
}

/// Structured validation result returned by [`crate::compiler::validate_story_bytes`].
#[derive(Debug, Clone)]
pub struct ValidationReport {
    pub valid: bool,
    pub story: Option<StoryV2>,
    pub errors: Vec<Diagnostic>,
}
