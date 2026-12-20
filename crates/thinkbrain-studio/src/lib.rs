// ThinkBrain Studio 0.4, MPL-2.0. Single-threaded, synchronous browser host.
#![deny(unsafe_code)]
use serde_json::{Value, json};
use std::cell::RefCell;
use thinkbrain_core::{Event, Session, StepOutcome};
use thinkbrain_package::{
    LoadPolicy, PackSpec, PackageAdmissionTier, TrustedKeyRegistry, load_package,
    pack_unsigned_with_presentation,
};
use thinkbrain_text::Adapter;
type Game = (Session, Option<Adapter>);
thread_local! {
 static BUFFER:RefCell<Vec<u8>>=const {RefCell::new(Vec::new())};
 static GAME:RefCell<Option<Game>>=const {RefCell::new(None)};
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
        let result = run(&v[..header], &v[header..]);
        *v = match result {
            Ok(bytes) => bytes,
            Err(e) => json!({"error":e.to_string()}).to_string().into_bytes(),
        };
        v.as_ptr()
    })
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
                &json!({"lines":lines,"view":session.observe()?}),
            )?)
        });
    }
    let mut policy = LoadPolicy::signed_only(TrustedKeyRegistry::empty());
    policy.allow_unsigned = true;
    policy.now_epoch_seconds = Some(req["now"].as_i64().ok_or("Clock unavailable")?);
    policy.max_admission_tier = PackageAdmissionTier::WorkshopLarge;
    if op == "open" {
        if !get("registry").is_empty() {
            policy.trusted_keys = TrustedKeyRegistry::from_json_bytes(get("registry").as_bytes())?
        }
        let pkg = load_package(raw, &policy)?;
        pkg.compile()?;
        return Ok(serde_json::to_vec(
            &json!({"presentation":pkg.presentation_bytes.as_deref().map(std::str::from_utf8).transpose()?,"manifest":pkg.manifest,"signed":pkg.trust.is_signed(),"world":std::str::from_utf8(&pkg.world_bytes)?,"grammar":pkg.grammar_bytes.as_deref().map(std::str::from_utf8).transpose()?}),
        )?);
    }
    let bytes = pack_unsigned_with_presentation(
        &PackSpec {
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
        },
        req["presentation"].as_str().map(str::as_bytes),
    )?;
    let pkg = load_package(&bytes, &policy)?;
    let compiled = pkg.compile()?;
    if op == "save" {
        return Ok(bytes);
    }
    if op == "play" {
        let session = Session::new(compiled.world, 42);
        let response = serde_json::to_vec(
            &json!({"view":session.observe()?,"lines":compiled.adapter.as_ref().map(|a|a.opening_lines()).unwrap_or_default()}),
        )?;
        GAME.set(Some((session, compiled.adapter)));
        return Ok(response);
    }
    Ok(serde_json::to_vec(
        &json!({"bytes":bytes.len(),"manifest":pkg.manifest}),
    )?)
}
