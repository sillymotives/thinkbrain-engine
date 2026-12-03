//! ThinkBrain World Core — ADR-002 Stage 2 minimal, opaque, deterministic interactive world runtime.

#![forbid(unsafe_code)]

pub mod compiler;
mod compiler_expr;
mod eval;
pub mod json_strict;
pub mod model;
pub mod rng;
pub mod session;
pub mod snapshot;
pub mod state;

pub use compiler::{compile_world_bytes, compile_world_bytes_with_limits};
pub use json_strict::{JsonVal, StrictJsonError, parse_strict_json};
pub use model::{
    BoundPolicy, Cardinality, CompileDiagnostic, CompileError, CompiledWorld, DiagnosticCode,
    EXPERIMENTAL_SCHEMA_VERSION, Limits, Value,
};
pub use rng::{DecimalU64, MeteredRngError, RngError};
pub use session::Session;
pub use snapshot::{EXPERIMENTAL_SNAPSHOT_VERSION, RestoreError};
pub use state::{
    DebugInspection, Event, Observation, ObserveError, ObservedAffordance, ObservedEntityItem,
    ObservedPropertyEntry, ObservedSection, ObservedView, Refusal, StepDiagnostic, StepOutcome,
    StepReport,
};
