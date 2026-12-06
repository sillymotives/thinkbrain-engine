//! ThinkBrain World Core — ADR-002 Stage 2 minimal, opaque, deterministic interactive world runtime.

#![forbid(unsafe_code)]

pub mod compiler;
mod compiler_expr;
mod eval;
#[cfg(feature = "athenaeum-instrument")]
mod experiment;
mod index;
pub mod json_strict;
pub mod model;
pub mod profile;
pub mod rng;
pub mod session;
pub mod snapshot;
pub mod state;
mod writeset;

pub use compiler::{compile_world_bytes, compile_world_bytes_with_limits};
pub use json_strict::{JsonObj, JsonVal, StrictJsonError, parse_strict_json};
pub use model::{
    BoundPolicy, Cardinality, CompileDiagnostic, CompileError, CompiledWorld, DiagnosticCode,
    EXPERIMENTAL_SCHEMA_VERSION, Limits, MAX_CUE_ALT_TEXT_BYTES, MediaChannel, Value,
};
pub use profile::{
    AdmissionLimits, EXECUTION_PROFILE_ID_PREFIX, ExecutionBudgets, ExecutionProfile,
    PersistenceParameters, ProfileMismatch, SnapshotFormat, WORKSHOP_EXPERIMENTAL_MAX_JSON_NODES,
    WORKSHOP_EXPERIMENTAL_MAX_SOURCE_BYTES,
};
pub use rng::{
    DecimalI64, DecimalU64, MeteredRngError, RngError, parse_canonical_i64, parse_canonical_u64,
};
pub use session::Session;
#[cfg(feature = "athenaeum-instrument")]
pub use session::instrument;
pub use snapshot::{EXPERIMENTAL_SNAPSHOT_VERSION, RestoreError};
pub use state::{
    DebugInspection, Event, MediaCue, Observation, ObserveError, ObservedAffordance,
    ObservedEntityItem, ObservedPropertyEntry, ObservedSection, ObservedView, Refusal,
    StepDiagnostic, StepOutcome, StepOutput, StepReport,
};
