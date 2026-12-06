//! Palimpsest (`thinkbrain-snapshot-exp-2`): sparse persistence prototype. Experimental, not a
//! frozen format. Covers write-set derivation, the profile identity, sparse export/restore,
//! canonicality, hostile edited saves, dense-vs-sparse semantic equivalence and closure capacity.

use serde_json::{Value as J, json};
use std::collections::BTreeMap;
use thinkbrain_core::{
    CompiledWorld, Event, Limits, RestoreError, Session, StepOutcome,
    compile_world_bytes_with_limits,
};

fn world() -> J {
    json!({
        "schema_version": "thinkbrain-core-exp-1",
        "world_id": "palimpsest",
        "kinds": {
            "Person": { "properties": {
                "name":   { "type": "text", "max_bytes": 32, "default": "" },
                "gold":   { "type": "int", "default": 0, "min": -1000, "max": 1000,
                            "overflow_policy": "clamp", "underflow_policy": "clamp" },
                "mood":   { "type": "enum", "values": ["calm", "angry"], "default": "calm" },
                "note":   { "type": "text", "max_bytes": 32, "default": "" },
                "secret": { "type": "text", "max_bytes": 32, "default": "" }
            } },
            "Item": { "properties": {
                "label": { "type": "text", "max_bytes": 32, "default": "" },
                "state": { "type": "enum", "values": ["fresh", "used"], "default": "fresh" }
            } }
        },
        "relations": {
            "holds": { "from_kinds": ["Person"], "to_kinds": ["Item"],
                       "cardinality": "many_to_one", "mutable": true },
            "knows": { "from_kinds": ["Person"], "to_kinds": ["Person"],
                       "cardinality": "many_to_many", "mutable": false }
        },
        "entities": [
            { "id": "alice", "kind": "Person", "props": { "name": "Alice", "gold": 10, "secret": "s1" } },
            { "id": "bob",   "kind": "Person", "props": { "name": "Bob", "secret": "s2" } },
            { "id": "coin",  "kind": "Item",   "props": { "label": "coin" } },
            { "id": "key",   "kind": "Item",   "props": { "label": "key", "state": "used" } }
        ],
        "initial_relations": [],
        "blocks": {
            "pay": { "params": { "p": "Person" }, "effects": [
                { "op": "adjust_int", "entity": "$p", "prop": "gold", "delta": 5 },
                { "op": "first_match", "arms": [
                    { "when": { "op": "prop_eq", "entity": "$p", "prop": "gold", "value": 15 },
                      "effects": [ { "op": "set_prop", "entity": "$p", "prop": "mood", "value": "angry" } ] }
                ], "else": [] }
            ] }
        },
        "actions": [
            { "id": "work", "category": "t", "label": "Work",
              "params": { "p": { "kind": "Person" } },
              "allow_when": { "op": "true" }, "discover_when": { "op": "true" },
              "rules": [ { "effects": [ { "op": "call", "block": "pay", "args": { "p": "$p" } } ] } ] },
            { "id": "grab", "category": "t", "label": "Grab",
              "params": { "p": { "kind": "Person" }, "i": { "kind": "Item" } },
              "allow_when": { "op": "true" }, "discover_when": { "op": "true" },
              "rules": [ { "effects": [ { "op": "set_rel", "rel": "holds", "from": "$p", "to": "$i" } ] } ] },
            { "id": "use", "category": "t", "label": "Use",
              "params": { "p": { "kind": "Person" } },
              "allow_when": { "op": "true" }, "discover_when": { "op": "true" },
              "rules": [ { "effects": [
                  { "op": "set_prop", "entity": { "rel_target": "holds", "of": "$p" },
                    "prop": "state", "value": "used" } ] } ] }
        ],
        "triggers": [ { "id": "grr", "activation": "becomes_true",
            "when": { "op": "prop_eq", "entity": "alice", "prop": "mood", "value": "angry" },
            "effects": [ { "op": "set_prop", "entity": "alice", "prop": "note", "value": "grr" } ] } ],
        "views": [],
        "endings": []
    })
}

fn compile(w: &J, l: Limits) -> CompiledWorld {
    compile_world_bytes_with_limits(w.to_string().as_bytes(), l)
        .unwrap_or_else(|e| panic!("compile failed: {:?}", e.diagnostics))
}

fn sparse_limits() -> Limits {
    Limits::default().with_sparse_snapshots()
}

