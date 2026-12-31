//! CLI integration for single-file `.tbp` v2 adventure packages:
//! `thinkbrain check`, `thinkbrain inspect`, and `thinkbrain play <adventure.tbp>`.

use crate::{output_status, presentation, read_bounded_prefix, text};
use serde::Serialize;
use std::io;
use std::process::ExitCode;
use std::time::{SystemTime, UNIX_EPOCH};
use thinkbrain_core::Session;
use thinkbrain_package::{
    AudioAssetMeta, AudioCueAudit, InventoryEntry, LoadPolicy, LoadedPackage, MAX_ENVELOPE_BYTES,
    PackageAdmissionTier, PackageError, PackageErrorCode, PackageManifest, PackageTrust,
    TrustedKeyRegistry, load_package,
};

const MAX_KEY_REGISTRY_FILE_BYTES: usize = 64 * 1024;

#[derive(Serialize)]
struct PackageErrorOutput {
    valid: bool,
    admission_tier: String,
    code: PackageErrorCode,
    message: String,
}

#[derive(Serialize)]
struct InspectOutput {
    valid: bool,
    package_bytes: usize,
    trust: PackageTrust,
    manifest: PackageManifest,
    free_text_enabled: bool,
    world_bytes: usize,
    grammar_bytes: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    presentation_bytes: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    presentation_scenes: Option<usize>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    audio_assets: Vec<AudioAssetMeta>,
    audio_bytes: usize,
    #[serde(skip_serializing_if = "Option::is_none")]
    audio_cue_audit: Option<AudioCueAudit>,
    inventory: Vec<InventoryEntry>,
}

struct CommonPackageFlags {
    path: String,
    trusted_keys: Option<String>,
    allow_unsigned: bool,
    ignore_expiry: bool,
    as_json: bool,
}

pub fn is_tbp_path(path: &str) -> bool {
    path.get(path.len().saturating_sub(4)..)
        .is_some_and(|s| s.eq_ignore_ascii_case(".tbp"))
}

#[test]
fn package_suffix_handles_unicode_and_short_names() {
    for path in ["", "?", "été", "🦊a", "livre.json"] {
        assert!(!is_tbp_path(path));
    }
    for path in ["été.TBP", "🦊.tbp"] {
        assert!(is_tbp_path(path));
    }
}

fn current_epoch_seconds() -> Option<i64> {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .ok()
        .and_then(|d| i64::try_from(d.as_secs()).ok())
}

fn max_package_tier(admission_tier: &str) -> Result<PackageAdmissionTier, String> {
    match admission_tier {
        "conservative" => Ok(PackageAdmissionTier::Conservative),
        "workshop-large" => Ok(PackageAdmissionTier::WorkshopLarge),
        other => Err(format!(
            "admission profile {other:?} is not supported for .tbp packages; use conservative or workshop-large"
        )),
    }
}

fn build_policy(
    trusted_keys_path: Option<&str>,
    allow_unsigned: bool,
    ignore_expiry: bool,
    admission_tier: &str,
) -> Result<LoadPolicy, PackageError> {
    let max_tier = max_package_tier(admission_tier)
        .map_err(|msg| PackageError::new(PackageErrorCode::AdmissionTierNotAllowed, msg))?;
    let registry = match trusted_keys_path {
        Some(path) => {
            let bytes = read_bounded_prefix(path, MAX_KEY_REGISTRY_FILE_BYTES).map_err(|err| {
                PackageError::new(
                    PackageErrorCode::InvalidKeyRegistry,
                    format!("error reading trusted keys {path}: {err}"),
                )
            })?;
            TrustedKeyRegistry::from_json_bytes(&bytes)?
        }
        None => TrustedKeyRegistry::empty(),
    };
    let mut policy = LoadPolicy::signed_only(registry)
        .with_allow_unsigned(allow_unsigned)
        .with_max_admission_tier(max_tier)
        .with_enforce_expiry(!ignore_expiry);
    if !ignore_expiry {
        policy = policy.with_now_epoch_seconds(current_epoch_seconds());
    }
    Ok(policy)
}

fn read_package_bytes(path: &str) -> Result<Vec<u8>, PackageError> {
    read_bounded_prefix(path, MAX_ENVELOPE_BYTES).map_err(|err| {
        PackageError::new(
            PackageErrorCode::MalformedEnvelope,
            format!("error reading {path}: {err}"),
        )
    })
}

