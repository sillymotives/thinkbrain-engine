// ThinkBrain Studio · MPL-2.0. Single-threaded, synchronous browser WASM bridge.
//
// Wire framing returned by `process(header)`:
//   byte 0 == 0x00 -> OK payload (UTF-8 JSON or raw .tbp ZIP bytes for op == "save")
//   byte 0 == 0x01 -> UTF-8 JSON error payload `{"error": "..."}`
#![deny(unsafe_code)]

use serde_json::{Value, json};
use std::cell::RefCell;
use thinkbrain_core::{Event, Session, StepOutcome};
use thinkbrain_package::{
    LoadPolicy, PackSpec, PackageAdmissionTier, PackageTrust, TrustedKeyRegistry, load_package,
    pack_unsigned,
};
use thinkbrain_text::Adapter;

const STATUS_OK: u8 = 0x00;
const STATUS_ERR: u8 = 0x01;

type Game = (Session, Option<Adapter>);

thread_local! {
    static BUFFER: RefCell<Vec<u8>> = const { RefCell::new(Vec::new()) };
    static GAME: RefCell<Option<Game>> = const { RefCell::new(None) };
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
    if op == "turn" {
        return GAME.with_borrow_mut(|game| {
            let (session, adapter) = game.as_mut().ok_or("Start the playtest again.")?;
            let lines = if let Some(cmd) = req["input"].as_str() {
                adapter
                    .as_ref()
                    .ok_or("No grammar")?
                    .execute_turn(session, cmd)
                    .lines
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
                    StepOutcome::Committed { narrative, .. } => narrative,
                    StepOutcome::Refused(r) => vec![r.message],
                    StepOutcome::BudgetExceeded { message } => vec![message],
                }
            };
            Ok(serde_json::to_vec(
                &json!({"lines": lines, "view": session.observe()?}),
            )?)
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
        return Ok(serde_json::to_vec(&json!({
            "presentation": pkg.presentation_bytes.as_deref().map(std::str::from_utf8).transpose()?,
            "manifest": pkg.manifest,
            "signed": pkg.trust.is_signed(),
            "verified_key_id": verified_key_id,
            "world": std::str::from_utf8(&pkg.world_bytes)?,
            "grammar": pkg.grammar_bytes.as_deref().map(std::str::from_utf8).transpose()?,
        }))?);
    }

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
        audio_assets: &[],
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
    Ok(serde_json::to_vec(
        &json!({"bytes": bytes.len(), "manifest": pkg.manifest}),
    )?)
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
}
