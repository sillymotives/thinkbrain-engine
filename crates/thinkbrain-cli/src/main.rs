//! Creator CLI for validating, observing, executing, and playtesting ThinkBrain worlds.

#![forbid(unsafe_code)]

use serde::Serialize;
use std::env;
use std::fs;
use std::io::{self, Read, Write};
use std::process::ExitCode;

mod author;
mod presentation;
use thinkbrain_core::{
    DecimalU64, Event, Limits, Observation, Session, StepDiagnostic, StepOutcome,
    compile_world_bytes_with_limits,
};

#[derive(Serialize)]
struct ValidateOutput {
    valid: bool,
    world_id: Option<String>,
    world_digest: Option<String>,
    kinds: Option<usize>,
    entities: Option<usize>,
    relations: Option<usize>,
    actions: Option<usize>,
    triggers: Option<usize>,
    views: Option<usize>,
    endings: Option<usize>,
    diagnostics: Vec<thinkbrain_core::CompileDiagnostic>,
}

#[derive(Serialize)]
struct StepRecord {
    event: Event,
    outcome: StepOutcome,
    #[serde(skip_serializing_if = "Option::is_none")]
    diagnostic: Option<StepDiagnostic>,
    observation: Observation,
}

#[derive(Serialize)]
struct RunOutput {
    world_id: String,
    world_digest: String,
    seed: DecimalU64,
    initial_observation: Observation,
    steps: Vec<StepRecord>,
}

fn usage() {
    eprintln!(
        "Usage:\n  thinkbrain compile <author.json|world.json> --emit-core\n  thinkbrain validate <world.json> [--json]\n  thinkbrain observe <world.json> [--seed <u64>] [--json]\n  thinkbrain run <world.json> --events <events.json> [--seed <u64>] [--json]\n  thinkbrain play <world.json> [--seed <u64>]\n\nAny command accepts --admission <conservative|workshop-experimental|capacity-experimental> (default: conservative).\n  workshop-experimental admits up to 10 MiB / 700,000 JSON nodes for creator experiments only.\n  capacity-experimental also raises the structural caps and the execution budgets (and therefore\n  the execution-profile identity) for large authored worlds.\n  Neither is a qualified Reader profile. Execution budgets are identical under conservative and\n  workshop-experimental."
    );
}

/// Pull `--admission <name>` out of the arguments and return the selected limits plus the rest.
///
/// The choice is explicit and defaults to the conservative profile. An unknown name is refused;
/// it is never mapped to some other profile.
fn select_admission(args: &[String]) -> Result<(Limits, Vec<String>), String> {
    let mut limits = Limits::conservative();
    let mut rest = Vec::with_capacity(args.len());
    let mut seen = false;
    let mut i = 0;
    while i < args.len() {
        if args[i] == "--admission" {
            if seen {
                return Err("--admission given more than once".to_owned());
            }
            seen = true;
            let Some(name) = args.get(i + 1) else {
                return Err("--admission requires a profile name".to_owned());
            };
            limits = match name.as_str() {
                "conservative" => Limits::conservative(),
                "workshop-experimental" => Limits::workshop_experimental(),
                "capacity-experimental" => Limits::capacity_experimental(),
                other => {
                    return Err(format!(
                        "unsupported admission profile {other:?} (refused, not substituted); expected conservative, workshop-experimental or capacity-experimental"
                    ));
                }
            };
            i += 2;
        } else {
            rest.push(args[i].clone());
            i += 1;
        }
    }
    Ok((limits, rest))
}

fn main() -> ExitCode {
    let args: Vec<String> = env::args().skip(1).collect();
    let Some(cmd) = args.first().map(String::as_str) else {
        usage();
        return ExitCode::from(2);
    };
    let (limits, rest) = match select_admission(&args[1..]) {
        Ok(v) => v,
        Err(msg) => {
            eprintln!("{msg}");
            return ExitCode::from(2);
        }
    };
    match cmd {
        "compile" => cmd_compile(&rest, &limits),
        "validate" => cmd_validate(&rest, &limits),
        "observe" => cmd_observe(&rest, &limits),
        "run" => cmd_run(&rest, &limits),
        "play" => cmd_play(&rest, &limits),
        _ => {
            usage();
            ExitCode::from(2)
        }
    }
}

