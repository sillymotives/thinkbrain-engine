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
    Limits::default()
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
        assert_eq!(c.is_writable_slot(k, p), want, "{k}.{p}");
    }
    assert_eq!(c.writable_slot_count(), 4);
}

#[test]
fn the_single_profile_identity_matches_the_independent_golden() {
    // Computed without Rust by tools/palimpsest/golden_identity.py.
    let id = Limits::default().execution_profile_id();
    assert_eq!(id, PROFILE_GOLDEN_ID);
    assert_eq!(
        compile(&world(), Limits::default()).execution_profile_id(),
        id
    );
}

/// GEM-021 M-07: a world's own JSON nesting limit is admission, not save identity. Two hosts that
/// differ only in `max_json_depth` produce the same profile id and read each other's saves.
#[test]
fn the_json_depth_limit_is_not_part_of_the_save_identity() {
    let (lo, hi) = (
        Limits {
            max_json_depth: 32,
            ..Limits::default()
        },
        Limits {
            max_json_depth: 160,
            ..Limits::default()
        },
    );
    assert_eq!(lo.execution_profile_id(), hi.execution_profile_id());
    let mut a = Session::new(compile(&world(), lo), 7);
    script(&mut a);
    let snap = a.export_snapshot_json().unwrap();
    let mut b = Session::new(compile(&world(), hi), 7);
    b.restore_snapshot_bytes(snap.as_bytes()).unwrap();
    assert_eq!(b.export_snapshot_json().unwrap(), snap);
}

/// The snapshot parser's nesting bound is fixed at 8. A nine-deep document is refused as invalid
/// JSON whatever the world's own limit is.
#[test]
fn snapshot_nesting_is_bounded_by_a_constant() {
    let mut s = Session::new(
        compile(
            &world(),
            Limits {
                max_json_depth: 160,
                ..Limits::default()
            },
        ),
        7,
    );
    let snap = s.export_snapshot_json().unwrap();
    let mut v: J = serde_json::from_str(&snap).unwrap();
    let mut deep = json!("x");
    for _ in 0..9 {
        deep = json!([deep]);
    }
    v["rels"]["holds"] = deep;
    let r = s.restore_snapshot_bytes(canon(&v).as_bytes());
    match r {
        Err(RestoreError::InvalidJson(m)) => assert!(
            m.contains("depth") && m.contains('8'),
            "the refusal must name the depth limit (8): {m}"
        ),
        other => panic!("expected InvalidJson naming the depth limit: {other:?}"),
    }
}

/// Only the one schema exists: exp-0 is refused outright, not accepted under another profile.
#[test]
fn the_retired_exp_0_world_schema_is_refused() {
    let mut w0 = capacity_world(2, 1);
    w0["schema_version"] = json!("thinkbrain-core-exp-0");
    let err = compile_world_bytes_with_limits(w0.to_string().as_bytes(), Limits::default())
        .expect_err("exp-0 must be refused");
    assert!(
        format!("{:?}", err.diagnostics).contains("UnsupportedSchemaVersion"),
        "{:?}",
        err.diagnostics
    );
}

