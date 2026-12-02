//! Runtime state, typed actions, structured turn results, and pure observation DTOs.

use crate::model::{ExitState, FlagValue, StoryV2};
use crate::rng::DecimalU64;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

/// Typed player actions. Both text commands and structured UI intents converge here.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Action {
    Look,
    Move {
        direction: String,
    },
    Inspect {
        target: String,
    },
    Take {
        target: String,
    },
    Drop {
        target: String,
    },
    Inventory,
    Help,
    CustomVerb {
        raw: String,
        verb: String,
        target: Option<String>,
    },
}

/// Complete mutable per-run state (deterministic `BTreeMap`/`BTreeSet` ordering).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GameState {
    pub current_room: String,
    pub inventory: Vec<String>,
    pub room_items: BTreeMap<String, Vec<String>>,
    pub visited_rooms: BTreeSet<String>,
    pub flags: BTreeMap<String, FlagValue>,
    pub resources: BTreeMap<String, i64>,
    pub exit_states: BTreeMap<String, BTreeMap<String, ExitState>>,
    pub opening_shown: bool,
    pub turn: u64,
    pub ended: bool,
    pub ending_id: Option<String>,
    pub rng_seed: u64,
    pub rng_state: u64,
}

impl GameState {
    pub fn from_story(story: &StoryV2, seed: u64) -> Self {
        let mut room_items = BTreeMap::new();
        let mut exit_states = BTreeMap::new();
        for (rid, room) in &story.rooms {
            room_items.insert(rid.clone(), room.initial_items.clone());
            let mut ex_map = BTreeMap::new();
            for (eid, ex) in &room.exits {
                if ex.initial_state != ExitState::Open {
                    ex_map.insert(eid.clone(), ex.initial_state);
                }
            }
            if !ex_map.is_empty() {
                exit_states.insert(rid.clone(), ex_map);
            }
        }
        let mut visited_rooms = BTreeSet::new();
        visited_rooms.insert(story.start_room.clone());

        let flags = story
            .flags
            .iter()
            .map(|(k, spec)| (k.clone(), spec.default.clone()))
            .collect();
        let resources = story
            .resources
            .iter()
            .map(|(k, spec)| (k.clone(), spec.initial))
            .collect();

        Self {
            current_room: story.start_room.clone(),
            inventory: story.initial_inventory.clone(),
            room_items,
            visited_rooms,
            flags,
            resources,
            exit_states,
            opening_shown: false,
            turn: 0,
            ended: false,
            ending_id: None,
            rng_seed: seed,
            rng_state: seed,
        }
    }

    pub fn exit_state(&self, room_id: &str, exit_id: &str) -> ExitState {
        self.exit_states
            .get(room_id)
            .and_then(|m| m.get(exit_id))
            .copied()
            .unwrap_or(ExitState::Open)
    }

    pub fn to_summary(&self) -> StateSummaryDto {
        StateSummaryDto {
            current_room: self.current_room.clone(),
            inventory: self.inventory.clone(),
            turn: self.turn,
            ended: self.ended,
            ending_id: self.ending_id.clone(),
            rng_seed: DecimalU64(self.rng_seed),
            rng_state: DecimalU64(self.rng_state),
            resources: self.resources.clone(),
            flags: self.flags.clone(),
        }
    }
}

/// Machine-readable state summary using JS/WASM-safe decimal strings for `u64` RNG fields.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StateSummaryDto {
    pub current_room: String,
    pub inventory: Vec<String>,
    pub turn: u64,
    pub ended: bool,
    pub ending_id: Option<String>,
    pub rng_seed: DecimalU64,
    pub rng_state: DecimalU64,
    pub resources: BTreeMap<String, i64>,
    pub flags: BTreeMap<String, FlagValue>,
}

/// Structured output returned by every turn.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TurnResult {
    pub lines: Vec<String>,
    pub ended: bool,
    pub ending_id: Option<String>,
    pub turn: u64,
    pub rng_state: DecimalU64,
}

/// Discovery-filtered projection of one visible exit.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ObservedExit {
    pub id: String,
    pub label: String,
    pub destination_id: Option<String>,
    pub destination_name: Option<String>,
    pub state: String,
    pub traversable: bool,
    pub blocked_reason: Option<String>,
}

/// Bounded structured section inside an [`ObservationView`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ObservedSection {
    pub title: String,
    pub entries: Vec<String>,
}

/// Pure, discovery-filtered read-only snapshot of current play state.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ObservationSnapshot {
    pub room_id: String,
    pub room_name: String,
    pub turn: u64,
    pub ended: bool,
    pub ending_id: Option<String>,
    pub rng_seed: DecimalU64,
    pub rng_state: DecimalU64,
    pub description_lines: Vec<String>,
    pub exits: Vec<ObservedExit>,
    pub visible_items: Vec<String>,
    pub inventory: Vec<String>,
    pub available_views: Vec<String>,
    pub available_commands: Vec<String>,
    pub available_actions: Vec<Action>,
}

/// Bounded read-only observation view.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ObservationView {
    pub view_id: String,
    pub title: String,
    pub kind: String,
    pub lines: Vec<String>,
    pub sections: Vec<ObservedSection>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ObservationError {
    UnknownView(String),
}

impl fmt::Display for ObservationError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnknownView(id) => write!(f, "unknown or unauthorized observation view {id:?}"),
        }
    }
}

impl std::error::Error for ObservationError {}

/// Runtime safety error triggering full-turn rollback including `turn` and `rng_state`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EngineError {
    EvaluationBudgetExceeded,
    EffectBudgetExceeded,
}

impl fmt::Display for EngineError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EvaluationBudgetExceeded => {
                write!(f, "condition evaluation step budget exceeded")
            }
            Self::EffectBudgetExceeded => write!(f, "effect execution step budget exceeded"),
        }
    }
}

impl std::error::Error for EngineError {}
