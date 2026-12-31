// ThinkBrain Studio · MPL-2.0. Single-threaded, synchronous browser WASM bridge.
//
// Wire framing returned by `process(header)`:
//   byte 0 == 0x00 -> OK payload (UTF-8 JSON or raw .tbp ZIP bytes for op == "save")
//   byte 0 == 0x01 -> UTF-8 JSON error payload `{"error": "..."}`
#![deny(unsafe_code)]

use serde_json::{Value, json};
use std::cell::RefCell;
use std::collections::BTreeMap;
use thinkbrain_core::{Event, MediaCue, Session, StepOutcome};
use thinkbrain_package::{
    AudioAssetSpec, AudioFormat, LoadPolicy, MAX_AUDIO_ASSETS, MAX_TOTAL_AUDIO_BYTES, PackSpec,
    PackageAdmissionTier, PackageTrust, TrustedKeyRegistry, is_valid_audio_asset_id, load_package,
    pack_unsigned, validate_audio_bytes,
};
use thinkbrain_text::Adapter;

const STATUS_OK: u8 = 0x00;
const STATUS_ERR: u8 = 0x01;

type Game = (Session, Option<Adapter>);

#[derive(Clone)]
struct StoredAudio {
    asset_id: String,
    display_name: String,
    media_type: String,
    bytes: Vec<u8>,
    duration_ms: u64,
    sample_rate: u32,
    channels: u16,
}

impl StoredAudio {
    fn to_json(&self) -> Value {
        json!({
            "asset_id": self.asset_id,
            "name": self.display_name,
            "media_type": self.media_type,
            "size_bytes": self.bytes.len(),
            "duration_ms": self.duration_ms,
            "sample_rate": self.sample_rate,
            "channels": self.channels,
        })
    }
}

thread_local! {
    static BUFFER: RefCell<Vec<u8>> = const { RefCell::new(Vec::new()) };
    static GAME: RefCell<Option<Game>> = const { RefCell::new(None) };
    static AUDIO_STORE: RefCell<BTreeMap<String, StoredAudio>> = const { RefCell::new(BTreeMap::new()) };
}

fn audio_catalog_json() -> Value {
    AUDIO_STORE.with_borrow(|store| {
        let assets: Vec<Value> = store.values().map(StoredAudio::to_json).collect();
        let used_bytes: usize = store.values().map(|a| a.bytes.len()).sum();
        json!({
            "audio_assets": assets,
            "audio_budget": {
                "used_bytes": used_bytes,
                "max_bytes": MAX_TOTAL_AUDIO_BYTES,
                "count": store.len(),
                "max_count": MAX_AUDIO_ASSETS,
            }
        })
    })
}

fn media_cues_json(cues: &[MediaCue]) -> Vec<Value> {
    cues.iter()
        .map(|c| {
            json!({
                "order": c.order,
                "asset_id": c.asset_id,
                "channel": c.channel.as_str(),
                "alt_text": c.alt_text,
            })
        })
        .collect()
}

