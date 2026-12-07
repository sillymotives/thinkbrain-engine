# Combined `play-text` heap measurement on Clean Slate #58 (evidence, not a qualification)

Exact head: `dff85efbd9c50ce75b863a06d368b8998cb637476c8f78e4a9527fef665bb75b`. Method: a scratch copy of that commit with `play-text-instrumentation.patch` applied (an exact counting global allocator plus stage marks in `cmd_play_text`; `forbid(unsafe_code)` lifted in the scratch copy only; **never committed to the candidate**). Release build, cloud Linux x86-64, one run per case, heap bytes only. Stages are the ones the command really runs: bounded read of the source, `author::emit_core`, `compile_world_bytes_with_limits`, bounded read of aliases, `text::Adapter::compile` (which re-parses the emitted core), then `Session::new`. "Peak" is the high-water mark since process start; "retained" is live heap at that point.

| Case | Source / aliases | Result | Peak heap | Retained after `Session::new` |
| --- | --- | --- | ---: | ---: |
| Errata (real world), conservative | 185,313 B / 95,919 B (about 1,002 of the 1,024 route cap) | prepared | **4.70 MB** | 1.82 MB |
| Errata with the largest alias file the route cap accepts | 185,313 B / 97,690 B | prepared | 4.73 MB | 1.85 MB |
| Errata with a 512 KB alias file (6,028 routes) | 185,313 B / 511,966 B | **refused** (generic player message) | 8.09 MB (cost of refusing) | 0 (924 B) |
| Largest conservative-admitted entity world: 256 entities, 30 overrides each | 117,749 B / empty routes | prepared | 2.19 MB | 0.85 MB |
| `workshop-experimental`, dense predicates (64 actions, 2,184 `prop_eq` terms each) | 8,119,349 B / empty routes | prepared | **135.3 MB** (16.7x source) | 17.7 MB |

Where the big case spends it: the `emit_core` stage alone peaks at 114.0 MB; `Adapter::compile`'s re-parse of the emitted core lifts the peak to 135.3 MB; the compiled world and adapter then settle to 17.7 MB retained. Whole-process maximum resident set for that big case, from `wait4`: 178,924 KiB (about 175 MiB). The same compile-only measurement (m11v2, `open_horizon/E`, a similar dense shape) was 58.4 MB, so this command's full path costs roughly 2.3x the compile alone.

Reading it: at the **conservative default** the combined path is small (about 5 MB peak for a real, near-route-cap world such as Errata). At the **`workshop-experimental` ceiling** it is large (135 MB heap, about 175 MiB RSS on desktop x86-64), which fits its label as a creator-experiment profile that is not a qualified Reader profile. `play-text` and the author layer are the creator CLI path; this is not a measurement of the Reader.

## Not measured, not claimed

- Whole-process RSS for the small cases: Linux keeps the pre-exec parent's high-water mark in a `wait4` child, which put a floor of about 13 MiB under them, so only the large case's RSS above is meaningful.
- Any wasm32, browser, Pixel or 3 GB emulator number; repeated sessions; the interactive loop's own allocation during play (preparation only).
- Why `play-text` on the 256-entity case exits with status 1 when stdin is empty: preparation succeeded (the marks show `session_new`); the interactive loop's end-of-input status was not investigated.
- Worlds other than these five; larger real worlds (Secret port, Last Orders) were not run.
