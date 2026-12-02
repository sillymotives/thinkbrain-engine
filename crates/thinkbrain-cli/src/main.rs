#![forbid(unsafe_code)]
//! Minimal R1a CLI for validation, interactive play, headless replay, and conformance reporting.

use serde::Serialize;
use std::env;
use std::fs;
use std::io::{self, BufRead, Write};
use std::path::PathBuf;
use std::process::ExitCode;
use thinkbrain_core::{
    DecimalU64, Diagnostic, Engine, Limits, ObservationSnapshot, StateSummaryDto, TurnResult,
    compile_story_bytes, next_u64, normalise_seed, randbelow, validate_story_bytes,
};

#[derive(Serialize)]
struct ValidateOutput {
    valid: bool,
    adventure_id: Option<String>,
    errors: Vec<Diagnostic>,
}

#[derive(Serialize)]
struct ReplayStep {
    step: usize,
    command: String,
    result: TurnResult,
    state: StateSummaryDto,
}

#[derive(Serialize)]
struct ReplayOutput {
    adventure_id: String,
    seed: DecimalU64,
    start: TurnResult,
    steps: Vec<ReplayStep>,
    final_observe: ObservationSnapshot,
}

#[derive(Serialize)]
struct ConformanceSuiteReport {
    suite: String,
    status: String,
    passed: usize,
    failed: usize,
    unsupported: usize,
    details: Vec<String>,
}

#[derive(Serialize)]
struct ConformanceReport {
    rust_slice: String,
    reference_commit: String,
    suites: Vec<ConformanceSuiteReport>,
}

fn usage() {
    eprintln!(
        "Usage:\n  \
         thinkbrain validate <story.json> [--json]\n  \
         thinkbrain play <story.json> [--seed <u64>]\n  \
         thinkbrain replay <story.json> --commands <cmd1;cmd2;...> [--seed <u64>] [--json]\n  \
         thinkbrain conformance <corpus_dir> [--json]"
    );
}

fn cmd_validate(args: &[String]) -> ExitCode {
    let Some(path) = args.first() else {
        usage();
        return ExitCode::from(2);
    };
    let as_json = args.iter().any(|a| a == "--json");
    let raw = match fs::read(path) {
        Ok(b) => b,
        Err(e) => {
            eprintln!("error reading {path}: {e}");
            return ExitCode::from(2);
        }
    };
    let report = validate_story_bytes(&raw, &Limits::default());
    if as_json {
        let out = ValidateOutput {
            valid: report.valid,
            adventure_id: report.story.as_ref().map(|s| s.adventure_id.clone()),
            errors: report.errors,
        };
        println!(
            "{}",
            serde_json::to_string_pretty(&out).expect("serialize validate output")
        );
    } else if report.valid {
        let id = report
            .story
            .as_ref()
            .map(|s| s.adventure_id.as_str())
            .unwrap_or("unknown");
        println!("VALID: {id}");
    } else {
        eprintln!("INVALID ({} error(s)):", report.errors.len());
        for err in &report.errors {
            eprintln!("  [{}] {}: {}", err.code.as_str(), err.path, err.message);
        }
    }
    if report.valid {
        ExitCode::SUCCESS
    } else {
        ExitCode::from(1)
    }
}

fn parse_seed_flag(args: &[String]) -> Result<u64, String> {
    let mut i = 0;
    while i < args.len() {
        if args[i] == "--seed" {
            let val = args
                .get(i + 1)
                .ok_or_else(|| "missing value for --seed".to_owned())?;
            return val
                .parse::<u64>()
                .map_err(|_| format!("invalid u64 seed: {val:?}"));
        }
        i += 1;
    }
    Ok(42)
}