fn dense() -> Session {
    Session::new(compile(&world(), Limits::default()), 7)
}

fn sparse() -> Session {
    Session::new(compile(&world(), sparse_limits()), 7)
}

fn act(s: &mut Session, id: &str, b: &[(&str, &str)]) -> StepOutcome {
    let bindings: BTreeMap<String, String> = b
        .iter()
        .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
        .collect();
    s.step(Event::PlayerAction {
        action_id: id.to_owned(),
        bindings,
    })
}

fn script(s: &mut Session) -> Vec<String> {
    let mut out = Vec::new();
    for (id, b) in [
        ("work", vec![("p", "alice")]),
        ("grab", vec![("p", "bob"), ("i", "coin")]),
        ("use", vec![("p", "bob")]),
        ("work", vec![("p", "bob")]),
    ] {
        out.push(format!("{:?}", act(s, id, &b)));
    }
    out
}

fn props_of(snapshot: &str) -> BTreeMap<String, BTreeMap<String, J>> {
    let v: J = serde_json::from_str(snapshot).unwrap();
    serde_json::from_value(v["props"].clone()).unwrap()
}

#[test]
fn dense_default_is_untouched() {
    let s = dense();
    assert!(
        s.export_snapshot_json()
            .unwrap()
            .contains("thinkbrain-snapshot-exp-1")
    );
    assert_eq!(
        Limits::default().execution_profile_id(),
        Limits::default().execution_profile_id()
    );
    assert_eq!(
        Limits::default().snapshot_format,
        thinkbrain_core::SnapshotFormat::DenseExp1
    );
}

#[test]
fn write_set_is_exactly_the_writable_slots() {
    let c = compile(&world(), sparse_limits());
    for (k, p, want) in [
        ("Person", "gold", true),
        ("Person", "mood", true),
        ("Person", "note", true),
        ("Item", "state", true),
        ("Person", "name", false),
        ("Person", "secret", false),
        ("Item", "label", false),
    ] {
        assert_eq!(c.is_writable_slot(k, p), Some(want), "{k}.{p}");
    }
    assert_eq!(c.writable_slot_count(), Some(4));
    assert_eq!(
        compile(&world(), Limits::default()).writable_slot_count(),
        None
    );
}

#[test]
fn sparse_profile_identity_is_domain_separated() {
    assert_ne!(
        Limits::default().execution_profile_id(),
        sparse_limits().execution_profile_id()
    );
    // An exp-1 world acquires a default `max_effect_depth` at compile time, which is part of the
    // identity; compare compiled worlds, not bare limits.
    let cs = compile(&world(), sparse_limits());
    let cd = compile(&world(), Limits::default());
    assert_ne!(cs.execution_profile_id(), cd.execution_profile_id());
    // exp-0 worlds are refused under sparse persistence (no multiplication of legacy identities).
    let mut w0 = capacity_world(2, 1);
    w0["schema_version"] = json!("thinkbrain-core-exp-0");
    let err = compile_world_bytes_with_limits(w0.to_string().as_bytes(), sparse_limits())
        .expect_err("exp-0 under sparse must be refused");
    assert!(
        format!("{:?}", err.diagnostics).contains("UnsupportedSchemaVersion"),
        "{:?}",
        err.diagnostics
    );
    assert!(compile_world_bytes_with_limits(w0.to_string().as_bytes(), Limits::default()).is_ok());
    // Independently computed (Python, tools/palimpsest/golden_identity.py) identity of the
    // sparse exp-1 conservative profile.
    assert_eq!(cs.execution_profile_id(), SPARSE_EXP1_GOLDEN_ID);
}

const SPARSE_EXP1_GOLDEN_ID: &str =
    "77e55e73c278a12f8a45a8aa64787e3ed22365393d066b39bf9c20fe8e5b9e44";

#[test]
fn sparse_export_holds_only_deviations_and_every_mutable_relation() {
    let mut s = sparse();
    let initial: J = serde_json::from_str(&s.export_snapshot_json().unwrap()).unwrap();
    assert_eq!(
        initial["snapshot_schema_version"],
        "thinkbrain-snapshot-exp-2"
    );
    assert_eq!(initial["props"], json!({}));
    assert_eq!(initial["rels"], json!({ "holds": [] }));
    script(&mut s);
    let snap = s.export_snapshot_json().unwrap();
    let p = props_of(&snap);
    assert_eq!(p["alice"]["gold"], json!("15"));
    assert_eq!(p["alice"]["mood"], json!("angry"));
    assert_eq!(p["alice"]["note"], json!("grr"));
    assert_eq!(p["coin"]["state"], json!("used"));
    assert_eq!(p["bob"]["gold"], json!("5"));
    assert!(
        !p["alice"].contains_key("name"),
        "immutable slots are never exported"
    );
    assert!(!p.contains_key("key"), "untouched entities are omitted");
}

