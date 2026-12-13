//! Drift checks for the public synthetic fixtures (CLEAN-CARGO-001): the committed compiled worlds
//! are exactly what the CLI lowers from their author documents.
use serde_json::Value;
use std::process::Command;

fn lower(author: &str) -> Value {
    let root = concat!(env!("CARGO_MANIFEST_DIR"), "/../..");
    let out = Command::new(env!("CARGO_BIN_EXE_thinkbrain"))
        .current_dir(root)
        .args(["compile", author, "--emit-core"])
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    serde_json::from_slice(&out.stdout).unwrap()
}

fn read(path: &str) -> Value {
    let p = format!("{}/../../{path}", env!("CARGO_MANIFEST_DIR"));
    serde_json::from_slice(&std::fs::read(p).unwrap()).unwrap()
}

#[test]
fn seed_vault_world_is_the_lowered_author_document() {
    assert_eq!(
        lower("fixtures/synthetic/seed_vault/author.json"),
        read("fixtures/synthetic/seed_vault/world.json")
    );
}

#[test]
fn station_author_document_lowers_to_the_raw_station_world() {
    let mut from_author = lower("fixtures/synthetic/station_certification_author.json");
    // Author lowering always emits a predicate table; this world declares none.
    assert_eq!(from_author["predicates"], serde_json::json!({}));
    from_author.as_object_mut().unwrap().remove("predicates");
    assert_eq!(
        from_author,
        lower("fixtures/synthetic/station_certification.json")
    );
}