fn cmd_compile(args: &[String], limits: &Limits) -> ExitCode {
    let [path, flag] = args else {
        usage();
        return ExitCode::from(2);
    };
    if flag != "--emit-core" {
        usage();
        return ExitCode::from(2);
    }
    let max = limits.max_source_bytes;
    let mut raw = Vec::new();
    if let Err(err) =
        fs::File::open(path).and_then(|file| file.take((max + 1) as u64).read_to_end(&mut raw))
    {
        eprintln!("error reading {path}: {err}");
        return ExitCode::from(1);
    }
    match author::emit_core(&raw, limits) {
        Ok(bytes) => match io::stdout().lock().write_all(&bytes) {
            Ok(()) => ExitCode::SUCCESS,
            Err(err) => {
                eprintln!("error writing core JSON: {err}");
                ExitCode::from(1)
            }
        },
        Err(err) => {
            eprintln!("authoring compile failed: {err}");
            ExitCode::from(1)
        }
    }
}

fn cmd_validate(args: &[String], limits: &Limits) -> ExitCode {
    let Some(path) = args.first() else {
        usage();
        return ExitCode::from(2);
    };
    let as_json = args.iter().any(|a| a == "--json");
    let raw = match fs::read(path) {
        Ok(b) => b,
        Err(e) => {
            eprintln!("error reading {path}: {e}");
            return ExitCode::from(1);
        }
    };
    match compile_world_bytes_with_limits(&raw, limits.clone()) {
        Ok(world) => {
            let out = ValidateOutput {
                valid: true,
                world_id: Some(world.world_id().to_owned()),
                world_digest: Some(world.world_digest().to_owned()),
                kinds: Some(world.kind_count()),
                entities: Some(world.entity_count()),
                relations: Some(world.relation_count()),
                actions: Some(world.action_count()),
                triggers: Some(world.trigger_count()),
                views: Some(world.view_count()),
                endings: Some(world.ending_count()),
                diagnostics: Vec::new(),
            };
            if as_json {
                println!("{}", serde_json::to_string_pretty(&out).unwrap_or_default());
            } else {
                println!(
                    "VALID {} (digest={}, entities={}, actions={}, views={})",
                    world.world_id(),
                    world.world_digest(),
                    world.entity_count(),
                    world.action_count(),
                    world.view_count()
                );
            }
            ExitCode::SUCCESS
        }
        Err(err) => {
            if as_json {
                let out = ValidateOutput {
                    valid: false,
                    world_id: None,
                    world_digest: None,
                    kinds: None,
                    entities: None,
                    relations: None,
                    actions: None,
                    triggers: None,
                    views: None,
                    endings: None,
                    diagnostics: err.diagnostics,
                };
                println!("{}", serde_json::to_string_pretty(&out).unwrap_or_default());
            } else {
                eprintln!("INVALID ({} error(s)):", err.diagnostics.len());
                for d in &err.diagnostics {
                    eprintln!("  [{:?}] {}: {}", d.code, d.path, d.message);
                }
            }
            ExitCode::from(1)
        }
    }
}

fn parse_seed(args: &[String]) -> Result<u64, String> {
    let mut i = 0;
    while i < args.len() {
        if args[i] == "--seed" {
            let Some(val) = args.get(i + 1) else {
                return Err("--seed requires a u64 argument".to_owned());
            };
            return val
                .parse::<u64>()
                .map_err(|_| format!("invalid u64 seed {val:?}"));
        }
        i += 1;
    }
    Ok(0)
}

fn cmd_observe(args: &[String], limits: &Limits) -> ExitCode {
    let Some(path) = args.first() else {
        usage();
        return ExitCode::from(2);
    };
    let as_json = args.iter().any(|a| a == "--json");
    let seed = match parse_seed(args) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("error: {e}");
            return ExitCode::from(2);
        }
    };
    let raw = match fs::read(path) {
        Ok(b) => b,
        Err(e) => {
            eprintln!("error reading {path}: {e}");
            return ExitCode::from(1);
        }
    };
    let world = match compile_world_bytes_with_limits(&raw, limits.clone()) {
        Ok(w) => w,
        Err(e) => {
            eprintln!("compile failed: {e}");
            for d in e.diagnostics {
                eprintln!("  [{:?}] {}: {}", d.code, d.path, d.message);
            }
            return ExitCode::from(1);
        }
    };
    let session = Session::new(world, seed);
    let obs = match session.observe() {
        Ok(o) => o,
        Err(e) => {
            if as_json {
                eprintln!("observe failed: {e}");
            } else {
                eprintln!("Observation could not be displayed.");
            }
            return ExitCode::from(1);
        }
    };
    if as_json {
        println!("{}", serde_json::to_string_pretty(&obs).unwrap_or_default());
    } else {
        return output_status(
            presentation::observation(&mut io::stdout().lock(), &obs).map(|()| ExitCode::SUCCESS),
        );
    }
    ExitCode::SUCCESS
}