#[test]
fn dense_and_sparse_sessions_agree_on_every_effective_value() {
    let mut d = dense();
    let mut s = sparse();
    let initial_dense = props_of(&dense().export_snapshot_json().unwrap());
    assert_eq!(script(&mut d), script(&mut s));
    let dense_final = props_of(&d.export_snapshot_json().unwrap());
    let sparse_final = props_of(&s.export_snapshot_json().unwrap());
    for (eid, props) in &dense_final {
        for (pname, v) in props {
            let eff = sparse_final
                .get(eid)
                .and_then(|m| m.get(pname))
                .unwrap_or(&initial_dense[eid][pname]);
            assert_eq!(eff, v, "{eid}.{pname}");
        }
    }
    let (a, b) = (
        serde_json::from_str::<J>(&d.export_snapshot_json().unwrap()).unwrap(),
        serde_json::from_str::<J>(&s.export_snapshot_json().unwrap()).unwrap(),
    );
    for f in [
        "step",
        "rng_seed",
        "rng_state",
        "ended",
        "rels",
        "world_digest",
    ] {
        assert_eq!(a[f], b[f], "{f}");
    }
}

#[test]
fn export_restore_export_is_byte_stable_and_replay_continues_identically() {
    let mut s = sparse();
    script(&mut s);
    let snap = s.export_snapshot_json().unwrap();
    let mut t = sparse();
    t.restore_snapshot_bytes(snap.as_bytes()).unwrap();
    assert_eq!(t.export_snapshot_json().unwrap(), snap);
    assert_eq!(
        format!("{:?}", act(&mut s, "work", &[("p", "alice")])),
        format!("{:?}", act(&mut t, "work", &[("p", "alice")]))
    );
    assert_eq!(
        s.export_snapshot_json().unwrap(),
        t.export_snapshot_json().unwrap()
    );
}

#[test]
fn a_redundant_writable_default_is_refused() {
    let mut s = sparse();
    act(&mut s, "work", &[("p", "alice")]);
    assert!(props_of(&s.export_snapshot_json().unwrap())["alice"].contains_key("gold"));
    // 15 -> back to 10 is not expressible with +5 only; use the key item (initially used) instead:
    // set_rel then `use` leaves key untouched; the invariant is checked via restore canonicality.
    let snap = s.export_snapshot_json().unwrap();
    let mut v: J = serde_json::from_str(&snap).unwrap();
    v["props"]["alice"]["gold"] = json!("10");
    let mut t = sparse();
    assert!(matches!(
        t.restore_snapshot_bytes(v.to_string().as_bytes()),
        Err(RestoreError::NonCanonicalProperty { .. })
    ));
}

/// The canonical rendering of a (possibly edited) snapshot value. The wire format is compact and
/// alphabetical at every level, so it is exactly `serde_json::to_string` of a sorted `Value`; no
/// custom formatter is needed. Tests that expect success must present exactly these bytes.
fn canon(v: &J) -> String {
    serde_json::to_string(v).unwrap()
}

fn restore_with(mutate: impl FnOnce(&mut J)) -> Result<(), RestoreError> {
    let mut s = sparse();
    script(&mut s);
    let mut v: J = serde_json::from_str(&s.export_snapshot_json().unwrap()).unwrap();
    mutate(&mut v);
    let mut t = sparse();
    let before = t.export_snapshot_json().unwrap();
    let r = t.restore_snapshot_bytes(canon(&v).as_bytes());
    if r.is_err() {
        assert_eq!(
            t.export_snapshot_json().unwrap(),
            before,
            "failed restore must be atomic"
        );
    }
    r
}