fn parse_common_flags(args: &[String]) -> Result<CommonPackageFlags, String> {
    let Some(path) = args.first() else {
        return Err("missing <adventure.tbp> path".to_owned());
    };
    if path.starts_with("--") {
        return Err(format!("expected <adventure.tbp> path, got {path:?}"));
    }
    let mut trusted_keys: Option<String> = None;
    let mut allow_unsigned = false;
    let mut ignore_expiry = false;
    let mut as_json = false;
    let mut i = 1;
    while i < args.len() {
        match args[i].as_str() {
            "--trusted-keys" => {
                if trusted_keys.is_some() {
                    return Err("--trusted-keys given more than once".to_owned());
                }
                let Some(val) = args.get(i + 1) else {
                    return Err("--trusted-keys requires a path argument".to_owned());
                };
                trusted_keys = Some(val.clone());
                i += 2;
            }
            "--allow-unsigned" if !allow_unsigned => {
                allow_unsigned = true;
                i += 1;
            }
            "--ignore-expiry" if !ignore_expiry => {
                ignore_expiry = true;
                i += 1;
            }
            "--json" if !as_json => {
                as_json = true;
                i += 1;
            }
            other => {
                return Err(format!("unexpected argument {other:?}"));
            }
        }
    }
    Ok(CommonPackageFlags {
        path: path.clone(),
        trusted_keys,
        allow_unsigned,
        ignore_expiry,
        as_json,
    })
}

fn emit_package_error(as_json: bool, admission_tier: &str, err: &PackageError) -> ExitCode {
    if as_json {
        let out = PackageErrorOutput {
            valid: false,
            admission_tier: admission_tier.to_owned(),
            code: err.code,
            message: err.message.clone(),
        };
        println!("{}", serde_json::to_string_pretty(&out).unwrap_or_default());
    } else {
        eprintln!(
            "INVALID PACKAGE [{:?}]: {}",
            err.code,
            presentation::plain(&err.message)
        );
    }
    ExitCode::from(1)
}

fn format_trust_summary(trust: &PackageTrust, manifest: &PackageManifest) -> String {
    match trust {
        PackageTrust::SignedPublisher { key_id, .. } => format!(
            "SIGNED (key_id={}, issued_at={}, expires_at={})",
            presentation::plain(key_id),
            presentation::plain(manifest.issued_at.as_deref().unwrap_or("-")),
            presentation::plain(manifest.expires_at.as_deref().unwrap_or("-")),
        ),
        PackageTrust::UnsignedLocal { .. } => {
            "UNSIGNED LOCAL (explicitly unauthenticated)".to_owned()
        }
    }
}

pub fn cmd_check(args: &[String], admission_tier: &str) -> ExitCode {
    let flags = match parse_common_flags(args) {
        Ok(f) => f,
        Err(err) => {
            eprintln!("error: {err}");
            crate::usage();
            return ExitCode::from(2);
        }
    };
    let policy = match build_policy(
        flags.trusted_keys.as_deref(),
        flags.allow_unsigned,
        flags.ignore_expiry,
        admission_tier,
    ) {
        Ok(p) => p,
        Err(err) => return emit_package_error(flags.as_json, admission_tier, &err),
    };
    let raw = match read_package_bytes(&flags.path) {
        Ok(b) => b,
        Err(err) => return emit_package_error(flags.as_json, admission_tier, &err),
    };
    let loaded = match load_package(&raw, &policy) {
        Ok(l) => l,
        Err(err) => return emit_package_error(flags.as_json, admission_tier, &err),
    };
    let report = match loaded.check_with_report() {
        Ok(r) => r,
        Err(err) => return emit_package_error(flags.as_json, admission_tier, &err),
    };

    if flags.as_json {
        println!(
            "{}",
            serde_json::to_string_pretty(&report).unwrap_or_default()
        );
    } else {
        println!(
            "VALID PACKAGE {} v{} (seq={}, world_id={}, admission={})",
            presentation::plain(&report.manifest.adventure_id),
            presentation::plain(&report.manifest.release_version),
            report.manifest.release_sequence,
            presentation::plain(&report.world_id),
            report.manifest.admission_tier.as_str(),
        );
        println!(
            "  trust:      {}",
            format_trust_summary(&report.trust, &report.manifest)
        );
        println!(
            "  mode:       {}",
            if report.free_text_enabled {
                "free-text + choice (world.json + grammar.json)"
            } else {
                "choice-only (world.json)"
            }
        );
        println!(
            "  payload:    {} bytes (world={} bytes{}{}{})",
            raw.len(),
            report.world_bytes,
            report
                .grammar_bytes
                .map(|g| format!(", grammar={g} bytes"))
                .unwrap_or_default(),
            report
                .presentation_bytes
                .map(|p| format!(
                    ", presentation={p} bytes/{} scene(s)",
                    report.presentation_scenes.unwrap_or(0)
                ))
                .unwrap_or_default(),
            if report.audio_assets.is_empty() {
                String::new()
            } else {
                format!(
                    ", audio={} bytes/{} asset(s)",
                    report.audio_bytes,
                    report.audio_assets.len()
                )
            },
        );
        if let Some(audit) = &report.audio_cue_audit {
            println!(
                "  audio_cues: referenced={}, bundled={}, missing={}, unused={}",
                audit.referenced_ids.len(),
                audit.bundled_ids.len(),
                audit.missing_ids.len(),
                audit.unused_ids.len(),
            );
        }
        if let Some(tr) = &report.text_report {
            println!(
                "  grammar:    schema={}, exact_routes={}/{}, patterns={}/{}, reads={}/{}, diagnostics={}/{}",
                presentation::plain(&tr.schema_version),
                tr.exact_routes.used,
                tr.exact_routes.limit,
                tr.compiled_patterns.used,
                tr.compiled_patterns.limit,
                tr.compiled_reads.used,
                tr.compiled_reads.limit,
                tr.compiled_diagnostics.used,
                tr.compiled_diagnostics.limit,
            );
        }
    }
    ExitCode::SUCCESS
}