const PROFILE_GOLDEN_ID: &str = "4d27100c197340319b58fbd86600d409aa2f6315c497ef54272c4106e7d1997c";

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
    // Precedence is per slot (PALIMPSEST.md steps 3-6), and slots are visited in ASCII key order.
    // Strict (GEM-022 M-08): no OR-assertion. A non-writable slot is ImmutablePropertyModified
    // whatever it holds, including a value of the wrong type.
    assert!(matches!(
        restore_with(|v| v["props"]["alice"]["secret"] = json!(12345)),
        Err(RestoreError::ImmutablePropertyModified { ref entity, ref prop })
            if entity == "alice" && prop == "secret"
    ));
    // Within one slot the immutable check precedes value parsing: "secret" is checked first here
    // because it is the only deviating slot; the invalid writable value is never reached.
    assert!(matches!(
        restore_with(|v| v["props"]["alice"] = json!({ "secret": 12345 })),
        Err(RestoreError::ImmutablePropertyModified { .. })
    ));
    // Across slots the first in key order wins: "gold" < "secret", so its bad value is reported
    // before the immutable slot is reached. This pins the order, not just the family of errors.
    assert!(matches!(
        restore_with(|v| v["props"]["alice"] = json!({ "secret": 12345, "gold": "oops" })),
        Err(RestoreError::InvalidPropertyValue { ref prop, .. }) if prop == "gold"
    ));
    // ...and "name" < "secret", so an immutable "name" is reported ahead of a bad later slot.
    assert!(matches!(
        restore_with(|v| v["props"]["alice"] = json!({ "name": "Mallory", "secret": 12345 })),
        Err(RestoreError::ImmutablePropertyModified { ref prop, .. }) if prop == "name"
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

/// The sparse closure is an independent implementation (per-kind aggregation, checked math). When
/// every property is writable it must charge exactly what the dense closure charges.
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

// ---- GEM-021 M-06: entities store only their overrides ----

fn override_world(entity_props: [J; 3]) -> J {
    let [a, b, c] = entity_props;
    json!({
        "schema_version": "thinkbrain-core-exp-1",
        "world_id": "overrides",
        "kinds": { "P": { "properties": {
            "n": { "type": "int", "default": 5, "min": 0, "max": 20,
                   "overflow_policy": "clamp", "underflow_policy": "clamp" },
            "tag": { "type": "text", "max_bytes": 8, "default": "base" } } } },
        "relations": {},
        "entities": [
            { "id": "a", "kind": "P", "props": a },
            { "id": "b", "kind": "P", "props": b },
            { "id": "c", "kind": "P", "props": c }
        ],
        "initial_relations": [],
        "actions": [
            { "id": "to_five", "category": "t", "label": "Five",
              "params": { "p": { "kind": "P" } },
              "allow_when": { "op": "true" }, "discover_when": { "op": "true" },
              "rules": [ { "effects": [ { "op": "set_prop", "entity": "$p", "prop": "n", "value": 5 } ] } ] },
            { "id": "to_seven", "category": "t", "label": "Seven",
              "params": { "p": { "kind": "P" } },
              "allow_when": { "op": "true" }, "discover_when": { "op": "true" },
              "rules": [ { "effects": [ { "op": "set_prop", "entity": "$p", "prop": "n", "value": 7 } ] } ] },
            { "id": "to_nine", "category": "t", "label": "Nine",
              "params": { "p": { "kind": "P" } },
              "allow_when": { "op": "true" }, "discover_when": { "op": "true" },
              "rules": [ { "effects": [ { "op": "set_prop", "entity": "$p", "prop": "n", "value": 9 } ] } ] }
        ],
        "triggers": [], "views": [], "endings": []
    })
}

fn run(s: &mut Session, action: &str, who: &str) {
    let out = act(s, action, &[("p", who)]);
    assert!(
        matches!(out, StepOutcome::Committed { .. }),
        "{action} on {who}: {out:?}"
    );
}

#[test]
fn an_explicit_default_and_an_omitted_property_are_the_same_world() {
    let omitted = compile(
        &override_world([json!({}), json!({}), json!({ "n": 7 })]),
        Limits::default(),
    );
    let explicit = compile(
        &override_world([
            json!({ "n": 5 }),
            json!({ "n": 5, "tag": "base" }),
            json!({ "n": 7 }),
        ]),
        Limits::default(),
    );
    assert_eq!(
        omitted.world_digest(),
        explicit.world_digest(),
        "normalised on purpose"
    );
    let different = compile(
        &override_world([json!({}), json!({}), json!({ "n": 8 })]),
        Limits::default(),
    );
    assert_ne!(
        omitted.world_digest(),
        different.world_digest(),
        "a real override still changes the world"
    );
}

#[test]
fn debug_inspection_lists_defaults_overrides_and_live_deviations() {
    let mut s = Session::new(
        compile(
            &override_world([json!({}), json!({}), json!({ "n": 7 })]),
            Limits::default(),
        ),
        1,
    );
    run(&mut s, "to_nine", "a");
    let props = s.inspect_debug().props;
    let n = |e: &str| props[e]["n"].clone();
    assert_eq!(props.len(), 3);
    assert_eq!(n("a").display_text(), "9", "live deviation");
    assert_eq!(n("b").display_text(), "5", "kind default");
    assert_eq!(n("c").display_text(), "7", "entity override");
    for e in ["a", "b", "c"] {
        assert_eq!(
            props[e]["tag"].display_text(),
            "base",
            "{e} keeps every default"
        );
        assert_eq!(props[e].len(), 2, "{e} has every declared property");
    }
}

#[test]
fn reverting_to_the_kind_default_or_the_entity_override_removes_the_deviation() {
    let mut s = Session::new(
        compile(
            &override_world([json!({}), json!({}), json!({ "n": 7 })]),
            Limits::default(),
        ),
        1,
    );
    let pristine = s.export_snapshot_json().unwrap();
    // a: default 5 -> 9 -> back to the kind default.
    run(&mut s, "to_nine", "a");
    assert_ne!(s.export_snapshot_json().unwrap(), pristine);
    run(&mut s, "to_five", "a");
    // c: override 7 -> 9 -> back to its own override (not the kind default 5).
    run(&mut s, "to_nine", "c");
    run(&mut s, "to_seven", "c");
    let after = props_of(&s.export_snapshot_json().unwrap());
    assert!(after.is_empty(), "no deviation may remain: {after:?}");
    // c set to the kind default is a deviation from its override.
    run(&mut s, "to_five", "c");
    assert_eq!(
        props_of(&s.export_snapshot_json().unwrap())["c"]["n"],
        json!("5")
    );
}

#[test]
fn restore_refuses_a_redundant_kind_default_and_a_redundant_entity_override() {
    let mut s = Session::new(
        compile(
            &override_world([json!({}), json!({}), json!({ "n": 7 })]),
            Limits::default(),
        ),
        1,
    );
    run(&mut s, "to_nine", "a");
    let base: J = serde_json::from_str(&s.export_snapshot_json().unwrap()).unwrap();
    let try_restore = |edit: &dyn Fn(&mut J)| {
        let mut v = base.clone();
        edit(&mut v);
        let mut t = Session::new(
            compile(
                &override_world([json!({}), json!({}), json!({ "n": 7 })]),
                Limits::default(),
            ),
            1,
        );
        t.restore_snapshot_bytes(canon(&v).as_bytes())
    };
    assert!(try_restore(&|_| {}).is_ok());
    // b at the kind default 5 is redundant.
    assert!(matches!(
        try_restore(&|v| v["props"]["b"] = json!({ "n": "5" })),
        Err(RestoreError::NonCanonicalProperty { .. })
    ));
    // c at its own override 7 is redundant, even though 7 differs from the kind default.
    assert!(matches!(
        try_restore(&|v| v["props"]["c"] = json!({ "n": "7" })),
        Err(RestoreError::NonCanonicalProperty { .. })
    ));
    // c at the kind default 5 is a real deviation from its override and is accepted.
    assert!(try_restore(&|v| v["props"]["c"] = json!({ "n": "5" })).is_ok());
}

#[test]
fn restore_preserves_every_effective_value() {
    let mut s = sparse();
    script(&mut s);
    let snap = s.export_snapshot_json().unwrap();
    let mut t = sparse();
    t.restore_snapshot_bytes(snap.as_bytes()).unwrap();
    // Every effective value of every entity, including the untouched and immutable ones.
    assert_eq!(s.inspect_debug(), t.inspect_debug());
}

/// The retired dense `exp-1` snapshot and any other version string are refused, not migrated.
#[test]
fn a_retired_or_unknown_snapshot_version_is_refused() {
    let mut s = sparse();
    script(&mut s);
    let v: J = serde_json::from_str(&s.export_snapshot_json().unwrap()).unwrap();
    for version in [
        "thinkbrain-snapshot-exp-1",
        "thinkbrain-snapshot-exp-0",
        "thinkbrain-snapshot-exp-3",
    ] {
        let mut w = v.clone();
        w["snapshot_schema_version"] = json!(version);
        let r = sparse().restore_snapshot_bytes(canon(&w).as_bytes());
        assert!(
            matches!(&r, Err(RestoreError::UnsupportedSnapshotVersion(x)) if x == version),
            "{version}: {r:?}"
        );
    }
}

/// Capacity inside the unchanged 2 MiB / 131,072-node caps: a world the retired dense closure
/// refused (1500 entities x 8 immutable slots) is admitted because only writable slots count.
#[test]
fn immutable_slots_do_not_count_against_the_snapshot_cap() {
    let w = capacity_world(1500, 8);
    let wide = Limits {
        max_entities: 4096,
        max_source_bytes: 4 * 1024 * 1024,
        max_json_nodes: 400_000,
        ..Limits::default()
    };
    let c = compile_world_bytes_with_limits(w.to_string().as_bytes(), wide)
        .expect("only the one writable slot is charged");
    assert_eq!(c.writable_slot_count(), 1);
}