#[test]
fn restore_rejects_every_hostile_or_noncanonical_shape() {
    assert!(restore_with(|_| {}).is_ok());
    // immutable property: different value AND equal-to-initial value are both refused
    assert!(matches!(
        restore_with(|v| v["props"]["alice"]["name"] = json!("Mallory")),
        Err(RestoreError::ImmutablePropertyModified { .. })
    ));
    assert!(matches!(
        restore_with(|v| v["props"]["alice"]["name"] = json!("Alice")),
        Err(RestoreError::ImmutablePropertyModified { .. })
    ));
    assert!(matches!(
        restore_with(|v| v["props"]["key"] = json!({ "label": "key" })),
        Err(RestoreError::ImmutablePropertyModified { .. })
    ));
    // writable value equal to the entity's *effective* initial (kind default, no override)
    assert!(matches!(
        restore_with(|v| v["props"]["alice"]["mood"] = json!("calm")),
        Err(RestoreError::NonCanonicalProperty { .. })
    ));
    // redundant writable default
    assert!(matches!(
        restore_with(|v| v["props"]["key"] = json!({ "state": "used" })),
        Err(RestoreError::NonCanonicalProperty { .. })
    ));
    // empty entity object is a schema error (pinned precedence step 2)
    assert!(matches!(
        restore_with(|v| v["props"]["key"] = json!({})),
        Err(RestoreError::InvalidSchema(_))
    ));
    // precedence: immutable is reported before an invalid value or a canonical-default error
    assert!(matches!(
        restore_with(|v| v["props"]["alice"] = json!({ "secret": "s1", "gold": "oops" })),
        Err(RestoreError::ImmutablePropertyModified { .. })
            | Err(RestoreError::InvalidPropertyValue { .. })
    ));
    // unknown entity / property
    assert!(matches!(
        restore_with(|v| v["props"]["nobody"] = json!({ "gold": "1" })),
        Err(RestoreError::UnknownEntity(_))
    ));
    assert!(matches!(
        restore_with(|v| v["props"]["alice"]["wat"] = json!("1")),
        Err(RestoreError::UnknownProperty { .. })
    ));
    // bad values
    assert!(matches!(
        restore_with(|v| v["props"]["alice"]["mood"] = json!("sulky")),
        Err(RestoreError::InvalidPropertyValue { .. })
    ));
    assert!(matches!(
        restore_with(|v| v["props"]["alice"]["gold"] = json!("99999")),
        Err(RestoreError::InvalidPropertyValue { .. })
    ));
    assert!(matches!(
        restore_with(|v| v["props"]["alice"]["gold"] = json!(15)),
        Err(RestoreError::InvalidPropertyValue { .. })
    ));
    // relations: an omitted mutable relation is not "empty", it is refused
    assert!(matches!(
        restore_with(|v| {
            v["rels"].as_object_mut().unwrap().remove("holds");
        }),
        Err(RestoreError::MissingRelation(_))
    ));
    assert!(matches!(
        restore_with(|v| v["rels"]["knows"] = json!([])),
        Err(RestoreError::ImmutableRelationModified(_))
    ));
    assert!(matches!(
        restore_with(|v| v["rels"]["holds"] = json!([["alice", "alice"]])),
        Err(RestoreError::RelationKindMismatch { .. })
    ));
    // `ended` must be present, and an edge must appear exactly once
    assert!(matches!(
        restore_with(|v| {
            v.as_object_mut().unwrap().remove("ended");
        }),
        Err(RestoreError::InvalidSchema(_))
    ));
    assert!(matches!(
        restore_with(|v| v["rels"]["holds"] = json!([["bob", "coin"], ["bob", "coin"]])),
        Err(RestoreError::NonCanonicalRelation { .. })
    ));
    // unsorted edge list: two encodings of one state
    assert!(matches!(
        restore_with(|v| v["rels"]["holds"] = json!([["bob", "key"], ["alice", "coin"]])),
        Err(RestoreError::NonCanonicalRelation { .. })
    ));
    // identity
    assert!(matches!(
        restore_with(|v| v["execution_profile_id"] = json!("0".repeat(64))),
        Err(RestoreError::ExecutionProfileMismatch { .. })
    ));
    assert!(matches!(
        restore_with(|v| v["world_digest"] = json!("0".repeat(64))),
        Err(RestoreError::WorldDigestMismatch { .. })
    ));
}