pub fn cmd_inspect(args: &[String], admission_tier: &str) -> ExitCode {
    let flags = match parse_common_flags(args) {
        Ok(f) => f,
        Err(err) => {
            eprintln!("error: {err}");
            crate::usage();
            return ExitCode::from(2);
        }
    };
    let policy = match build_policy(
        flags.trusted_keys.as_deref(),
        flags.allow_unsigned,
        flags.ignore_expiry,
        admission_tier,
    ) {
        Ok(p) => p,
        Err(err) => return emit_package_error(flags.as_json, admission_tier, &err),
    };
    let raw = match read_package_bytes(&flags.path) {
        Ok(b) => b,
        Err(err) => return emit_package_error(flags.as_json, admission_tier, &err),
    };
    let loaded: LoadedPackage = match load_package(&raw, &policy) {
        Ok(l) => l,
        Err(err) => return emit_package_error(flags.as_json, admission_tier, &err),
    };

    if flags.as_json {
        let audit = loaded.audio_cue_audit();
        let has_audio_activity =
            !loaded.audio_assets.is_empty() || !audit.referenced_ids.is_empty();
        let out = InspectOutput {
            valid: true,
            package_bytes: raw.len(),
            free_text_enabled: loaded.free_text_enabled(),
            world_bytes: loaded.world_bytes.len(),
            grammar_bytes: loaded.grammar_bytes.as_ref().map(Vec::len),
            presentation_bytes: loaded.presentation_bytes.as_ref().map(Vec::len),
            presentation_scenes: loaded.presentation.as_ref().map(|p| p.scenes.len()),
            audio_bytes: loaded.total_audio_bytes(),
            audio_assets: loaded.audio_assets.clone(),
            audio_cue_audit: has_audio_activity.then_some(audit),
            inventory: loaded.manifest.inventory.clone(),
            trust: loaded.trust,
            manifest: loaded.manifest,
        };
        println!("{}", serde_json::to_string_pretty(&out).unwrap_or_default());
    } else {
        println!(
            "PACKAGE {} v{} (seq={})",
            presentation::plain(&loaded.manifest.adventure_id),
            presentation::plain(&loaded.manifest.release_version),
            loaded.manifest.release_sequence,
        );
        println!(
            "  trust:           {}",
            format_trust_summary(&loaded.trust, &loaded.manifest)
        );
        println!(
            "  admission_tier:  {}",
            loaded.manifest.admission_tier.as_str()
        );
        println!(
            "  mode:            {}",
            if loaded.free_text_enabled() {
                "free-text + choice"
            } else {
                "choice-only"
            }
        );
        println!("  package_bytes:   {}", raw.len());
        println!("  manifest_sha256: {}", loaded.trust.manifest_sha256());
        println!("  payload_sha256:  {}", loaded.trust.payload_sha256());
        println!("\nDisplay:");
        println!(
            "  title:           {}",
            presentation::plain(&loaded.manifest.display.title)
        );
        println!(
            "  publisher:       {}",
            presentation::plain(&loaded.manifest.display.publisher)
        );
        println!(
            "  genre:           {}",
            presentation::plain(&loaded.manifest.display.genre)
        );
        println!(
            "  cover_id:        {}",
            presentation::plain(&loaded.manifest.display.cover_id)
        );
        println!(
            "  summary:         {}",
            presentation::plain(&loaded.manifest.display.summary)
        );
        println!("\nInventory ({}):", loaded.manifest.inventory.len());
        for entry in &loaded.manifest.inventory {
            println!(
                "  {:<16} role={:?}  bytes={:<8}  media_type={}  sha256={}",
                presentation::plain(&entry.path),
                entry.role,
                entry.size_bytes,
                presentation::plain(&entry.media_type),
                entry.sha256,
            );
        }
    }
    ExitCode::SUCCESS
}

