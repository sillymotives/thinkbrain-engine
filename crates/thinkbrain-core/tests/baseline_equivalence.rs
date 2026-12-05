//! Athenaeum stage 2 equivalence guard.
//!
//! The pinned hashes were produced by the pre-overlay, pre-index build (Ballast head plus the stage 1
//! harness) running the same driver. Every observation, every player outcome AND author diagnostic,
//! periodic snapshot (with restore round trip) and the final debug inspection must stay byte-for-byte
//! identical. This pins provisional reads, rollback, RNG, trigger order, endings, snapshot integrity,
//! and the observe budget behaviour including the exact failure messages.
#[path = "support/trace_driver.rs"]
mod driver;

use sha2::{Digest, Sha256};

type Case = (
    &'static str,
    u64,
    usize,
    &'static [(&'static str, usize)],
    &'static str,
);

const CASES: &[Case] = &[
    (
        "fixtures/athenaeum/tx_semantics.json",
        1,
        150,
        &[],
        "f1e2679cb263b41f6d9d1638fecd947f5d5a98b18aac65531ceb24b05a2e679e",
    ),
    (
        "fixtures/athenaeum/tx_semantics.json",
        2,
        150,
        &[],
        "49196e925989d9b1ba84d03cdfdbd84369c787bb1ba6534ed3d4ed63e4583a3e",
    ),
    (
        "fixtures/athenaeum/tx_semantics.json",
        3,
        150,
        &[],
        "d615454bb1f29c73b425bb222fab52c57ef841029498645d6e08c76d33590f42",
    ),
    (
        "fixtures/athenaeum/tx_semantics.json",
        4,
        150,
        &[],
        "f0c5c05b8cdb8f5eb6c17edff146c584ecfc67229dc09eee186b83cd6a1d8f3a",
    ),
    (
        "fixtures/athenaeum/index_semantics.json",
        1,
        60,
        &[],
        "e1bbc61ff28a73e6e4375d01cc6871d539649a227b15f3c72cf91fa0d168a312",
    ),
    (
        "fixtures/athenaeum/index_semantics.json",
        2,
        60,
        &[],
        "151da1fd85a7653995268e6afec26cbce496a62ef7d20495d4623526dc82a98a",
    ),
    (
        "fixtures/athenaeum/index_semantics.json",
        3,
        60,
        &[],
        "3ff6fccde0221e98b6167cae5e205953f1c2a0c7271a9193105b665461b3f9e8",
    ),
    (
        "fixtures/athenaeum/index_semantics.json",
        1,
        60,
        &[("max_predicate_evals_observe", 90)],
        "3d1682ae5419c229855463ec55ec59f6d78b44eebc188339721e80583eb60d90",
    ),
    (
        "fixtures/athenaeum/index_semantics.json",
        2,
        60,
        &[("max_predicate_evals_observe", 170)],
        "eb0a890d42c60c5274f31764bd8643dc89a351f1c67c6bec41485981aa344245",
    ),
    (
        "fixtures/athenaeum/index_semantics.json",
        3,
        60,
        &[("max_predicate_evals_observe", 240)],
        "73c8285b7a9f34804e84a54a25928faae6a989d488242195ceef705abfa1f8c5",
    ),
    (
        "fixtures/athenaeum/index_semantics.json",
        4,
        60,
        &[("max_affordances_total", 6)],
        "aa627779aa29efb348e8605f738aaa0a22dcfc06fa879017e0d5eb75eab2321e",
    ),
    (
        "fixtures/athenaeum/athenaeum_scoped_20.json",
        1,
        60,
        &[],
        "3b663ce66d6d8fa74775816be0666d855841fe23bda2bdf7d08465351075f878",
    ),
    (
        "fixtures/athenaeum/athenaeum_scoped_20.json",
        2,
        60,
        &[("max_predicate_evals_observe", 45)],
        "f73618757903825342a516ff12c47874187b3efd1887811884e5ecf77605f46c",
    ),
    (
        "fixtures/athenaeum/athenaeum_scan_20.json",
        1,
        60,
        &[],
        "e6c4ca50c7d2c608e0dbef5043a494fda80aed79c706d06f2d2912a1bf63c3fb",
    ),
    (
        "fixtures/athenaeum/athenaeum_scan_20.json",
        2,
        60,
        &[("max_predicate_evals_observe", 19)],
        "09a05c74ede07d8696743d4575f037af3e987984616c97cbbabd792b60e0de30",
    ),
    (
        "fixtures/athenaeum/athenaeum_cast_20.json",
        1,
        60,
        &[],
        "5b2ab7e7dd692b0915b515910600cb6eb7ba27dbebe61d1fe77677f1ef2565c8",
    ),
    (
        "fixtures/scenarios/merchants_stall.json",
        1,
        100,
        &[],
        "66cf6c39ea0fd1f235dd8fe87ec9970b863c94cafd97bd11c850e6e8fb78eb8b",
    ),
    (
        "fixtures/scenarios/merchants_stall.json",
        2,
        100,
        &[],
        "1823cc85bab0f9bf28cff4fead38deae933c765252bfe711d8ff2e14155c57a9",
    ),
    (
        "fixtures/scenarios/the_relay_tape.json",
        1,
        100,
        &[],
        "81de5301545eb27d1d161827f974e32233600b003f8b90a708631cedc37ee694",
    ),
    (
        "fixtures/scenarios/the_witness.json",
        1,
        100,
        &[],
        "bfc86258c31a095232bbb4e6adef1ac5a178febfe1b218a513ce33e91df6ae46",
    ),
    (
        "fixtures/scenarios/locked_door.json",
        1,
        100,
        &[],
        "37b9d20d95953772f3b9f2964d2ccfd5bf5b04f6eaa0b429e60131020af32bb8",
    ),
    (
        "fixtures/scenarios/errant_record.json",
        1,
        100,
        &[],
        "6d35740996242d241e04d05d8b9a3e22c7a4b5824b2fd40b0a1f1d484c2288cc",
    ),
    (
        "fixtures/athenaeum/hub_semantics.json",
        1,
        40,
        &[],
        "ce20a83e9e576c5f18106a730f2a550db59975831370e1fcf9d8a94f53ab55ee",
    ),
    (
        "fixtures/athenaeum/hub_semantics.json",
        2,
        40,
        &[],
        "13c6911bb13e103ae56e16734474068dbeb93b66a2d4b829a1807406942fcb04",
    ),
    (
        "fixtures/athenaeum/hub_semantics.json",
        3,
        40,
        &[("max_predicate_evals_observe", 300)],
        "43c71cda3b93f654c3c5411c9af3837734e1de927f87f0956b625b9fab7707f9",
    ),
    (
        "fixtures/athenaeum/hub_semantics.json",
        4,
        40,
        &[("max_predicate_evals_observe", 1000)],
        "37d84b026880bfb07291cd1c553039ab464e7c2bcaf063e1dd6e6a6cac754c44",
    ),
    (
        "fixtures/athenaeum/hub_semantics.json",
        5,
        40,
        &[
            ("max_affordances_total", 500),
            ("max_predicate_evals_observe", 100000),
        ],
        "dd7295d954d80614f89e46e911cf214a3a8184b85bf9bb47ec4a66bac639ea63",
    ),
    (
        "fixtures/athenaeum/hub_semantics.json",
        6,
        40,
        &[("max_predicate_evals_observe", 40)],
        "422b27f628aeae900deb37b78871aa981ec448e2c6c364be739c4b893a2477de",
    ),
];

#[test]
fn traces_match_the_pre_overlay_build_byte_for_byte() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut bad = Vec::new();
    for (path, seed, steps, ov, want) in CASES {
        let raw = std::fs::read(root.join(path)).unwrap();
        let ov: Vec<(String, usize)> = ov.iter().map(|(k, v)| (k.to_string(), *v)).collect();
        let out = driver::run_trace(&raw, *seed, *steps, &ov);
        let got = format!("{:x}", Sha256::digest(out.as_bytes()));
        if &got != want {
            bad.push(format!("{path} seed {seed} {ov:?}: {got}"));
        }
    }
    assert!(
        bad.is_empty(),
        "traces diverged from the pre-overlay build:\n{}",
        bad.join("\n")
    );
}