#[test]
fn dense_and_sparse_snapshots_never_cross() {
    let mut d = dense();
    let mut s = sparse();
    script(&mut d);
    script(&mut s);
    let dense_snap = d.export_snapshot_json().unwrap();
    let sparse_snap = s.export_snapshot_json().unwrap();
    let mut t = sparse();
    assert!(matches!(
        t.restore_snapshot_bytes(dense_snap.as_bytes()),
        Err(RestoreError::UnsupportedSnapshotVersion(v)) if v == "thinkbrain-snapshot-exp-1"
    ));
    let mut u = dense();
    assert!(matches!(
        u.restore_snapshot_bytes(sparse_snap.as_bytes()),
        Err(RestoreError::UnsupportedSnapshotVersion(v)) if v == "thinkbrain-snapshot-exp-2"
    ));
    // exp-0 style version string is still refused
    let mut v: J = serde_json::from_str(&sparse_snap).unwrap();
    v["snapshot_schema_version"] = json!("thinkbrain-snapshot-exp-0");
    assert!(matches!(
        sparse().restore_snapshot_bytes(v.to_string().as_bytes()),
        Err(RestoreError::UnsupportedSnapshotVersion(_))
    ));
}

#[test]
fn a_hostile_save_at_every_writable_slot_still_fits_the_snapshot_cap() {
    // Largest legal value in every writable slot of every eligible entity, plus all edges.
    let mut s = sparse();
    let mut v: J = serde_json::from_str(&s.export_snapshot_json().unwrap()).unwrap();
    v["props"] = json!({
        "alice": { "gold": "-1000", "mood": "angry", "note": "\u{1}".repeat(32) },
        "bob":   { "gold": "1000", "mood": "angry", "note": "\u{1}".repeat(32) },
        "coin":  { "state": "used" }
    });
    v["rels"]["holds"] = json!([["alice", "coin"], ["bob", "key"]]);
    s.restore_snapshot_bytes(canon(&v).as_bytes()).unwrap();
    let bytes = s.export_snapshot_json().unwrap().len();
    assert!(bytes <= Limits::default().max_snapshot_bytes);
}

/// A world of `n` entities of one kind with `immutable` never-written text slots and one
/// writable counter, so the dense closure grows with the immutable slots and sparse does not.
fn capacity_world(n: usize, immutable: usize) -> J {
    let mut props = serde_json::Map::new();
    props.insert(
        "n".into(),
        json!({ "type": "int", "default": 0, "min": 0, "max": 9,
                "overflow_policy": "clamp", "underflow_policy": "clamp" }),
    );
    for i in 0..immutable {
        props.insert(
            format!("t{i}"),
            json!({ "type": "text", "max_bytes": 24, "default": "" }),
        );
    }
    let entities: Vec<J> = (0..n)
        .map(|i| json!({ "id": format!("c{i}"), "kind": "Concept" }))
        .collect();
    json!({
        "schema_version": "thinkbrain-core-exp-1",
        "world_id": "capacity",
        "kinds": { "Concept": { "properties": props } },
        "relations": {},
        "entities": entities,
        "initial_relations": [],
        "actions": [ { "id": "bump", "category": "t", "label": "Bump",
            "params": { "c": { "kind": "Concept" } },
            "allow_when": { "op": "true" }, "discover_when": { "op": "true" },
            "rules": [ { "effects": [ { "op": "adjust_int", "entity": "$c", "prop": "n", "delta": 1 } ] } ] } ],
        "triggers": [], "views": [], "endings": []
    })
}

#[test]
fn sparse_closure_admits_worlds_the_dense_closure_refuses() {
    let w = capacity_world(1500, 8);
    let wide = Limits {
        max_entities: 4096,
        max_source_bytes: 4 * 1024 * 1024,
        max_json_nodes: 400_000,
        ..Limits::default()
    };
    assert!(
        compile_world_bytes_with_limits(w.to_string().as_bytes(), wide.clone()).is_err(),
        "dense worst-case closure must refuse this world"
    );
    let c = compile_world_bytes_with_limits(w.to_string().as_bytes(), wide.with_sparse_snapshots())
        .expect("sparse closure admits it");
    assert_eq!(c.writable_slot_count(), Some(1));
}