pub fn cmd_play_package(args: &[String], admission_tier: &str) -> ExitCode {
    let Some(path) = args.first() else {
        crate::usage();
        return ExitCode::from(2);
    };
    let mut seed: u64 = 0;
    let mut seed_seen = false;
    let mut trusted_keys: Option<String> = None;
    let mut allow_unsigned = false;
    let mut ignore_expiry = false;
    let mut echo_input = false;
    let mut compact = false;

    let mut i = 1;
    while i < args.len() {
        match args[i].as_str() {
            "--seed" => {
                if seed_seen {
                    eprintln!("error: --seed given more than once");
                    return ExitCode::from(2);
                }
                let Some(val) = args.get(i + 1) else {
                    eprintln!("error: --seed requires a u64 argument");
                    return ExitCode::from(2);
                };
                match val.parse::<u64>() {
                    Ok(parsed) => {
                        seed = parsed;
                        seed_seen = true;
                    }
                    Err(_) => {
                        eprintln!("error: invalid u64 seed {val:?}");
                        return ExitCode::from(2);
                    }
                }
                i += 2;
            }
            "--trusted-keys" => {
                if trusted_keys.is_some() {
                    eprintln!("error: --trusted-keys given more than once");
                    return ExitCode::from(2);
                }
                let Some(val) = args.get(i + 1) else {
                    eprintln!("error: --trusted-keys requires a path argument");
                    return ExitCode::from(2);
                };
                trusted_keys = Some(val.clone());
                i += 2;
            }
            "--allow-unsigned" if !allow_unsigned => {
                allow_unsigned = true;
                i += 1;
            }
            "--ignore-expiry" if !ignore_expiry => {
                ignore_expiry = true;
                i += 1;
            }
            "--echo-input" if !echo_input => {
                echo_input = true;
                i += 1;
            }
            "--compact" if !compact => {
                compact = true;
                i += 1;
            }
            other => {
                eprintln!("error: unexpected argument {other:?}");
                crate::usage();
                return ExitCode::from(2);
            }
        }
    }

    let policy = match build_policy(
        trusted_keys.as_deref(),
        allow_unsigned,
        ignore_expiry,
        admission_tier,
    ) {
        Ok(p) => p,
        Err(err) => {
            eprintln!(
                "Package could not be verified [{:?}]: {}",
                err.code,
                presentation::plain(&err.message)
            );
            return ExitCode::FAILURE;
        }
    };
    let raw = match read_package_bytes(path) {
        Ok(b) => b,
        Err(err) => {
            eprintln!(
                "Package could not be read [{:?}]: {}",
                err.code,
                presentation::plain(&err.message)
            );
            return ExitCode::FAILURE;
        }
    };
    let loaded = match load_package(&raw, &policy) {
        Ok(l) => l,
        Err(err) => {
            eprintln!(
                "Package verification failed [{:?}]: {}",
                err.code,
                presentation::plain(&err.message)
            );
            return ExitCode::FAILURE;
        }
    };
    let compiled = match loaded.compile() {
        Ok(c) => c,
        Err(_) => {
            // Do not expose author diagnostics or hidden declarations in player mode.
            eprintln!(
                "Package world could not be prepared. Use `thinkbrain check` for author diagnostics."
            );
            return ExitCode::FAILURE;
        }
    };

    let mut session = Session::new(compiled.world, seed);
    if let Some(adapter) = compiled.adapter {
        output_status(text::play_with_options(
            &mut io::stdin().lock(),
            &mut io::stdout().lock(),
            &mut session,
            &adapter,
            echo_input,
            compact,
        ))
    } else {
        output_status(presentation::play(
            &mut io::stdin().lock(),
            &mut io::stdout().lock(),
            &mut session,
        ))
    }
}