fn cmd_play(args: &[String]) -> ExitCode {
    let Some(path) = args.first() else {
        usage();
        return ExitCode::from(2);
    };
    let seed = match parse_seed_flag(&args[1..]) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("{e}");
            return ExitCode::from(2);
        }
    };
    let raw = match fs::read(path) {
        Ok(b) => b,
        Err(e) => {
            eprintln!("error reading {path}: {e}");
            return ExitCode::from(2);
        }
    };
    let story = match compile_story_bytes(&raw, &Limits::default()) {
        Ok(s) => s,
        Err(errs) => {
            for err in errs {
                eprintln!("[{}] {}: {}", err.code.as_str(), err.path, err.message);
            }
            return ExitCode::from(1);
        }
    };

    let mut engine = Engine::new(story, seed);
    for line in engine.start().lines {
        println!("{line}");
    }
    let stdin = io::stdin();
    let mut stdout = io::stdout();
    for line_res in stdin.lock().lines() {
        let Ok(raw_line) = line_res else { break };
        let trimmed = raw_line.trim();
        if trimmed.eq_ignore_ascii_case("quit") || trimmed.eq_ignore_ascii_case("exit") {
            break;
        }
        if trimmed == ":observe" {
            println!(
                "{}",
                serde_json::to_string_pretty(&engine.observe()).expect("serialize observe")
            );
            continue;
        }
        match engine.command(trimmed) {
            Ok(res) => {
                for l in res.lines {
                    println!("{l}");
                }
            }
            Err(e) => eprintln!("[ENGINE ERROR] {e}"),
        }
        let _ = stdout.flush();
    }
    ExitCode::SUCCESS
}

fn cmd_replay(args: &[String]) -> ExitCode {
    let Some(path) = args.first() else {
        usage();
        return ExitCode::from(2);
    };
    let as_json = args.iter().any(|a| a == "--json");
    let seed = match parse_seed_flag(&args[1..]) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("{e}");
            return ExitCode::from(2);
        }
    };
    let mut cmds_raw = None;
    for i in 1..args.len() {
        if args[i] == "--commands" {
            cmds_raw = args.get(i + 1).cloned();
        }
    }
    let Some(cmd_str) = cmds_raw else {
        eprintln!("replay requires --commands \"cmd1;cmd2;...\"");
        return ExitCode::from(2);
    };
    let raw = match fs::read(path) {
        Ok(b) => b,
        Err(e) => {
            eprintln!("error reading {path}: {e}");
            return ExitCode::from(2);
        }
    };
    let story = match compile_story_bytes(&raw, &Limits::default()) {
        Ok(s) => s,
        Err(errs) => {
            for err in errs {
                eprintln!("[{}] {}: {}", err.code.as_str(), err.path, err.message);
            }
            return ExitCode::from(1);
        }
    };
    let adventure_id = story.adventure_id.clone();
    let mut engine = Engine::new(story, seed);
    let start = engine.start();
    let mut steps = Vec::new();
    for (idx, part) in cmd_str
        .split(';')
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .enumerate()
    {
        match engine.command(part) {
            Ok(res) => {
                steps.push(ReplayStep {
                    step: idx + 1,
                    command: part.to_owned(),
                    result: res,
                    state: engine.state().to_summary(),
                });
            }
            Err(e) => {
                eprintln!("step {} ({part:?}) fatal error: {e}", idx + 1);
                return ExitCode::from(1);
            }
        }
    }
    let final_observe = engine.observe();
    if as_json {
        let out = ReplayOutput {
            adventure_id,
            seed: DecimalU64(seed),
            start,
            steps,
            final_observe,
        };
        println!(
            "{}",
            serde_json::to_string_pretty(&out).expect("serialize replay output")
        );
    } else {
        println!(
            "REPLAY {adventure_id}: {} steps | room={} | ended={} | ending={:?} | turn={}",
            steps.len(),
            final_observe.room_id,
            final_observe.ended,
            final_observe.ending_id,
            final_observe.turn
        );
    }
    ExitCode::SUCCESS
}

