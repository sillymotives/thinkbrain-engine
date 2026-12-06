//! Athenaeum stage 2 equivalence guard.
//!
//! The pinned hashes were produced by the pre-overlay, pre-index build (Ballast head plus the stage 1
//! harness) running the same driver, and were RE-PINNED once at the sparse-persistence cutover
//! (GEM-021 Slice 1): the world digest and the snapshot bytes are part of the trace and moved by
//! design. Behavioural parity (everything but those two) is proved separately and reproducibly by
//! tools/palimpsest/parity_traces.py -- 28/28 cases identical against the pre-cutover build.
//! Original description: Every observation, every player outcome AND author diagnostic,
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
        "ec59b3be1f3558cdfebd2dfe5890d24c25e21e9c314897d1d09662c305c0ca5d",
    ),
    (
        "fixtures/athenaeum/tx_semantics.json",
        2,
        150,
        &[],
        "9410ca69dd345eb20568dca5ccdabc8dda2058ef886384bb61e9d7929e5a5b4c",
    ),
    (
        "fixtures/athenaeum/tx_semantics.json",
        3,
        150,
        &[],
        "f45b6658844e088a4248b32147f9ded5e81195de91722ebf49b4ff1aac9bbbf5",
    ),
    (
        "fixtures/athenaeum/tx_semantics.json",
        4,
        150,
        &[],
        "f5419ae265945c0f79c4fecff7cad47144ee776f5cad282dd88e827257e15155",
    ),
    (
        "fixtures/athenaeum/index_semantics.json",
        1,
        60,
        &[],
        "2f9e75b40821551d8d0ec97794ea1cee0512c7d475566ae8d3b2bce75c1578de",
    ),
    (
        "fixtures/athenaeum/index_semantics.json",
        2,
        60,
        &[],
        "533fc0664be3f0c13c5cc19c568e6740192942b32c46d7d661105262db0184eb",
    ),
    (
        "fixtures/athenaeum/index_semantics.json",
        3,
        60,
        &[],
        "e570d32994ef9eaa118c2c0756c9e60175b0147a15f8277f69593c3f332f873c",
    ),
    (
        "fixtures/athenaeum/index_semantics.json",
        1,
        60,
        &[("max_predicate_evals_observe", 90)],
        "cd9afc6f14eb48913e0f7420d1d33be0bc39ce1a168d222d8a99fac6f7cfded6",
    ),
    (
        "fixtures/athenaeum/index_semantics.json",
        2,
        60,
        &[("max_predicate_evals_observe", 170)],
        "599f8b13d802d1b2bab7c39ff3f487f8daddaf21adc551b64153efec9eb03bd9",
    ),
    (
        "fixtures/athenaeum/index_semantics.json",
        3,
        60,
        &[("max_predicate_evals_observe", 240)],
        "5ea4576178f06878c7d7b8009f447c23573826f3b424aee7bac2d55c0bbd28be",
    ),
    (
        "fixtures/athenaeum/index_semantics.json",
        4,
        60,
        &[("max_affordances_total", 6)],
        "74bd082c898ecdc5f190e086394340c56289d5c009a1f8ab9a1c32bd3e88ce0a",
    ),
    (
        "fixtures/athenaeum/athenaeum_scoped_20.json",
        1,
        60,
        &[],
        "5f763df208d1894644d4aace84e840a679220e4def00688b1ddb8a98c3e836cd",
    ),
    (
        "fixtures/athenaeum/athenaeum_scoped_20.json",
        2,
        60,
        &[("max_predicate_evals_observe", 45)],
        "4689d85017477e2828d56fd3e7a9e98bc062a2e53b3a8952f26d53ad4412c089",
    ),
    (
        "fixtures/athenaeum/athenaeum_scan_20.json",
        1,
        60,
        &[],
        "bb26fb4592cbac2e23547e828c158437912402581d1d7abbbe7ceeee1151d4f7",
    ),
    (
        "fixtures/athenaeum/athenaeum_scan_20.json",
        2,
        60,
        &[("max_predicate_evals_observe", 19)],
        "2c25e4f008cd98dfd06b5435917296af1e1dc826f01a1074836831c13489d867",
    ),
    (
        "fixtures/athenaeum/athenaeum_cast_20.json",
        1,
        60,
        &[],
        "46216e058d9ee97f8af5abf8dc6ede6d72d3a28e88dc46f600dfa77125f9f1ac",
    ),
    (
        "fixtures/scenarios/merchants_stall.json",
        1,
        100,
        &[],
        "2c6bbcc0f98cf6f0f11ead1dc39286fbf8967e6a2e13bf72458b74933603911a",
    ),
    (
        "fixtures/scenarios/merchants_stall.json",
        2,
        100,
        &[],
        "a7440c869a44d28a3163899797b516983ed9dee899be345da7c4691cd23d22c7",
    ),
    (
        "fixtures/scenarios/the_relay_tape.json",
        1,
        100,
        &[],
        "49f907b3a75b910daeea72de49712966ac0ac42852efa6427f8bbf8ce1f90f84",
    ),
    (
        "fixtures/scenarios/the_witness.json",
        1,
        100,
        &[],
        "2103011eef363a1db1353eb603bb3a468d2580a637db7d79c872fa54da0894ff",
    ),
    (
        "fixtures/scenarios/locked_door.json",
        1,
        100,
        &[],
        "46e5bbb6f70b7ea522766f465fdc53dcc8e7050880a3f7c59452bf9a43503fd2",
    ),
    (
        "fixtures/scenarios/errant_record.json",
        1,
        100,
        &[],
        "b700a44bb34f7cda66d649658cbea9e931c16a27aa398a7cff97904f8bf4de29",
    ),
    (
        "fixtures/athenaeum/hub_semantics.json",
        1,
        40,
        &[],
        "f403be15fe1dd7650d1375c50e9f601a336ba151039b074380315aeda958b3f6",
    ),
    (
        "fixtures/athenaeum/hub_semantics.json",
        2,
        40,
        &[],
        "c831b05e740af7dc6855621176da68ccc5baa3ea20497dafbc8f8c3a35f55e51",
    ),
    (
        "fixtures/athenaeum/hub_semantics.json",
        3,
        40,
        &[("max_predicate_evals_observe", 300)],
        "a1985f01aa21f038fba10cd000c4f93f3a7832faa27e2b3bb1964f3ceea6d635",
    ),
    (
        "fixtures/athenaeum/hub_semantics.json",
        4,
        40,
        &[("max_predicate_evals_observe", 1000)],
        "331cfed3dda96e4cedd37d3a053dc97f97dabb74834840a548c63bb2c19084d5",
    ),
    (
        "fixtures/athenaeum/hub_semantics.json",
        5,
        40,
        &[
            ("max_affordances_total", 500),
            ("max_predicate_evals_observe", 100000),
        ],
        "53787265679fa6286e8596b7bddd72e294b5ce2997252cfdbb8cdb4f255e723f",
    ),
    (
        "fixtures/athenaeum/hub_semantics.json",
        6,
        40,
        &[("max_predicate_evals_observe", 40)],
        "dce56d7dca0351bd30ebe78668508b16164ce8b84a6c1c2eba4ee12f0fcbe36d",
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