fn humanize_asset_id(id: &str) -> String {
    id.split(['_', '-'])
        .filter(|s| !s.is_empty())
        .map(|part| {
            let mut chars = part.chars();
            match chars.next() {
                Some(first) => first.to_uppercase().collect::<String>() + chars.as_str(),
                None => String::new(),
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

// Export a distinct symbol to this isolated, single-module WebAssembly host.
#[allow(unsafe_code)]
#[cfg_attr(target_arch = "wasm32", unsafe(no_mangle))]
pub extern "C" fn prepare(size: usize) -> *mut u8 {
    BUFFER.with_borrow_mut(|v| {
        v.resize(size, 0);
        v.as_mut_ptr()
    })
}

// Export a distinct symbol to this isolated, single-module WebAssembly host.
#[allow(unsafe_code)]
#[cfg_attr(target_arch = "wasm32", unsafe(no_mangle))]
pub extern "C" fn length() -> usize {
    BUFFER.with_borrow(|v| v.len())
}

// Export a distinct symbol to this isolated, single-module WebAssembly host.
#[allow(unsafe_code)]
#[cfg_attr(target_arch = "wasm32", unsafe(no_mangle))]
pub extern "C" fn process(header: usize) -> *const u8 {
    BUFFER.with_borrow_mut(|v| {
        let framed = frame_response(run(&v[..header], &v[header..]));
        *v = framed;
        v.as_ptr()
    })
}

fn frame_response(result: Result<Vec<u8>, Box<dyn std::error::Error>>) -> Vec<u8> {
    match result {
        Ok(bytes) => {
            let mut out = Vec::with_capacity(1 + bytes.len());
            out.push(STATUS_OK);
            out.extend_from_slice(&bytes);
            out
        }
        Err(err) => {
            let body = json!({ "error": err.to_string() }).to_string().into_bytes();
            let mut out = Vec::with_capacity(1 + body.len());
            out.push(STATUS_ERR);
            out.extend_from_slice(&body);
            out
        }
    }
}

fn run(header: &[u8], raw: &[u8]) -> Result<Vec<u8>, Box<dyn std::error::Error>> {
    let req: Value = serde_json::from_slice(header)?;
    let get = |k: &str| req[k].as_str().unwrap_or("");
    let op = get("op");
    if op == "close" {
        GAME.set(None);
        return Ok(b"{}".to_vec());
    }
    if op == "play_debug" {
        return GAME.with_borrow(|game| {
            let (session, _) = game.as_ref().ok_or("Start the playtest again.")?;
            Ok(serde_json::to_vec(&session.inspect_debug())?)
        });
    }
    if op == "play_checkpoint" {
        return GAME.with_borrow(|game| {
            let (session, _) = game.as_ref().ok_or("Start the playtest again.")?;
            let snapshot = session.export_snapshot_json()?;
            Ok(serde_json::to_vec(&json!({
                "step": session.step_count().to_string(),
                "snapshot": snapshot,
            }))?)
        });
    }
    if op == "play_restore" {
        return GAME.with_borrow_mut(|game| {
            let (session, _) = game.as_mut().ok_or("Start the playtest again.")?;
            session
                .restore_snapshot_bytes(raw)
                .map_err(|e| format!("Could not restore checkpoint: {e}"))?;
            Ok(serde_json::to_vec(&json!({
                "lines": [format!("Restored test checkpoint (Turn {}).", session.step_count())],
                "media_cues": [],
                "view": session.observe()?,
            }))?)
        });
    }
    if op == "audio_clear" {
        AUDIO_STORE.with_borrow_mut(|store| store.clear());
        return Ok(serde_json::to_vec(&audio_catalog_json())?);
    }
    if op == "audio_list" {
        return Ok(serde_json::to_vec(&audio_catalog_json())?);
    }
    if op == "audio_bytes" {
        let id = get("id");
        return AUDIO_STORE.with_borrow(|store| {
            store
                .get(id)
                .map(|a| a.bytes.clone())
                .ok_or_else(|| format!("Audio asset '{id}' not found").into())
        });
    }
    if op == "audio_rename" {
        let id = get("id");
        let name = get("name").trim();
        if name.is_empty() || name.len() > 80 {
            return Err("Recording name must be between 1 and 80 characters.".into());
        }
        AUDIO_STORE.with_borrow_mut(|store| -> Result<(), Box<dyn std::error::Error>> {
            let entry = store
                .get_mut(id)
                .ok_or_else(|| format!("Audio asset '{id}' not found"))?;
            entry.display_name = name.to_string();
            Ok(())
        })?;
        return Ok(serde_json::to_vec(&audio_catalog_json())?);
    }
    if op == "audio_delete" {
        let id = get("id");
        AUDIO_STORE.with_borrow_mut(|store| {
            store.remove(id);
        });
        return Ok(serde_json::to_vec(&audio_catalog_json())?);
    }
    if op == "audio_put" {
        let id = get("id").trim();
        if !is_valid_audio_asset_id(id) {
            return Err("Invalid asset_id (use lowercase letters, digits, _ or -; max 64 chars).".into());
        }
        let media_type = get("media_type");
        let format = AudioFormat::from_media_type(media_type)?;
        let path = format!("audio/{id}.{}", format.extension());
        let info = validate_audio_bytes(format, raw, &path)?;
        let display_name = {
            let raw_name = get("name").trim();
            if raw_name.is_empty() {
                humanize_asset_id(id)
            } else {
                raw_name.chars().take(80).collect()
            }
        };
        AUDIO_STORE.with_borrow_mut(|store| -> Result<(), Box<dyn std::error::Error>> {
            let replacing = store.contains_key(id);
            if !replacing && store.len() >= MAX_AUDIO_ASSETS {
                return Err(format!("Audio library exceeds {MAX_AUDIO_ASSETS} assets.").into());
            }
            let existing_other_bytes: usize = store
                .iter()
                .filter(|(k, _)| k.as_str() != id)
                .map(|(_, v)| v.bytes.len())
                .sum();
            let next_total = existing_other_bytes
                .checked_add(raw.len())
                .ok_or("Audio budget overflow")?;
            if next_total > MAX_TOTAL_AUDIO_BYTES {
                return Err(format!(
                    "Aggregate audio size ({next_total} B) exceeds package budget ({MAX_TOTAL_AUDIO_BYTES} B)."
                )
                .into());
            }
            store.insert(
                id.to_string(),
                StoredAudio {
                    asset_id: id.to_string(),
                    display_name,
                    media_type: media_type.to_string(),
                    bytes: raw.to_vec(),
                    duration_ms: info.duration_ms,
                    sample_rate: info.sample_rate,
                    channels: info.channels,
                },
            );
            Ok(())
        })?;
        return Ok(serde_json::to_vec(&audio_catalog_json())?);
    }
    if op == "turn" {
        return GAME.with_borrow_mut(|game| {
            let (session, adapter) = game.as_mut().ok_or("Start the playtest again.")?;
            let (lines, cues) = if let Some(cmd) = req["input"].as_str() {
                let turn = adapter
                    .as_ref()
                    .ok_or("No grammar")?
                    .execute_turn(session, cmd);
                (turn.lines, turn.media_cues)
            } else {
                let obs = session.observe()?;
                let act = obs
                    .affordances
                    .get(req["index"].as_u64().ok_or("Select a choice")? as usize)
                    .ok_or("Choice unavailable")?;
                match session.step(Event::PlayerAction {
                    action_id: act.action_id.clone(),
                    bindings: act.bindings.clone(),
                }) {
                    StepOutcome::Committed {
                        narrative,
                        media_cues,
                        ..
                    } => (narrative, media_cues),
                    StepOutcome::Refused(r) => (vec![r.message], Vec::new()),
                    StepOutcome::BudgetExceeded { message } => (vec![message], Vec::new()),
                }
            };
            Ok(serde_json::to_vec(&json!({
                "lines": lines,
                "media_cues": media_cues_json(&cues),
                "view": session.observe()?,
            }))?)
        });
    }

    let mut policy = LoadPolicy::signed_only(TrustedKeyRegistry::empty());
    policy.allow_unsigned = true;
    policy.now_epoch_seconds = Some(req["now"].as_i64().ok_or("Clock unavailable")?);
    policy.max_admission_tier = PackageAdmissionTier::WorkshopLarge;

    if op == "open" {
        if !get("registry").is_empty() {
            policy.trusted_keys = TrustedKeyRegistry::from_json_bytes(get("registry").as_bytes())?;
        }
        let pkg = load_package(raw, &policy)?;
        pkg.compile()?;
        let verified_key_id = match &pkg.trust {
            PackageTrust::SignedPublisher { key_id, .. } => Some(key_id.as_str()),
            PackageTrust::UnsignedLocal { .. } => None,
        };
        let mut loaded_audio = BTreeMap::new();
        for meta in pkg.audio_assets() {
            let bytes = pkg
                .read_audio_asset(&meta.asset_id)?
                .ok_or_else(|| format!("Missing verified audio asset '{}'", meta.asset_id))?;
            loaded_audio.insert(
                meta.asset_id.clone(),
                StoredAudio {
                    display_name: humanize_asset_id(&meta.asset_id),
                    asset_id: meta.asset_id.clone(),
                    media_type: meta.media_type.clone(),
                    bytes,
                    duration_ms: meta.duration_ms,
                    sample_rate: meta.sample_rate,
                    channels: meta.channels,
                },
            );
        }
        AUDIO_STORE.set(loaded_audio);
        let audio_state = audio_catalog_json();
        return Ok(serde_json::to_vec(&json!({
            "presentation": pkg.presentation_bytes.as_deref().map(std::str::from_utf8).transpose()?,
            "manifest": pkg.manifest,
            "signed": pkg.trust.is_signed(),
            "verified_key_id": verified_key_id,
            "world": std::str::from_utf8(&pkg.world_bytes)?,
            "grammar": pkg.grammar_bytes.as_deref().map(std::str::from_utf8).transpose()?,
            "audio_assets": audio_state["audio_assets"],
            "audio_budget": audio_state["audio_budget"],
        }))?);
    }

    let stored_audio: Vec<StoredAudio> = AUDIO_STORE.with_borrow(|store| store.values().cloned().collect());
    let audio_specs: Vec<AudioAssetSpec<'_>> = stored_audio
        .iter()
        .map(|a| AudioAssetSpec {
            asset_id: &a.asset_id,
            media_type: &a.media_type,
            bytes: &a.bytes,
        })
        .collect();
    let bytes = pack_unsigned(&PackSpec {
        adventure_id: get("id"),
        release_version: get("version"),
        release_sequence: u32::try_from(req["seq"].as_u64().ok_or("Invalid sequence")?)?,
        admission_tier: PackageAdmissionTier::parse(get("tier"))?,
        title: get("title"),
        publisher: get("publisher"),
        genre: get("genre"),
        summary: get("summary"),
        cover_id: get("cover"),
        world_bytes: raw,
        grammar_bytes: req["grammar"].as_str().map(str::as_bytes),
        presentation_bytes: req["presentation"].as_str().map(str::as_bytes),
        audio_assets: &audio_specs,
    })?;
    let pkg = load_package(&bytes, &policy)?;
    let compiled = pkg.compile()?;
    if op == "save" {
        return Ok(bytes);
    }
    if op == "play" {
        let session = Session::new(compiled.world, 42);
        let response = serde_json::to_vec(&json!({
            "view": session.observe()?,
            "lines": compiled.adapter.as_ref().map(|a| a.opening_lines()).unwrap_or_default(),
        }))?;
        GAME.set(Some((session, compiled.adapter)));
        return Ok(response);
    }
    if op == "test_phrase" {
        let phrase = get("input");
        let mut session = Session::new(compiled.world, 42);
        let adapter = compiled
            .adapter
            .as_ref()
            .ok_or("No text grammar is enabled for this adventure.")?;
        let turn = adapter.execute_turn(&mut session, phrase);
        return Ok(serde_json::to_vec(&json!({
            "outcome": format!("{:?}", turn.outcome),
            "lines": turn.lines,
            "media_cues": media_cues_json(&turn.media_cues),
            "step": session.step_count().to_string(),
        }))?);
    }
    let audio_audit = pkg.audio_cue_audit();
    let audio_bytes: usize = pkg.audio_assets().iter().map(|a| a.size_bytes).sum();
    let world_digest = Session::new(compiled.world, 42).inspect_debug().world_digest;
    Ok(serde_json::to_vec(&json!({
        "bytes": bytes.len(),
        "manifest": pkg.manifest,
        "world_digest": world_digest,
        "world_bytes": pkg.world_bytes.len(),
        "grammar_bytes": pkg.grammar_bytes.as_ref().map(Vec::len),
        "audio_bytes": audio_bytes,
        "audio_cue_audit": {
            "referenced_ids": audio_audit.referenced_ids,
            "bundled_ids": audio_audit.bundled_ids,
            "missing_ids": audio_audit.missing_ids,
            "unused_ids": audio_audit.unused_ids,
        },
    }))?)
}

#[cfg(test)]
mod tests {
    use super::*;

    const LOCKED_DOOR: &[u8] = include_bytes!("../../../fixtures/scenarios/locked_door.json");

    #[test]
    fn framed_bridge_round_trips_clean_presentation_v1_and_errors() {
        let pres = r#"{"schema_version":1,"scenes":{"cell":{"art":"preset:orbital-airlock_7"}}}"#;
        let save_hdr = serde_json::to_vec(&json!({
            "op": "save",
            "now": 1_797_500_000i64,
            "id": "locked-door",
            "version": "0.1.0",
            "seq": 1,
            "tier": "conservative",
            "title": "Locked Door",
            "publisher": "Local author",
            "genre": "Puzzle",
            "summary": "Clean presentation v1 test.",
            "cover": "LOCAL_IMPORT",
            "presentation": pres,
        }))
        .unwrap();
        let saved = frame_response(run(&save_hdr, LOCKED_DOOR));
        assert_eq!(saved[0], STATUS_OK);
        let tbp_bytes = &saved[1..];
        assert_eq!(&tbp_bytes[..4], b"PK\x03\x04");

        let open_hdr = serde_json::to_vec(&json!({
            "op": "open",
            "now": 1_797_500_000i64,
            "registry": "",
        }))
        .unwrap();
        let opened = frame_response(run(&open_hdr, tbp_bytes));
        assert_eq!(opened[0], STATUS_OK);
        let resp: Value = serde_json::from_slice(&opened[1..]).unwrap();
        assert_eq!(resp["signed"], false);
        assert_eq!(resp["presentation"], pres);

        // Legacy Studio 0.4 prototype presentation schema fails with STATUS_ERR
        let bad_hdr = serde_json::to_vec(&json!({
            "op": "check",
            "now": 1_797_500_000i64,
            "id": "locked-door",
            "version": "0.1.0",
            "seq": 1,
            "tier": "conservative",
            "title": "Locked Door",
            "publisher": "Local author",
            "genre": "Puzzle",
            "summary": "Legacy schema must fail.",
            "cover": "LOCAL_IMPORT",
            "presentation": r#"{"version":1,"rooms":{"cell":"tavern"}}"#,
        }))
        .unwrap();
        let err_frame = frame_response(run(&bad_hdr, LOCKED_DOOR));
        assert_eq!(err_frame[0], STATUS_ERR);
        let err_json: Value = serde_json::from_slice(&err_frame[1..]).unwrap();
        assert!(
            err_json["error"]
                .as_str()
                .unwrap()
                .contains("InvalidPresentation")
        );
    }

    #[test]
    fn audio_assets_round_trip_byte_for_byte_with_replace_delete_and_validation() {
        fn make_wav(samples: &[i16]) -> Vec<u8> {
            let data_len = (samples.len() * 2) as u32;
            let mut out = Vec::with_capacity(44 + data_len as usize);
            out.extend_from_slice(b"RIFF");
            out.extend_from_slice(&(36 + data_len).to_le_bytes());
            out.extend_from_slice(b"WAVE");
            out.extend_from_slice(b"fmt ");
            out.extend_from_slice(&16u32.to_le_bytes());
            out.extend_from_slice(&1u16.to_le_bytes());
            out.extend_from_slice(&1u16.to_le_bytes());
            out.extend_from_slice(&16_000u32.to_le_bytes());
            out.extend_from_slice(&32_000u32.to_le_bytes());
            out.extend_from_slice(&2u16.to_le_bytes());
            out.extend_from_slice(&16u16.to_le_bytes());
            out.extend_from_slice(b"data");
            out.extend_from_slice(&data_len.to_le_bytes());
            for &s in samples {
                out.extend_from_slice(&s.to_le_bytes());
            }
            out
        }

        let wav_a = make_wav(&vec![1234i16; 1600]);
        let wav_b = make_wav(&vec![-2345i16; 3200]);

        let clear_hdr = serde_json::to_vec(&json!({"op": "audio_clear"})).unwrap();
        assert_eq!(frame_response(run(&clear_hdr, &[]))[0], STATUS_OK);

        // Reject malformed audio bytes cleanly.
        let bad_put = serde_json::to_vec(&json!({
            "op": "audio_put",
            "id": "bad_clip",
            "media_type": "audio/wav",
            "name": "Bad Clip"
        }))
        .unwrap();
        assert_eq!(frame_response(run(&bad_put, b"not a wav file"))[0], STATUS_ERR);

        // Import valid WAV asset and save .tbp.
        let put_hdr = serde_json::to_vec(&json!({
            "op": "audio_put",
            "id": "wednesday_tape",
            "media_type": "audio/wav",
            "name": "Wednesday Tape"
        }))
        .unwrap();
        let put_res = frame_response(run(&put_hdr, &wav_a));
        assert_eq!(put_res[0], STATUS_OK);
        let put_json: Value = serde_json::from_slice(&put_res[1..]).unwrap();
        assert_eq!(put_json["audio_assets"].as_array().unwrap().len(), 1);
        assert_eq!(put_json["audio_budget"]["used_bytes"], wav_a.len());

        let save_hdr = serde_json::to_vec(&json!({
            "op": "save",
            "now": 1_797_500_000i64,
            "id": "locked-door",
            "version": "0.1.0",
            "seq": 1,
            "tier": "conservative",
            "title": "Locked Door Audio",
            "publisher": "Local author",
            "genre": "Puzzle",
            "summary": "Audio round-trip test.",
            "cover": "LOCAL_IMPORT",
        }))
        .unwrap();
        let saved = frame_response(run(&save_hdr, LOCKED_DOOR));
        assert_eq!(saved[0], STATUS_OK);
        let tbp_v1 = saved[1..].to_vec();

        // Clear store, reopen .tbp, verify exact byte-for-byte restoration, then re-save.
        assert_eq!(frame_response(run(&clear_hdr, &[]))[0], STATUS_OK);
        let open_hdr = serde_json::to_vec(&json!({
            "op": "open",
            "now": 1_797_500_000i64,
            "registry": "",
        }))
        .unwrap();
        let opened = frame_response(run(&open_hdr, &tbp_v1));
        assert_eq!(opened[0], STATUS_OK);
        let opened_json: Value = serde_json::from_slice(&opened[1..]).unwrap();
        assert_eq!(opened_json["audio_assets"].as_array().unwrap().len(), 1);
        assert_eq!(opened_json["audio_assets"][0]["asset_id"], "wednesday_tape");

        let bytes_hdr = serde_json::to_vec(&json!({"op": "audio_bytes", "id": "wednesday_tape"})).unwrap();
        let fetched = frame_response(run(&bytes_hdr, &[]));
        assert_eq!(fetched[0], STATUS_OK);
        assert_eq!(&fetched[1..], wav_a.as_slice());

        // Replace in-place preserving asset_id, then delete cleanly.
        let replaced = frame_response(run(&put_hdr, &wav_b));
        assert_eq!(replaced[0], STATUS_OK);
        let fetched_b = frame_response(run(&bytes_hdr, &[]));
        assert_eq!(&fetched_b[1..], wav_b.as_slice());

        let del_hdr = serde_json::to_vec(&json!({"op": "audio_delete", "id": "wednesday_tape"})).unwrap();
        let del_res = frame_response(run(&del_hdr, &[]));
        assert_eq!(del_res[0], STATUS_OK);
        let del_json: Value = serde_json::from_slice(&del_res[1..]).unwrap();
        assert_eq!(del_json["audio_assets"].as_array().unwrap().len(), 0);
        assert_eq!(del_json["audio_budget"]["used_bytes"], 0);
    }

    #[test]
    fn test_phrase_evaluates_live_grammar_without_mutating_game() {
        let locked_grammar = include_str!("../../../studio/locked_door.grammar.json");
        let clear_hdr = serde_json::to_vec(&json!({"op": "audio_clear"})).unwrap();
        assert_eq!(frame_response(run(&clear_hdr, &[]))[0], STATUS_OK);

        let hdr = serde_json::to_vec(&json!({
            "op": "test_phrase",
            "now": 1_797_500_000i64,
            "id": "locked-door",
            "version": "0.1.0",
            "seq": 1,
            "tier": "conservative",
            "title": "Locked Door",
            "publisher": "Local author",
            "genre": "Puzzle",
            "summary": "Parser test.",
            "cover": "LOCAL_IMPORT",
            "grammar": locked_grammar,
            "input": "take key",
        }))
        .unwrap();
        let res = frame_response(run(&hdr, LOCKED_DOOR));
        assert_eq!(res[0], STATUS_OK);
        let parsed: Value = serde_json::from_slice(&res[1..]).unwrap();
        assert_eq!(parsed["outcome"], "Committed");
        assert_eq!(parsed["step"], "1");

        let unknown_hdr = serde_json::to_vec(&json!({
            "op": "test_phrase",
            "now": 1_797_500_000i64,
            "id": "locked-door",
            "version": "0.1.0",
            "seq": 1,
            "tier": "conservative",
            "title": "Locked Door",
            "publisher": "Local author",
            "genre": "Puzzle",
            "summary": "Parser test.",
            "cover": "LOCAL_IMPORT",
            "grammar": locked_grammar,
            "input": "dance wildly",
        }))
        .unwrap();
        let unknown = frame_response(run(&unknown_hdr, LOCKED_DOOR));
        assert_eq!(unknown[0], STATUS_OK);
        let unknown_json: Value = serde_json::from_slice(&unknown[1..]).unwrap();
        assert_eq!(unknown_json["outcome"], "Unknown");
        assert_eq!(unknown_json["step"], "0");
    }

    #[test]
    fn playtest_debug_inspect_checkpoint_restore_and_check_audit() {
        let clear_hdr = serde_json::to_vec(&json!({"op": "audio_clear"})).unwrap();
        assert_eq!(frame_response(run(&clear_hdr, &[]))[0], STATUS_OK);

        let base_req = |op: &str| {
            serde_json::to_vec(&json!({
                "op": op,
                "now": 1_797_500_000i64,
                "id": "locked-door",
                "version": "0.1.0",
                "seq": 1,
                "tier": "conservative",
                "title": "Locked Door",
                "publisher": "Local author",
                "genre": "Puzzle",
                "summary": "Debug & checkpoint test.",
                "cover": "LOCAL_IMPORT",
            }))
            .unwrap()
        };

        // Check returns world_digest and audio_cue_audit
        let chk = frame_response(run(&base_req("check"), LOCKED_DOOR));
        assert_eq!(chk[0], STATUS_OK);
        let chk_json: Value = serde_json::from_slice(&chk[1..]).unwrap();
        assert_eq!(chk_json["world_digest"].as_str().unwrap().len(), 64);
        assert!(chk_json["audio_cue_audit"]["missing_ids"].is_array());

        // Play -> turn 1 -> save checkpoint -> turn 2 -> restore checkpoint -> back to turn 1!
        let play = frame_response(run(&base_req("play"), LOCKED_DOOR));
        assert_eq!(play[0], STATUS_OK);
        let turn1 = frame_response(run(&serde_json::to_vec(&json!({"op": "turn", "index": 0})).unwrap(), &[]));
        assert_eq!(turn1[0], STATUS_OK);

        let dbg1 = frame_response(run(&serde_json::to_vec(&json!({"op": "play_debug"})).unwrap(), &[]));
        assert_eq!(dbg1[0], STATUS_OK);
        let dbg1_json: Value = serde_json::from_slice(&dbg1[1..]).unwrap();
        assert_eq!(dbg1_json["step"], "1");

        let cp = frame_response(run(&serde_json::to_vec(&json!({"op": "play_checkpoint"})).unwrap(), &[]));
        assert_eq!(cp[0], STATUS_OK);
        let cp_json: Value = serde_json::from_slice(&cp[1..]).unwrap();
        let snap_str = cp_json["snapshot"].as_str().unwrap();

        let turn2 = frame_response(run(&serde_json::to_vec(&json!({"op": "turn", "index": 0})).unwrap(), &[]));
        assert_eq!(turn2[0], STATUS_OK);
        let dbg2_json: Value = serde_json::from_slice(
            &frame_response(run(&serde_json::to_vec(&json!({"op": "play_debug"})).unwrap(), &[]))[1..],
        )
        .unwrap();
        assert_eq!(dbg2_json["step"], "2");

        let restored = frame_response(run(
            &serde_json::to_vec(&json!({"op": "play_restore"})).unwrap(),
            snap_str.as_bytes(),
        ));
        assert_eq!(restored[0], STATUS_OK);
        let dbg_after: Value = serde_json::from_slice(
            &frame_response(run(&serde_json::to_vec(&json!({"op": "play_debug"})).unwrap(), &[]))[1..],
        )
        .unwrap();
        assert_eq!(dbg_after["step"], "1");
    }
}