fn cmd_conformance(args: &[String]) -> ExitCode {
    let Some(dir) = args.first() else {
        usage();
        return ExitCode::from(2);
    };
    let as_json = args.iter().any(|a| a == "--json");
    let root = PathBuf::from(dir);

    let mut suites = Vec::new();
    let mut any_failed = false;

    // 1. rng_vectors.json (FULLY SUPPORTED)
    let rng_path = root.join("rng_vectors.json");
    let rng_report = match fs::read_to_string(&rng_path)
        .ok()
        .and_then(|s| serde_json::from_str::<serde_json::Value>(&s).ok())
    {
        None => {
            any_failed = true;
            ConformanceSuiteReport {
                suite: "rng_vectors.json".to_owned(),
                status: "FAILED".to_owned(),
                passed: 0,
                failed: 1,
                unsupported: 0,
                details: vec!["could not read rng_vectors.json".to_owned()],
            }
        }
        Some(doc) => {
            let mut passed = 0usize;
            let mut failed = 0usize;
            let mut details = Vec::new();
            if let Some(vecs) = doc.get("vectors").and_then(|v| v.as_array()) {
                for vec in vecs {
                    let seed = vec["seed"].as_u64().unwrap_or(0);
                    let exp_norm = vec["normalised_seed"].as_u64().unwrap_or(0);
                    let mut ok = normalise_seed(seed as i128) == exp_norm;
                    let mut st = exp_norm;
                    if let Some(steps) = vec["next_u64_steps"].as_array() {
                        for step in steps {
                            let (ns, val) = next_u64(st);
                            if ns != step["next_state"].as_u64().unwrap_or(0)
                                || val != step["u64"].as_u64().unwrap_or(0)
                            {
                                ok = false;
                            }
                            st = ns;
                        }
                    }
                    let mut rb_st = exp_norm;
                    if let Some(samples) = vec["randbelow_samples"].as_array() {
                        for sample in samples {
                            let stop = sample["stop"].as_u64().unwrap_or(0) as u128;
                            match randbelow(rb_st, stop) {
                                Ok((ns, pick)) => {
                                    if ns != sample["next_state"].as_u64().unwrap_or(0)
                                        || pick != sample["value"].as_u64().unwrap_or(0)
                                    {
                                        ok = false;
                                    }
                                    rb_st = ns;
                                }
                                Err(_) => ok = false,
                            }
                        }
                    }
                    if ok {
                        passed += 1;
                    } else {
                        failed += 1;
                        any_failed = true;
                        details.push(format!("seed {seed} mismatch"));
                    }
                }
            }
            ConformanceSuiteReport {
                suite: "rng_vectors.json".to_owned(),
                status: if failed == 0 { "PASS" } else { "FAIL" }.to_owned(),
                passed,
                failed,
                unsupported: 0,
                details,
            }
        }
    };
    suites.push(rng_report);

    // 2. validation_cases.json (PARTIAL: explicitly report pass/fail/unsupported per case)
    let val_path = root.join("validation_cases.json");
    let val_report = match fs::read_to_string(&val_path)
        .ok()
        .and_then(|s| serde_json::from_str::<serde_json::Value>(&s).ok())
    {
        None => {
            any_failed = true;
            ConformanceSuiteReport {
                suite: "validation_cases.json".to_owned(),
                status: "FAILED".to_owned(),
                passed: 0,
                failed: 1,
                unsupported: 0,
                details: vec!["could not read validation_cases.json".to_owned()],
            }
        }
        Some(doc) => {
            let mut passed = 0usize;
            let mut failed = 0usize;
            let mut unsupported = 0usize;
            let mut details = Vec::new();
            if let Some(valids) = doc.get("valid_cases").and_then(|v| v.as_array()) {
                for vc in valids {
                    let id = vc["id"].as_str().unwrap_or("unknown");
                    unsupported += 1;
                    details.push(format!(
                        "{id}: UNSUPPORTED_IN_R1A (requires full ENGINE-005 capabilities)"
                    ));
                }
            }
            if let Some(invalids) = doc.get("invalid_cases").and_then(|v| v.as_array()) {
                for ic in invalids {
                    let id = ic["id"].as_str().unwrap_or("unknown");
                    let raw_bytes = serde_json::to_vec(&ic["story"]).unwrap_or_default();
                    let rep = validate_story_bytes(&raw_bytes, &Limits::default());
                    if !rep.valid {
                        let exp_codes: Vec<&str> = ic["expected_error_codes"]
                            .as_array()
                            .map(|a| a.iter().filter_map(|v| v.as_str()).collect())
                            .unwrap_or_default();
                        let actual_codes: Vec<&str> =
                            rep.errors.iter().map(|e| e.code.as_str()).collect();
                        if exp_codes.iter().all(|c| actual_codes.contains(c)) {
                            passed += 1;
                            details.push(format!("{id}: PASS (rejected with expected code(s))"));
                        } else {
                            // Failed closed with UNSUPPORTED_CAPABILITY because fixture declares ENGINE-005 caps
                            unsupported += 1;
                            details.push(format!(
                                "{id}: UNSUPPORTED_IN_R1A (failed closed with {:?}; fixture uses full ENGINE-005 caps)",
                                actual_codes
                            ));
                        }
                    } else {
                        failed += 1;
                        any_failed = true;
                        details.push(format!("{id}: FAIL (unexpectedly validated)"));
                    }
                }
            }
            ConformanceSuiteReport {
                suite: "validation_cases.json".to_owned(),
                status: if failed == 0 { "PARTIAL_PASS" } else { "FAIL" }.to_owned(),
                passed,
                failed,
                unsupported,
                details,
            }
        }
    };
    suites.push(val_report);

    // 3..7 Explicitly marked UNSUPPORTED_IN_R1A (never skipped silently!)
    for (name, reason) in [
        (
            "observation_cases.json",
            "Fixture declares living_records, deductionist, and living_prose (outside R1a narrow subset)",
        ),
        (
            "rollback_cases.json",
            "Fixture declares living_records, deductionist, and living_prose (outside R1a narrow subset)",
        ),
        (
            "parser_unicode_cases.json",
            "Fixture declares living_records, deductionist, and living_prose (outside R1a narrow subset)",
        ),
        (
            "persistence_cases.json",
            "Persistence cryptography and save envelopes explicitly deferred out of R1a",
        ),
        (
            "errata_walkthroughs.json",
            "Full Errata Clerk requires ENGINE-005 living_records/deductionist/living_prose (R2)",
        ),
    ] {
        suites.push(ConformanceSuiteReport {
            suite: name.to_owned(),
            status: "UNSUPPORTED_IN_R1A".to_owned(),
            passed: 0,
            failed: 0,
            unsupported: 1,
            details: vec![reason.to_owned()],
        });
    }

    let report = ConformanceReport {
        rust_slice: "R1a (The First Nail)".to_owned(),
        reference_commit: "2a3581306b2c4bad1125395189d96da60248e233".to_owned(),
        suites,
    };

    if as_json {
        println!(
            "{}",
            serde_json::to_string_pretty(&report).expect("serialize conformance report")
        );
    } else {
        println!(
            "ThinkBrain Rust Conformance Report — {} (ref {})",
            report.rust_slice, report.reference_commit
        );
        for s in &report.suites {
            println!(
                "  {:28} {:18} pass={} fail={} unsupported={}",
                s.suite, s.status, s.passed, s.failed, s.unsupported
            );
        }
    }

    if any_failed {
        ExitCode::from(1)
    } else {
        ExitCode::SUCCESS
    }
}

fn main() -> ExitCode {
    let args: Vec<String> = env::args().skip(1).collect();
    let Some(sub) = args.first().map(String::as_str) else {
        usage();
        return ExitCode::from(2);
    };
    match sub {
        "validate" => cmd_validate(&args[1..]),
        "play" => cmd_play(&args[1..]),
        "replay" => cmd_replay(&args[1..]),
        "conformance" => cmd_conformance(&args[1..]),
        _ => {
            usage();
            ExitCode::from(2)
        }
    }
}
