#![forbid(unsafe_code)]
//! ThinkBrain Rust Core (R1a experimental prototype — The First Nail).

pub mod compiler;
pub mod compiler_ast;
pub mod engine;
pub mod json_strict;
pub mod model;
pub mod rng;
pub mod state;

pub use compiler::{compile_story_bytes, validate_story_bytes};
pub use engine::{Engine, normalise_noun, parse_command};
pub use model::{Diagnostic, DiagnosticCode, Limits, StoryV2, ValidationReport};
pub use rng::{DecimalU64, RngError, choose, next_u64, normalise_seed, randbelow, random_float};
pub use state::{
    Action, EngineError, GameState, ObservationError, ObservationSnapshot, ObservationView,
    ObservedExit, ObservedSection, StateSummaryDto, TurnResult,
};
