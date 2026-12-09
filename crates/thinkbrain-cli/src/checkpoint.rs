//! Explicit creator-only save and resume. No player command or Core wire changes.
use crate::{author, read_bounded_prefix};
use serde::Serialize;
use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::path::Path;
use std::process::ExitCode;
use thinkbrain_core::{
    Event, Limits, Observation, Session, StepOutcome, compile_world_bytes_with_limits,
    parse_strict_json,
};

const USAGE: &str = "Usage: thinkbrain checkpoint <world.json|author.json> --out <new-save.json> [--seed <u64> | --load <save.json>] [--events <events.json>]\nCreates a new save without overwriting an existing file. Optional events run after initialisation or restore. Prints a final observation and outcome counts as JSON.";

struct Options<'a> {
    world: &'a str,
    out: &'a str,
    load: Option<&'a str>,
    seed: Option<u64>,
    events: Option<&'a str>,
}

fn options(args: &[String]) -> Result<Options<'_>, String> {
    let (world, rest) = args.split_first().ok_or(USAGE)?;
    if world.starts_with("--") || !rest.len().is_multiple_of(2) {
        return Err(USAGE.to_owned());
    }
    let mut out = None;
    let mut load = None;
    let mut seed = None;
    let mut events = None;
    for pair in rest.as_chunks::<2>().0 {
        let value = pair[1].as_str();
        if value.is_empty() || value.starts_with("--") {
            return Err("checkpoint option requires a value".to_owned());
        }
        match pair[0].as_str() {
            "--out" if out.is_none() => out = Some(value),
            "--load" if load.is_none() => load = Some(value),
            "--seed" if seed.is_none() => {
                seed = Some(value.parse::<u64>().map_err(|_| "invalid u64 seed")?);
            }
            "--events" if events.is_none() => events = Some(value),
            _ => return Err("unknown or repeated checkpoint option".to_owned()),
        }
    }
    if seed.is_some() && load.is_some() {
        return Err("--seed and --load are mutually exclusive".to_owned());
    }
    Ok(Options {
        world,
        out: out.ok_or("--out <new-save.json> is required")?,
        load,
        seed,
        events,
    })
}

#[cfg(not(target_os = "wasi"))]
fn temp_scope_id() -> u32 {
    std::process::id()
}

#[cfg(target_os = "wasi")]
fn temp_scope_id() -> u32 {
    0
}

// Publish a fully written same-directory temporary file through a no-clobber
// hard link. On filesystems without hard links, fail rather than fall back to
// truncating or replacing an existing save. This is not a power-loss durability
// guarantee; a process crash may leave a temporary file.
fn publish_new(path: &Path, data: &[u8]) -> io::Result<()> {
    let parent = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    for n in 0..32 {
        let temp = parent.join(format!(
            ".thinkbrain-checkpoint-{}-{n}.tmp",
            temp_scope_id()
        ));
        let mut file = match OpenOptions::new().write(true).create_new(true).open(&temp) {
            Ok(file) => file,
            Err(err) if err.kind() == io::ErrorKind::AlreadyExists => continue,
            Err(err) => return Err(err),
        };
        let written = file.write_all(data).and_then(|()| file.sync_all());
        drop(file);
        let published = written.and_then(|()| fs::hard_link(&temp, path));
        let _ = fs::remove_file(&temp);
        return published;
    }
    Err(io::Error::new(
        io::ErrorKind::AlreadyExists,
        "no temporary checkpoint filename available",
    ))
}

#[derive(Serialize)]
struct CheckpointReport {
    committed: usize,
    refused: usize,
    budget_exceeded: usize,
    observation: Observation,
}

fn execute(options: Options<'_>, limits: &Limits) -> Result<CheckpointReport, String> {
    let raw = read_bounded_prefix(options.world, limits.max_source_bytes)
        .map_err(|e| format!("reading world: {e}"))?;
    let core = author::emit_core(&raw, limits)?;
    let world = compile_world_bytes_with_limits(&core, limits.clone())
        .map_err(|e| format!("compiling world: {e}"))?;
    let mut session = Session::new(world, options.seed.unwrap_or(0));
    if let Some(path) = options.load {
        let raw = read_bounded_prefix(path, limits.max_snapshot_bytes)
            .map_err(|e| format!("reading save: {e}"))?;
        session
            .restore_snapshot_bytes(&raw)
            .map_err(|e| format!("restoring save: {e}"))?;
    }
    let events: Vec<Event> = if let Some(path) = options.events {
        let raw = read_bounded_prefix(path, limits.max_source_bytes)
            .map_err(|e| format!("reading events: {e}"))?;
        parse_strict_json(
            &raw,
            limits.max_source_bytes,
            limits.max_json_depth,
            limits.max_json_nodes,
        )
        .map_err(|e| format!("parsing events: {e}"))?;
        serde_json::from_slice(&raw).map_err(|e| format!("invalid events: {e}"))?
    } else {
        Vec::new()
    };
    let mut committed = 0;
    let mut refused = 0;
    let mut budget_exceeded = 0;
    for event in events {
        match session.step(event) {
            StepOutcome::Committed { .. } => committed += 1,
            StepOutcome::Refused(_) => refused += 1,
            StepOutcome::BudgetExceeded { .. } => budget_exceeded += 1,
        }
    }
    let observation = session.observe().map_err(|e| format!("observing: {e}"))?;
    let snapshot = session
        .export_snapshot_json()
        .map_err(|e| format!("exporting save: {e}"))?;
    if snapshot.len() > limits.max_snapshot_bytes {
        return Err("save exceeds selected snapshot byte limit".to_owned());
    }
    publish_new(Path::new(options.out), snapshot.as_bytes())
        .map_err(|e| format!("publishing new save: {e}"))?;
    Ok(CheckpointReport {
        committed,
        refused,
        budget_exceeded,
        observation,
    })
}

pub(crate) fn command(args: &[String], limits: &Limits) -> ExitCode {
    if args == ["--help"] || args == ["-h"] {
        println!("{USAGE}");
        return ExitCode::SUCCESS;
    }
    let options = match options(args) {
        Ok(options) => options,
        Err(message) => {
            eprintln!("{message}");
            return ExitCode::from(2);
        }
    };
    match execute(options, limits) {
        Ok(report) => {
            let mut out = io::stdout().lock();
            let result = serde_json::to_writer_pretty(&mut out, &report)
                .map_err(io::Error::from)
                .and_then(|()| out.write_all(b"\n"))
                .and_then(|()| out.flush());
            match result {
                Ok(()) => ExitCode::SUCCESS,
                Err(err) => {
                    eprintln!("Save created, but report output failed: {err}");
                    ExitCode::FAILURE
                }
            }
        }
        Err(err) => {
            eprintln!("Checkpoint failed: {err}");
            ExitCode::FAILURE
        }
    }
}
