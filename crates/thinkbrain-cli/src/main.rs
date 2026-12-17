//! Creator CLI for validating, observing, executing, and playtesting ThinkBrain worlds.

#![forbid(unsafe_code)]

use serde::Serialize;
use std::env;
use std::fs;
use std::io::{self, Read, Write};
use std::process::ExitCode;

mod author;
mod checkpoint;
mod package;
mod presentation;
mod text;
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

#[derive(Serialize)]
struct CheckTextErrorOutput {
    valid: bool,
    admission_tier: String,
    stage: String,
    error: text::TextCompileError,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    world_diagnostics: Vec<thinkbrain_core::CompileDiagnostic>,
}

fn usage() {
    eprintln!(
        "Usage:\n  thinkbrain check <adventure.tbp> [--trusted-keys <keys.json>] [--allow-unsigned] [--ignore-expiry] [--json]\n  thinkbrain inspect <adventure.tbp> [--trusted-keys <keys.json>] [--allow-unsigned] [--ignore-expiry] [--json]\n  thinkbrain play <adventure.tbp> [--seed <u64>] [--trusted-keys <keys.json>] [--allow-unsigned] [--ignore-expiry] [--echo-input] [--compact]\n  thinkbrain play <world.json> [--seed <u64>]\n  thinkbrain compile <author.json|world.json> --emit-core\n  thinkbrain compile <author.json|world.json> --list-actions [--json]\n  thinkbrain compile <author.json|world.json> --report [--json]\n  thinkbrain validate <world.json> [--json]\n  thinkbrain check-text <author.json|world.json> --aliases <aliases.json> [--json]\n  thinkbrain observe <world.json> [--seed <u64>] [--json]\n  thinkbrain run <world.json> --events <events.json> [--seed <u64>] [--json]\n  thinkbrain play-text <author.json|world.json> --aliases <aliases.json> [--seed <u64>] [--echo-input] [--compact]\n  thinkbrain checkpoint <world.json|author.json> --out <new-save.json> [--seed <u64> | --load <save.json>] [--events <events.json>]\n\nAny command accepts --admission <conservative|workshop-experimental|workshop-large> (default: conservative).\n  workshop-experimental admits up to 10 MiB / 700,000 JSON nodes for creator experiments only.\n  workshop-large admits up to 2 MiB / 150,000 JSON nodes and 4,096 exact text routes (proposed, ADR-004).\n  Neither is a qualified Reader profile. Execution budgets are identical across all tiers."
    );
}

/// Pull `--admission <name>` out of the arguments and return the selected limits,
/// typed text sidecar limits, canonical profile name, and remaining arguments.
///
/// The choice is explicit and defaults to the conservative profile. An unknown name is refused;
/// it is never mapped to some other profile.
fn select_admission(
    args: &[String],
) -> Result<(Limits, text::TextAdmissionLimits, &'static str, Vec<String>), String> {
    let mut limits = Limits::conservative();
    let mut text_limits = text::TextAdmissionLimits::conservative();
    let mut tier = "conservative";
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
            (limits, text_limits, tier) = match name.as_str() {
                "conservative" => (
                    Limits::conservative(),
                    text::TextAdmissionLimits::conservative(),
                    "conservative",
                ),
                "workshop-experimental" => (
                    Limits::workshop_experimental(),
                    text::TextAdmissionLimits::conservative(),
                    "workshop-experimental",
                ),
                "workshop-large" => (
                    Limits::workshop_large(),
                    text::TextAdmissionLimits::workshop_large(),
                    "workshop-large",
                ),
                other => {
                    return Err(format!(
                        "unsupported admission profile {other:?} (refused, not substituted); expected conservative, workshop-experimental or workshop-large"
                    ));
                }
            };
            i += 2;
        } else {
            rest.push(args[i].clone());
            i += 1;
        }
    }
    Ok((limits, text_limits, tier, rest))
}