fn cmd_run(args: &[String], limits: &Limits) -> ExitCode {
    let Some(world_path) = args.first() else {
        usage();
        return ExitCode::from(2);
    };
    let as_json = args.iter().any(|a| a == "--json");
    let seed = match parse_seed(args) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("error: {e}");
            return ExitCode::from(2);
        }
    };
    let events_path = args
        .windows(2)
        .find(|w| w[0] == "--events")
        .map(|w| w[1].as_str());
    let Some(events_path) = events_path else {
        eprintln!("error: --events <events.json> is required");
        return ExitCode::from(2);
    };
    let world_raw = match fs::read(world_path) {
        Ok(b) => b,
        Err(e) => {
            eprintln!("error reading {world_path}: {e}");
            return ExitCode::from(1);
        }
    };
    let world = match compile_world_bytes_with_limits(&world_raw, limits.clone()) {
        Ok(w) => w,
        Err(e) => {
            eprintln!("compile failed: {e}");
            for d in e.diagnostics {
                eprintln!("  [{:?}] {}: {}", d.code, d.path, d.message);
            }
            return ExitCode::from(1);
        }
    };
    let events_raw = match fs::read_to_string(events_path) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("error reading {events_path}: {e}");
            return ExitCode::from(1);
        }
    };
    let events: Vec<Event> = match serde_json::from_str(&events_raw) {
        Ok(v) => v,
        Err(e) => {
            eprintln!("invalid events JSON: {e}");
            return ExitCode::from(1);
        }
    };

    let mut session = Session::new(world, seed);
    let initial_observation = match session.observe() {
        Ok(o) => o,
        Err(e) => {
            if as_json {
                eprintln!("initial observe failed: {e}");
            } else {
                eprintln!("Observation could not be displayed.");
            }
            return ExitCode::from(1);
        }
    };
    if !as_json {
        return output_status(presentation::transcript(
            &mut io::stdout().lock(),
            &mut session,
            initial_observation,
            events,
        ));
    }
    let mut steps = Vec::with_capacity(events.len());
    for ev in events {
        let report = session.step_with_diagnostics(ev.clone());
        let observation = match session.observe() {
            Ok(o) => o,
            Err(e) => {
                eprintln!("observe failed after step: {e}");
                return ExitCode::from(1);
            }
        };
        steps.push(StepRecord {
            event: ev,
            outcome: report.outcome,
            diagnostic: report.diagnostic,
            observation,
        });
    }

    let out = RunOutput {
        world_id: session.world().world_id().to_owned(),
        world_digest: session.world().world_digest().to_owned(),
        seed: DecimalU64(seed),
        initial_observation,
        steps,
    };
    println!("{}", serde_json::to_string_pretty(&out).unwrap_or_default());
    ExitCode::SUCCESS
}

fn output_status(result: io::Result<ExitCode>) -> ExitCode {
    match result {
        Ok(code) => code,
        Err(_) => {
            eprintln!("Terminal input or output failed.");
            ExitCode::FAILURE
        }
    }
}

fn cmd_play(args: &[String], limits: &Limits) -> ExitCode {
    let Some(path) = args.first() else {
        usage();
        return ExitCode::from(2);
    };
    if path.starts_with("--") || !(args.len() == 1 || (args.len() == 3 && args[1] == "--seed")) {
        usage();
        return ExitCode::from(2);
    }
    let seed = match parse_seed(&args[1..]) {
        Ok(seed) => seed,
        Err(e) => {
            eprintln!("error: {e}");
            return ExitCode::from(2);
        }
    };
    let raw = match fs::read(path) {
        Ok(raw) => raw,
        Err(e) => {
            eprintln!("error reading {path}: {e}");
            return ExitCode::FAILURE;
        }
    };
    let world = match compile_world_bytes_with_limits(&raw, limits.clone()) {
        Ok(world) => world,
        Err(_) => {
            eprintln!("World could not be compiled. Use validate for author diagnostics.");
            return ExitCode::FAILURE;
        }
    };
    let mut session = Session::new(world, seed);
    output_status(presentation::play(
        &mut io::stdin().lock(),
        &mut io::stdout().lock(),
        &mut session,
    ))
}