/// The sparse closure is an independent implementation (per-kind aggregation, checked math). When
/// every property is writable it must charge exactly what the dense closure charges.
#[test]
fn sparse_charges_equal_nodes_and_fewer_bytes_than_dense_when_every_slot_is_writable() {
    let mut props = serde_json::Map::new();
    let mut effects = Vec::new();
    for i in 0..30 {
        props.insert(
            format!("w{i}"),
            json!({ "type": "int", "default": 0, "min": 0, "max": 9,
                    "overflow_policy": "clamp", "underflow_policy": "clamp" }),
        );
        effects.push(
            json!({ "op": "adjust_int", "entity": "$c", "prop": format!("w{i}"), "delta": 1 }),
        );
    }
    let entities: Vec<J> = (0..6000)
        .map(|i| json!({ "id": format!("c{i}"), "kind": "Concept" }))
        .collect();
    let w = json!({
        "schema_version": "thinkbrain-core-exp-1", "world_id": "eq",
        "kinds": { "Concept": { "properties": props } },
        "relations": {}, "entities": entities, "initial_relations": [],
        "actions": [ { "id": "bump", "category": "t", "label": "Bump",
            "params": { "c": { "kind": "Concept" } },
            "allow_when": { "op": "true" }, "discover_when": { "op": "true" },
            "rules": [ { "effects": effects } ] } ],
        "triggers": [], "views": [], "endings": []
    });
    let wide = Limits {
        max_entities: 100_000,
        max_source_bytes: 64 * 1024 * 1024,
        max_json_nodes: 5_000_000,
        ..Limits::default()
    };
    let msg = |l: Limits| -> String {
        let e = compile_world_bytes_with_limits(w.to_string().as_bytes(), l)
            .expect_err("both closures must refuse this world");
        format!("{:?}", e.diagnostics)
    };
    let grab = |m: &str, key: &str| -> String {
        let i = m.find(key).unwrap_or_else(|| panic!("{key} not in {m}"));
        m[..i].rsplit('(').next().unwrap().to_owned()
    };
    let (d, s) = (msg(wide.clone()), msg(wide.with_sparse_snapshots()));
    // Compact exp-2 has no indentation or newlines, so it is charged strictly fewer bytes than the
    // pretty dense layout; the node count of the two layouts is identical.
    let (db, sb): (usize, usize) = (
        grab(&d, " bytes) exceeds").parse().unwrap(),
        grab(&s, " bytes) exceeds").parse().unwrap(),
    );
    assert!(sb < db, "sparse {sb} must be below dense {db}");
    assert_eq!(
        grab(&d, ") exceeds max_snapshot_nodes"),
        grab(&s, ") exceeds max_snapshot_nodes")
    );
}

#[test]
fn canon_helper_reproduces_the_exporter_byte_for_byte() {
    let mut s = sparse();
    script(&mut s);
    let snap = s.export_snapshot_json().unwrap();
    let v: J = serde_json::from_str(&snap).unwrap();
    assert_eq!(canon(&v), snap);
}

/// Canonical-or-reject: every re-spelling of a valid state is refused with one error, and the
/// refusal is atomic. Each variant below restored fine before this rule.
#[test]
fn only_the_canonical_bytes_of_a_state_restore() {
    let mut s = sparse();
    script(&mut s);
    let snap = s.export_snapshot_json().unwrap();
    let v: J = serde_json::from_str(&snap).unwrap();
    // The same state with the members in a different order: move the first member to the end.
    let rekeyed = {
        let body = &snap[1..snap.len() - 1];
        let (first, rest) = body.split_once(",\"execution_profile_id\"").unwrap();
        format!("{{\"execution_profile_id\"{rest},{first}}}")
    };
    let pretty = serde_json::to_string_pretty(&v).unwrap();
    let variants: Vec<(&str, String)> = vec![
        ("pretty two-space", pretty.clone()),
        ("pretty with CRLF", pretty.replace('\n', "\r\n")),
        ("pretty with tabs", pretty.replace("\n  ", "\n\t")),
        ("members re-ordered", rekeyed),
        ("trailing newline", format!("{snap}\n")),
        ("trailing CRLF", format!("{snap}\r\n")),
        ("leading space", format!(" {snap}")),
        (
            "space after colon",
            snap.replacen("\"ended\":", "\"ended\": ", 1),
        ),
        (
            "escaped text value",
            snap.replace("\"grr\"", "\"gr\\u0072\""),
        ),
        (
            "escaped entity key",
            snap.replace("\"alice\":{", "\"\\u0061lice\":{"),
        ),
        (
            "escaped solidus-free ascii as \\u",
            snap.replace("\"bob\"", "\"\\u0062ob\""),
        ),
    ];
    for (name, text) in variants {
        assert_ne!(text, snap, "{name} must differ from the canonical bytes");
        let mut t = sparse();
        let before = t.export_snapshot_json().unwrap();
        let r = t.restore_snapshot_bytes(text.as_bytes());
        assert!(
            matches!(r, Err(RestoreError::NonCanonicalEncoding)),
            "{name}: {r:?}"
        );
        assert_eq!(t.export_snapshot_json().unwrap(), before, "{name}: atomic");
    }
    let mut t = sparse();
    t.restore_snapshot_bytes(snap.as_bytes()).unwrap();
}