fn main() -> ExitCode {
    let args: Vec<String> = env::args().skip(1).collect();
    let Some(cmd) = args.first().map(String::as_str) else {
        usage();
        return ExitCode::from(2);
    };
    let (limits, text_limits, admission_tier, rest) = match select_admission(&args[1..]) {
        Ok(v) => v,
        Err(msg) => {
            eprintln!("{msg}");
            return ExitCode::from(2);
        }
    };
    match cmd {
        "check" => package::cmd_check(&rest, admission_tier),
        "inspect" => package::cmd_inspect(&rest, admission_tier),
        "compile" => cmd_compile(&rest, &limits, admission_tier),
        "validate" => cmd_validate(&rest, &limits),
        "check-text" => cmd_check_text(&rest, &limits, text_limits, admission_tier),
        "observe" => cmd_observe(&rest, &limits),
        "run" => cmd_run(&rest, &limits),
        "play" => cmd_play(&rest, &limits, admission_tier),
        "play-text" => cmd_play_text(&rest, &limits, text_limits),
        "checkpoint" => checkpoint::command(&rest, &limits),
        "--help" | "-h" if rest.is_empty() => {
            usage();
            ExitCode::SUCCESS
        }
        _ => {
            usage();
            ExitCode::from(2)
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum CompileMode {
    EmitCore,
    ListActions,
    Report,
}

fn cmd_compile(args: &[String], limits: &Limits, admission_tier: &str) -> ExitCode {
    let Some(path) = args.first() else {
        usage();
        return ExitCode::from(2);
    };
    if path.starts_with("--") {
        usage();
        return ExitCode::from(2);
    }
    let mut mode: Option<CompileMode> = None;
    let mut as_json = false;
    for flag in &args[1..] {
        match flag.as_str() {
            "--emit-core" if mode.is_none() => mode = Some(CompileMode::EmitCore),
            "--list-actions" if mode.is_none() => mode = Some(CompileMode::ListActions),
            "--report" if mode.is_none() => mode = Some(CompileMode::Report),
            "--json" if !as_json => as_json = true,
            _ => {
                usage();
                return ExitCode::from(2);
            }
        }
    }
    let Some(mode) = mode else {
        usage();
        return ExitCode::from(2);
    };
    if mode == CompileMode::EmitCore && as_json {
        usage();
        return ExitCode::from(2);
    }
    let raw = match read_bounded_prefix(path, limits.max_source_bytes) {
        Ok(bytes) => bytes,
        Err(err) => {
            eprintln!("error reading {path}: {err}");
            return ExitCode::from(1);
        }
    };
    match mode {
        CompileMode::EmitCore => match author::emit_core(&raw, limits) {
            Ok(bytes) => match io::stdout().lock().write_all(&bytes) {
                Ok(()) => ExitCode::SUCCESS,
                Err(err) => {
                    eprintln!("error writing core JSON: {err}");
                    ExitCode::from(1)
                }
            },
            Err(err) => {
                eprintln!("authoring compile failed: {}", presentation::plain(&err));
                ExitCode::from(1)
            }
        },
        CompileMode::ListActions => match author::list_actions(&raw, limits, admission_tier) {
            Ok(list) => {
                if as_json {
                    println!(
                        "{}",
                        serde_json::to_string_pretty(&list).unwrap_or_default()
                    );
                } else {
                    println!(
                        "ACTIONS {} ({} total, schema={}, admission={}):",
                        presentation::plain(&list.world_id),
                        list.action_count,
                        presentation::plain(&list.input_schema),
                        presentation::plain(&list.admission_tier),
                    );
                    if list.actions.is_empty() {
                        println!("  (none)");
                    }
                    for action in &list.actions {
                        let provenance = match (&action.preset_kind, action.replaced) {
                            (Some(kind), true) => format!(
                                "{} ({}, replaced)",
                                presentation::plain(&action.owner),
                                presentation::plain(kind)
                            ),
                            (Some(kind), false) => format!(
                                "{} ({})",
                                presentation::plain(&action.owner),
                                presentation::plain(kind)
                            ),
                            (None, _) => presentation::plain(&action.owner),
                        };
                        if action.category.is_empty() {
                            println!(
                                "  {}  [owner={}]",
                                presentation::plain(&action.id),
                                provenance,
                            );
                        } else {
                            println!(
                                "  {}  [category={}, owner={}]",
                                presentation::plain(&action.id),
                                presentation::plain(&action.category),
                                provenance,
                            );
                        }
                        println!("    label:  {}", presentation::plain(&action.label));
                        if action.params.is_empty() {
                            println!("    params: (none)");
                        } else {
                            let formatted: Vec<String> = action
                                .params
                                .iter()
                                .map(|p| {
                                    if p.scoped {
                                        format!(
                                            "{}: {} (scoped)",
                                            presentation::plain(&p.name),
                                            presentation::plain(&p.kind)
                                        )
                                    } else {
                                        format!(
                                            "{}: {}",
                                            presentation::plain(&p.name),
                                            presentation::plain(&p.kind)
                                        )
                                    }
                                })
                                .collect();
                            println!("    params: {}", formatted.join(", "));
                        }
                    }
                }
                ExitCode::SUCCESS
            }
            Err(err) => {
                eprintln!(
                    "authoring compile failed: {}",
                    presentation::plain(&err.message)
                );
                ExitCode::from(1)
            }
        },
        CompileMode::Report => match author::compile_report(&raw, limits, admission_tier) {
            Ok(report) => {
                if as_json {
                    println!(
                        "{}",
                        serde_json::to_string_pretty(&report).unwrap_or_default()
                    );
                } else {
                    println!(
                        "COMPILE REPORT {} (schema={}, admission={})",
                        presentation::plain(&report.world_id),
                        presentation::plain(&report.input_schema),
                        presentation::plain(&report.admission_tier),
                    );
                    println!("\nSizes:");
                    println!(
                        "  authored: {} bytes, {} nodes",
                        report.authored_bytes, report.authored_nodes
                    );
                    println!(
                        "  lowered:  {} / {} bytes ({:.1}%), {} / {} nodes ({:.1}%)",
                        report.lowered_bytes.used,
                        report.lowered_bytes.limit,
                        pct(report.lowered_bytes.used, report.lowered_bytes.limit),
                        report.lowered_nodes.used,
                        report.lowered_nodes.limit,
                        pct(report.lowered_nodes.used, report.lowered_nodes.limit),
                    );
                    println!("\nSections:");
                    for (name, usage) in &report.sections {
                        let count_col = match usage.limit {
                            Some(lim) => format!("{} / {}", usage.count, lim),
                            None => format!("{}", usage.count),
                        };
                        println!(
                            "  {:<18} {:<16} {:>9} bytes  {:>7} nodes",
                            presentation::plain(name),
                            count_col,
                            usage.bytes,
                            usage.nodes
                        );
                    }
                    println!("\nAttribution by owner / preset (declaration payload sizes):");
                    for entry in &report.by_owner {
                        let tag = match &entry.preset_kind {
                            Some(k) => format!(
                                "{} ({})",
                                presentation::plain(&entry.owner),
                                presentation::plain(k)
                            ),
                            None => presentation::plain(&entry.owner),
                        };
                        println!(
                            "  {:<28} {:>4} decls  {:>9} bytes ({:>5.1}%)  {:>7} nodes",
                            tag,
                            entry.declarations,
                            entry.bytes,
                            pct(entry.bytes, report.lowered_bytes.used),
                            entry.nodes,
                        );
                    }
                    println!("\nViews ({}):", report.views.len());
                    if report.views.is_empty() {
                        println!("  (none)");
                    }
                    for view in &report.views {
                        let owner_tag = match &view.preset_kind {
                            Some(k) => format!(
                                "{} ({})",
                                presentation::plain(&view.owner),
                                presentation::plain(k)
                            ),
                            None => presentation::plain(&view.owner),
                        };
                        println!(
                            "  {:<24} {:>2} sections  {:>8} bytes  {:>6} nodes  owner={}  title={:?}",
                            presentation::plain(&view.id),
                            view.sections,
                            view.bytes,
                            view.nodes,
                            owner_tag,
                            presentation::plain(&view.title),
                        );
                    }
                }
                ExitCode::SUCCESS
            }
            Err(err) => {
                eprintln!(
                    "authoring compile failed: {}",
                    presentation::plain(&err.message)
                );
                ExitCode::from(1)
            }
        },
    }
}

fn pct(used: usize, total: usize) -> f64 {
    if total == 0 {
        0.0
    } else {
        (used as f64) * 100.0 / (total as f64)
    }
}

fn cmd_validate(args: &[String], limits: &Limits) -> ExitCode {
    let Some(path) = args.first() else {
        usage();
        return ExitCode::from(2);
    };
    let as_json = args.iter().any(|a| a == "--json");
    let raw = match read_bounded_prefix(path, limits.max_source_bytes) {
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
    let raw = match read_bounded_prefix(path, limits.max_source_bytes) {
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
    let world_raw = match read_bounded_prefix(world_path, limits.max_source_bytes) {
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

fn looks_like_zip_magic(path: &str) -> bool {
    let Ok(mut f) = fs::File::open(path) else {
        return false;
    };
    let mut magic = [0u8; 4];
    f.read_exact(&mut magic).is_ok() && magic == *b"PK\x03\x04"
}

fn cmd_play(args: &[String], limits: &Limits, admission_tier: &str) -> ExitCode {
    let Some(path) = args.first() else {
        usage();
        return ExitCode::from(2);
    };
    if path.starts_with("--") {
        usage();
        return ExitCode::from(2);
    }
    if package::is_tbp_path(path) || looks_like_zip_magic(path) {
        return package::cmd_play_package(args, admission_tier);
    }
    if !(args.len() == 1 || (args.len() == 3 && args[1] == "--seed")) {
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
    let raw = match read_bounded_prefix(path, limits.max_source_bytes) {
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

// Read at most one byte beyond the selected admission ceiling. The strict
// parser rejects that sentinel byte, preserving its existing diagnostics.
fn read_bounded_prefix(path: &str, max: usize) -> io::Result<Vec<u8>> {
    let mut raw = Vec::new();
    fs::File::open(path)?
        .take(max.saturating_add(1) as u64)
        .read_to_end(&mut raw)?;
    Ok(raw)
}

fn cmd_play_text(
    args: &[String],
    limits: &Limits,
    text_limits: text::TextAdmissionLimits,
) -> ExitCode {
    let mut end = args.len();
    let mut echo_input = false;
    let mut compact = false;
    while end > 3 {
        match args[end - 1].as_str() {
            "--echo-input" if !echo_input => echo_input = true,
            "--compact" if !compact => compact = true,
            _ => break,
        }
        end -= 1;
    }
    let args = &args[..end];
    if !(args.len() == 3 || (args.len() == 5 && args[3] == "--seed"))
        || args[0].starts_with("--")
        || args[1] != "--aliases"
    {
        usage();
        return ExitCode::from(2);
    }
    let seed = match parse_seed(&args[3..]) {
        Ok(seed) => seed,
        Err(err) => {
            eprintln!("error: {err}");
            return ExitCode::from(2);
        }
    };
    let prepared = (|| {
        let raw =
            read_bounded_prefix(&args[0], limits.max_source_bytes).map_err(|e| e.to_string())?;
        let core = author::emit_core(&raw, limits)?;
        let world =
            compile_world_bytes_with_limits(&core, limits.clone()).map_err(|e| e.to_string())?;
        let aliases =
            read_bounded_prefix(&args[2], text::MAX_ALIAS_BYTES).map_err(|e| e.to_string())?;
        let adapter = text::Adapter::compile_with_limits(&core, &aliases, text_limits)?;
        Ok::<_, String>((world, adapter))
    })();
    let Ok((world, adapter)) = prepared else {
        // Do not expose author diagnostics or hidden declarations in player mode.
        eprintln!("Text playtest could not be prepared. Use check-text for author diagnostics.");
        return ExitCode::FAILURE;
    };
    let mut session = Session::new(world, seed);
    output_status(text::play_with_options(
        &mut io::stdin().lock(),
        &mut io::stdout().lock(),
        &mut session,
        &adapter,
        echo_input,
        compact,
    ))
}

fn emit_check_text_error(
    as_json: bool,
    admission_tier: &str,
    stage: &str,
    path: &str,
    message: String,
    world_diagnostics: Vec<thinkbrain_core::CompileDiagnostic>,
) -> ExitCode {
    let error = text::TextCompileError {
        path: path.to_owned(),
        message,
    };
    if as_json {
        let out = CheckTextErrorOutput {
            valid: false,
            admission_tier: admission_tier.to_owned(),
            stage: stage.to_owned(),
            error,
            world_diagnostics,
        };
        println!("{}", serde_json::to_string_pretty(&out).unwrap_or_default());
    } else {
        eprintln!("INVALID TEXT SIDECAR ({stage}):");
        eprintln!("  {}", error.format_plain());
        for d in &world_diagnostics {
            eprintln!(
                "  [{:?}] {}: {}",
                d.code,
                presentation::plain(&d.path),
                presentation::plain(&d.message)
            );
        }
    }
    ExitCode::from(1)
}

fn cmd_check_text(
    args: &[String],
    limits: &Limits,
    text_limits: text::TextAdmissionLimits,
    admission_tier: &str,
) -> ExitCode {
    let Some(world_path) = args.first() else {
        usage();
        return ExitCode::from(2);
    };
    if world_path.starts_with("--") {
        usage();
        return ExitCode::from(2);
    }
    let mut aliases_path: Option<&str> = None;
    let mut as_json = false;
    let mut i = 1;
    while i < args.len() {
        match args[i].as_str() {
            "--aliases" => {
                if aliases_path.is_some() {
                    usage();
                    return ExitCode::from(2);
                }
                let Some(path) = args.get(i + 1) else {
                    usage();
                    return ExitCode::from(2);
                };
                aliases_path = Some(path.as_str());
                i += 2;
            }
            "--json" => {
                if as_json {
                    usage();
                    return ExitCode::from(2);
                }
                as_json = true;
                i += 1;
            }
            _ => {
                usage();
                return ExitCode::from(2);
            }
        }
    }
    let Some(aliases_path) = aliases_path else {
        usage();
        return ExitCode::from(2);
    };

    let raw = match read_bounded_prefix(world_path, limits.max_source_bytes) {
        Ok(b) => b,
        Err(err) => {
            return emit_check_text_error(
                as_json,
                admission_tier,
                "world_read",
                "$",
                format!("error reading {world_path}: {err}"),
                Vec::new(),
            );
        }
    };
    let core = match author::emit_core_detailed(&raw, limits) {
        Ok(bytes) => bytes,
        Err(err) => {
            let msg = if err.core_diagnostics.is_empty() {
                format!("authoring compile failed: {}", err.message)
            } else {
                format!(
                    "world compilation failed ({} error(s))",
                    err.core_diagnostics.len()
                )
            };
            return emit_check_text_error(
                as_json,
                admission_tier,
                "world_compile",
                "$",
                msg,
                err.core_diagnostics,
            );
        }
    };
    let aliases = match read_bounded_prefix(aliases_path, text::MAX_ALIAS_BYTES) {
        Ok(b) => b,
        Err(err) => {
            return emit_check_text_error(
                as_json,
                admission_tier,
                "sidecar_read",
                "$",
                format!("error reading {aliases_path}: {err}"),
                Vec::new(),
            );
        }
    };
    match text::Adapter::compile_with_limits_and_report(
        &core,
        &aliases,
        text_limits,
        admission_tier,
    ) {
        Ok((_adapter, report)) => {
            if as_json {
                println!(
                    "{}",
                    serde_json::to_string_pretty(&report).unwrap_or_default()
                );
            } else {
                println!(
                    "VALID TEXT SIDECAR {} (schema={}, admission={})",
                    presentation::plain(&report.world_id),
                    presentation::plain(&report.schema_version),
                    presentation::plain(&report.admission_tier),
                );
                println!("\nCompile-time utilisation (used / limit):");
                println!(
                    "  source_bytes:                    {} / {}",
                    report.source_bytes.used, report.source_bytes.limit
                );
                println!(
                    "  source_nodes:                    {} / {}",
                    report.source_nodes.used, report.source_nodes.limit
                );
                println!(
                    "  exact_routes:                    {} / {} (max_per_phrase: {} / {})",
                    report.exact_routes.used,
                    report.exact_routes.limit,
                    report.max_routes_per_phrase.used,
                    report.max_routes_per_phrase.limit
                );
                println!(
                    "  phrase_groups:                   {} / {} (max_variants_per_group: {} / {})",
                    report.phrase_groups.used,
                    report.phrase_groups.limit,
                    report.max_variants_per_group.used,
                    report.max_variants_per_group.limit
                );
                println!(
                    "  lexicon_entries:                 {} / {}",
                    report.lexicon_entries.used, report.lexicon_entries.limit
                );
                println!(
                    "  compiled_patterns:               {} / {} (zero_slot={}, slotted={}, max_expansion: {} / {})",
                    report.compiled_patterns.used,
                    report.compiled_patterns.limit,
                    report.compiled_patterns_zero_slot,
                    report.compiled_patterns_slotted,
                    report.max_expansion_per_pattern.used,
                    report.max_expansion_per_pattern.limit
                );
                println!(
                    "  compiled_reads:                  {} / {} (max_expansion: {} / {})",
                    report.compiled_reads.used,
                    report.compiled_reads.limit,
                    report.max_expansion_per_read.used,
                    report.max_expansion_per_read.limit
                );
                println!(
                    "  compiled_selectors:              {} / {} (max_cases: {} / {})",
                    report.compiled_selectors.used,
                    report.compiled_selectors.limit,
                    report.max_cases_per_selector.used,
                    report.max_cases_per_selector.limit
                );
                println!(
                    "  compiled_diagnostics:            {} / {} (capture_first: {} / {}, index_refs: {} / {})",
                    report.compiled_diagnostics.used,
                    report.compiled_diagnostics.limit,
                    report.capture_first_diagnostics.used,
                    report.capture_first_diagnostics.limit,
                    report.diagnostic_index_refs.used,
                    report.diagnostic_index_refs.limit
                );
                println!(
                    "  diagnostic_effective_expansions: total={} (max_per_diagnostic: {} / {})",
                    report.total_effective_diagnostic_variants,
                    report.max_effective_expansion_per_diagnostic.used,
                    report.max_effective_expansion_per_diagnostic.limit
                );
                let rc = &report.runtime_ceilings;
                println!("\nRuntime ceilings (enforced per command, not compile-time totals):");
                println!("  max_input_bytes:                 {}", rc.max_input_bytes);
                println!(
                    "  max_references_per_rule:         {}",
                    rc.max_references_per_rule
                );
                println!(
                    "  max_match_work_per_command:      {}",
                    rc.max_match_work_per_command
                );
                println!(
                    "  max_section_filters:             {}",
                    rc.max_section_filters
                );
                println!(
                    "  max_authored_lines:              {} (max_line_bytes: {})",
                    rc.max_authored_lines, rc.max_authored_line_bytes
                );
                println!(
                    "  max_group_refs_per_template:     {}",
                    rc.max_group_refs_per_template
                );
                println!(
                    "  max_optionals_per_template:      {}",
                    rc.max_optionals_per_template
                );
            }
            ExitCode::SUCCESS
        }
        Err(err) => emit_check_text_error(
            as_json,
            admission_tier,
            "sidecar_compile",
            &err.path,
            err.message,
            Vec::new(),
        ),
    }
}
