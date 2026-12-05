# Owner-desktop run (pinned toolchain)

Recorded 2026-12-05 by Duncan on the owner's desktop (Intel Core i7-3630QM, 8 threads, ~16 GB RAM, Debian kernel 6.12), **rustc 1.100.1 (the pinned toolchain)**, from branch `docs/adr-003-resource-policy` at `3b096f0` (core sources and `Cargo.lock` hash identical to the cloud run; see `ENVIRONMENT.md`).
Commands: the "Re-run on the pinned toolchain" block in `../README.md`, run from the repository root, plus a copy of the three outputs into this folder.

## Comparison with the cloud run (rustc 1.97.0)

* 372 of 372 runs: bytes, result, world digest, **peak additional heap** and **retained heap** identical to the cloud run. Largest compile peak 495.4 MiB (flat predicate list, 698k nodes), the same as the cloud figure.
* The 62 generated fixtures are byte-identical (`../worlds.sha256`).
* Time and RSS differ as expected. Compile time was about 1.2-1.6x the cloud run on the largest worlds; worst compile 1.03 s (`s_B_named_preds_698k`); largest RSS high-water 552 MiB.

## Scope and caveats

* This is a **desktop** measurement on the pinned toolchain. It is **not** qualification on the 3 GB Android reference device or in browser WASM.
* It measures parse and compile of one document only, as in `../README.md`.
* `results.tsv` here had its header corrected after the run: the original header omitted the `probe_mode` column, so every label from `bytes_in` onward was one column left of its data. Data rows were not touched. The same fix was applied to the cloud `results.tsv` and to `run_all.sh`.
* `ENVIRONMENT.md` had one line corrected by hand (machine note); see the bracketed text in it.