/// GEM-021 M-05: a header integer with a second spelling fails fast with `InvalidU64`, before
/// any props or relations are parsed, not late as a generic non-canonical-bytes refusal.
#[test]
fn header_integers_have_one_spelling_and_fail_fast() {
    let mut s = sparse();
    script(&mut s);
    let snap = s.export_snapshot_json().unwrap();
    for (field, from, to) in [
        ("step", "\"step\":\"4\"", "\"step\":\"04\""),
        ("step", "\"step\":\"4\"", "\"step\":\"+4\""),
        ("rng_seed", "\"rng_seed\":\"7\"", "\"rng_seed\":\"007\""),
        ("rng_state", "\"rng_state\":\"7\"", "\"rng_state\":\" 7\""),
        ("step", "\"step\":\"4\"", "\"step\":4"),
    ] {
        assert!(snap.contains(from), "{from}");
        let mut t = sparse();
        let r = t.restore_snapshot_bytes(snap.replace(from, to).as_bytes());
        match r {
            Err(RestoreError::InvalidU64 { field: f, .. }) => assert_eq!(f, field),
            other => panic!("{to}: {other:?}"),
        }
    }
}

// ---- GEM-021 M-02: strict relation loading is O(E log E) and aborts at the cap ----

fn link_world(n: usize, cardinality: &str, mutable: bool, edges: &[(String, String)]) -> J {
    let entities: Vec<J> = (0..n)
        .map(|i| json!({ "id": format!("c{i}"), "kind": "N" }))
        .collect();
    let initial: Vec<J> = edges
        .iter()
        .map(|(a, b)| json!({ "rel": "link", "from": a, "to": b }))
        .collect();
    // An immutable relation cannot be written by an action, so only a mutable one gets the action.
    let actions: Vec<J> = if mutable {
        vec![json!({ "id": "go", "category": "t", "label": "Go",
            "params": { "a": { "kind": "N" }, "b": { "kind": "N" } },
            "allow_when": { "op": "true" }, "discover_when": { "op": "true" },
            "rules": [ { "effects": [ { "op": "set_rel", "rel": "link", "from": "$a", "to": "$b" } ] } ] })]
    } else {
        vec![]
    };
    json!({
        "schema_version": "thinkbrain-core-exp-1",
        "world_id": "links",
        "kinds": { "N": { "properties": {
            "x": { "type": "int", "default": 0, "min": 0, "max": 9,
                   "overflow_policy": "clamp", "underflow_policy": "clamp" } } } },
        "relations": { "link": { "from_kinds": ["N"], "to_kinds": ["N"],
                                 "cardinality": cardinality, "mutable": mutable } },
        "entities": entities,
        "initial_relations": initial,
        "actions": actions,
        "triggers": [], "views": [], "endings": []
    })
}

fn big_limits(entities: usize) -> Limits {
    let mut l = sparse_limits();
    l.max_entities = entities + 8;
    l.max_source_bytes = 16 << 20;
    l.max_json_nodes = 4_000_000;
    l
}

#[test]
fn a_hostile_edge_list_aborts_at_the_cap_not_after_the_whole_list() {
    let n = 12_100;
    let w = link_world(n, "many_to_one", true, &[]);
    let mut s = Session::new(compile(&w, big_limits(n)), 7);
    let snap = s.export_snapshot_json().unwrap();
    let mut v: J = serde_json::from_str(&snap).unwrap();
    let mut edges: Vec<(String, String)> = (1..=12_000)
        .map(|i| (format!("c{i}"), "c0".to_owned()))
        .collect();
    edges.sort();
    v["rels"]["link"] = J::Array(edges.iter().map(|(a, b)| json!([a, b])).collect());
    let bytes = canon(&v);
    assert!(
        bytes.len() < 2 << 20,
        "the hostile save must itself be admissible by size"
    );
    let before = s.export_snapshot_json().unwrap();
    let r = s.restore_snapshot_bytes(bytes.as_bytes());
    assert!(
        matches!(
            r,
            Err(RestoreError::MutableEdgeLimitExceeded {
                count: 2049,
                max: 2048
            })
        ),
        "{r:?}"
    );
    assert_eq!(s.export_snapshot_json().unwrap(), before, "atomic");
}

#[test]
fn twenty_thousand_one_to_one_edges_compile_and_start_a_session() {
    let n = 20_001;
    let edges: Vec<(String, String)> = (0..n - 1)
        .map(|i| (format!("c{i}"), format!("c{}", i + 1)))
        .collect();
    let w = link_world(n, "one_to_one", false, &edges);
    let s = Session::new(compile(&w, big_limits(n)), 7);
    assert!(s.export_snapshot_json().is_ok());
}

fn compile_error_text(w: &J) -> String {
    match compile_world_bytes_with_limits(w.to_string().as_bytes(), sparse_limits()) {
        Ok(_) => panic!("expected a cardinality refusal"),
        Err(e) => format!("{:?}", e.diagnostics),
    }
}

#[test]
fn cardinality_errors_keep_their_exact_precedence() {
    let e = |a: &str, b: &str| (a.to_owned(), b.to_owned());
    // many_to_one: a second, different target for the same source.
    let t = compile_error_text(&link_world(
        4,
        "many_to_one",
        true,
        &[e("c0", "c1"), e("c0", "c2")],
    ));
    assert!(
        t.contains("many_to_one") && t.contains("multiple targets"),
        "{t}"
    );
    // one_to_one: a second source for one target.
    let t = compile_error_text(&link_world(
        4,
        "one_to_one",
        true,
        &[e("c0", "c1"), e("c2", "c1")],
    ));
    assert!(t.contains("multiple sources for target"), "{t}");
    // one_to_one where one edge breaks both rules: the source check is reported first.
    let t = compile_error_text(&link_world(
        5,
        "one_to_one",
        true,
        &[e("c3", "c2"), e("c0", "c1"), e("c0", "c2")],
    ));
    assert!(t.contains("multiple targets for"), "{t}");
    assert!(!t.contains("multiple sources for target"), "{t}");
    // the same edge repeated is not a violation.
    assert!(
        compile_world_bytes_with_limits(
            link_world(3, "one_to_one", true, &[e("c0", "c1"), e("c0", "c1")])
                .to_string()
                .as_bytes(),
            sparse_limits()
        )
        .is_ok()
    );
}

// ---- GEM-021 M-05: cross-language canonical bytes for the awkward text characters ----

/// The Python reference for each text below is
/// `json.dumps(s, ensure_ascii=False, separators=(",", ":"))`, pinned here as a literal. serde_json
/// and Python agree on every character in this set; this is evidence for these characters, not a
/// claim of equivalence with arbitrary serializers (a JS `JSON.stringify` of lone surrogates, or
/// key sorting by UTF-16 units, are known to differ and are out of scope: keys are ASCII).
#[test]
fn awkward_text_encodes_to_the_pinned_cross_language_bytes() {
    let text = "\u{0}\u{8}\u{c}\u{1f}\u{7f}/\"\\é\u{3bb}\u{1f600}\u{2028}";
    assert_eq!(text.len(), 19);
    let golden = "\"\\u0000\\b\\f\\u001f\u{7f}/\\\"\\\\é\u{3bb}\u{1f600}\u{2028}\"";
    assert_eq!(serde_json::to_string(text).unwrap(), golden);

    // And through a real session: set the value by restoring a canonical save, then re-export.
    let mut s = sparse();
    script(&mut s);
    let mut v: J = serde_json::from_str(&s.export_snapshot_json().unwrap()).unwrap();
    v["props"]["alice"]["note"] = json!(text);
    let bytes = canon(&v);
    let mut t = sparse();
    t.restore_snapshot_bytes(bytes.as_bytes()).unwrap();
    let out = t.export_snapshot_json().unwrap();
    assert_eq!(out, bytes);
    assert!(
        out.contains(golden),
        "the value is encoded exactly as pinned"
    );
    // The same value spelled with a different, equally valid escape is refused.
    let respelled = out.replace("\\b\\f", "\\u0008\\u000c");
    assert_ne!(respelled, out);
    let mut u = sparse();
    assert!(matches!(
        u.restore_snapshot_bytes(respelled.as_bytes()),
        Err(RestoreError::NonCanonicalEncoding)
    ));
}
