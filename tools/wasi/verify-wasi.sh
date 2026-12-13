#!/usr/bin/env bash
set -euo pipefail

# Reproducible functional WASI qualification for ThinkBrain (BABEL-003 Landfall).
# Executes Core and Workshop test suites plus byte-for-byte native vs WASI
# differential checks (replay, authoring lowering, grammar/read-only play-text,
# and cross-target snapshot persistence).

REPO_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
WASMTIME_BIN="${WASMTIME:-$(command -v wasmtime || true)}"

if [[ -z "${WASMTIME_BIN}" || ! -x "${WASMTIME_BIN}" ]]; then
  echo "error: wasmtime runtime not found. Set WASMTIME=/path/to/wasmtime or add wasmtime to PATH." >&2
  exit 1
fi

cd "${REPO_ROOT}"

echo "=== ThinkBrain WASI Qualification ==="
echo "rustc:    $(rustc --version)"
echo "target:   wasm32-wasip1"
echo "wasmtime: $("${WASMTIME_BIN}" --version)"
echo "repo:     $(git rev-parse --short HEAD 2>/dev/null || echo 'non-git')"

if ! rustup target list --installed | grep -qx "wasm32-wasip1"; then
  echo "error: rust target wasm32-wasip1 is not installed for the active toolchain." >&2
  echo "hint:  rustup target add wasm32-wasip1" >&2
  exit 1
fi

WASI_RUNNER="${WASMTIME_BIN} --dir=. --dir=${REPO_ROOT}::${REPO_ROOT}"

echo ""
echo "--- 1. thinkbrain-core test suite on wasm32-wasip1 ---"
CARGO_TARGET_WASM32_WASIP1_RUNNER="${WASI_RUNNER}" \
  cargo test --target wasm32-wasip1 -p thinkbrain-core --locked -- --test-threads=1

echo ""
echo "--- 2. thinkbrain-cli Workshop & Babel unit tests on wasm32-wasip1 ---"
CARGO_TARGET_WASM32_WASIP1_RUNNER="${WASI_RUNNER}" \
  cargo test --target wasm32-wasip1 -p thinkbrain-cli --bin thinkbrain --locked -- --test-threads=1

echo ""
echo "--- 3. Build native and wasm32-wasip1 release CLIs ---"
cargo build --release --locked -p thinkbrain-cli
cargo build --release --locked -p thinkbrain-cli --target wasm32-wasip1

NATIVE_BIN="${REPO_ROOT}/target/release/thinkbrain"
WASI_BIN="${REPO_ROOT}/target/wasm32-wasip1/release/thinkbrain.wasm"
echo "native release bytes: $(wc -c < "${NATIVE_BIN}") (gzip -9: $(gzip -9 -c "${NATIVE_BIN}" | wc -c))"
echo "wasi   release bytes: $(wc -c < "${WASI_BIN}") (gzip -9: $(gzip -9 -c "${WASI_BIN}" | wc -c))"

TMPDIR_WORK="$(mktemp -d "${TMPDIR:-/tmp}/thinkbrain-wasi-verify.XXXXXX")"
trap 'rm -rf "${TMPDIR_WORK}"' EXIT

run_wasi() {
  "${WASMTIME_BIN}" --dir=. --dir="${TMPDIR_WORK}::${TMPDIR_WORK}" "${WASI_BIN}" "$@"
}

compare_outputs() {
  local label="$1"
  local a="$2"
  local b="$3"
  if ! cmp -s "${a}" "${b}"; then
    echo "FAIL: native vs WASI mismatch for ${label}" >&2
    diff -u "${a}" "${b}" | head -n 40 >&2
    exit 1
  fi
  echo "PASS [byte-identical]: ${label} ($(wc -c < "${a}") B, sha256=$(sha256sum "${a}" | cut -d' ' -f1))"
}

echo ""
echo "--- 4. Byte-for-byte Native vs WASI: six micro-worlds validate & deterministic replay ---"
SCENARIOS=(
  "fixtures/scenarios/locked_door.json:fixtures/scenarios/locked_door_events.json"
  "fixtures/scenarios/errant_record.json:fixtures/scenarios/errant_record_events.json"
  "fixtures/scenarios/the_witness.json:fixtures/scenarios/the_witness_events.json"
  "fixtures/authoring_trial/trial_world.json:fixtures/authoring_trial/trial_events.json"
  "fixtures/scenarios/merchants_stall.json:fixtures/scenarios/merchants_stall_events.json"
  "fixtures/scenarios/the_relay_tape.json:fixtures/scenarios/the_relay_tape_events.json"
)

for pair in "${SCENARIOS[@]}"; do
  world="${pair%%:*}"
  events="${pair##*:}"
  name="$(basename "${world}" .json)"

  "${NATIVE_BIN}" validate "${world}" --json > "${TMPDIR_WORK}/val_${name}.native"
  run_wasi validate "${world}" --json > "${TMPDIR_WORK}/val_${name}.wasi"
  compare_outputs "validate ${name}" "${TMPDIR_WORK}/val_${name}.native" "${TMPDIR_WORK}/val_${name}.wasi"

  "${NATIVE_BIN}" run "${world}" --events "${events}" --seed 42 --json > "${TMPDIR_WORK}/run_${name}.native"
  run_wasi run "${world}" --events "${events}" --seed 42 --json > "${TMPDIR_WORK}/run_${name}.wasi"
  compare_outputs "run ${name} (seed 42)" "${TMPDIR_WORK}/run_${name}.native" "${TMPDIR_WORK}/run_${name}.wasi"
done

echo ""
echo "--- 5. Byte-for-byte Native vs WASI: authoring lowering (compile --emit-core) ---"
"${NATIVE_BIN}" compile fixtures/authoring/curiosity_workshop.json --emit-core > "${TMPDIR_WORK}/curiosity.native.core.json"
run_wasi compile fixtures/authoring/curiosity_workshop.json --emit-core > "${TMPDIR_WORK}/curiosity.wasi.core.json"
compare_outputs "compile curiosity_workshop --emit-core" "${TMPDIR_WORK}/curiosity.native.core.json" "${TMPDIR_WORK}/curiosity.wasi.core.json"

echo ""
echo "--- 6. Byte-for-byte Native vs WASI: grammar, read-only observations, selectors, diagnostics, and presentation ---"
cat > "${TMPDIR_WORK}/babel_wasi_sidecar.json" <<'EOF'
{
  "schema_version": "thinkbrain-text-exp-1",
  "world_id": "curiosity_workshop",
  "phrases": {
    "inspect": ["examine", "look at"]
  },
  "lexicon": [
    {"entity": "beekeeper", "phrases": ["beekeeper"]},
    {"entity": "hive", "phrases": ["hive"]},
    {"entity": "hidden_item", "phrases": ["relic"]}
  ],
  "patterns": [
    {"template": "greet {target}", "action_id": "greet_beekeeper"},
    {"template": "tend {target}", "action_id": "tend_hive"}
  ],
  "reads": [
    {
      "template": "room",
      "view": "things",
      "inline_lists": true,
      "header": ["=== WORKSHOP ==="],
      "show_view_title": false
    }
  ],
  "diagnostics": [
    {"template": "greet {*x}", "lines": ["Nothing named '{x}' is greetable here."]}
  ],
  "presentation": {
    "opening_lines": ["Opening banner from Babel."],
    "refusal_prefix": ""
  }
}
EOF

printf 'room\ngreet relic\ngreet beekeeper\ntend hive\nroom\nq\n' > "${TMPDIR_WORK}/babel_script.txt"
"${NATIVE_BIN}" play-text fixtures/authoring/curiosity_workshop.json --aliases "${TMPDIR_WORK}/babel_wasi_sidecar.json" --seed 42 < "${TMPDIR_WORK}/babel_script.txt" > "${TMPDIR_WORK}/play_babel.native"
run_wasi play-text fixtures/authoring/curiosity_workshop.json --aliases "${TMPDIR_WORK}/babel_wasi_sidecar.json" --seed 42 < "${TMPDIR_WORK}/babel_script.txt" > "${TMPDIR_WORK}/play_babel.wasi"
compare_outputs "play-text curiosity_workshop (grammar+reads+diagnostics+presentation)" "${TMPDIR_WORK}/play_babel.native" "${TMPDIR_WORK}/play_babel.wasi"

printf 'talk to ines\ncompare card with log\ntake seal\namend rye to viable\nstamp rye\ngo north\namend door to vented\nstamp\nq\n' > "${TMPDIR_WORK}/records_script.txt"
"${NATIVE_BIN}" play-text fixtures/synthetic/seed_vault/world.json --aliases fixtures/synthetic/seed_vault/grammar.json --seed 7 < "${TMPDIR_WORK}/records_script.txt" > "${TMPDIR_WORK}/play_records.native"
run_wasi play-text fixtures/synthetic/seed_vault/world.json --aliases fixtures/synthetic/seed_vault/grammar.json --seed 7 < "${TMPDIR_WORK}/records_script.txt" > "${TMPDIR_WORK}/play_records.wasi"
compare_outputs "play-text seed_vault grammar.json (seed 7)" "${TMPDIR_WORK}/play_records.native" "${TMPDIR_WORK}/play_records.wasi"

echo ""
echo "--- 7. Byte-for-byte Native vs WASI: snapshot persistence & cross-target save/restore ---"
"${NATIVE_BIN}" checkpoint fixtures/scenarios/locked_door.json --seed 42 --events fixtures/scenarios/locked_door_events.json --out "${TMPDIR_WORK}/save_native.json" > "${TMPDIR_WORK}/ckpt_report.native"
run_wasi checkpoint fixtures/scenarios/locked_door.json --seed 42 --events fixtures/scenarios/locked_door_events.json --out "${TMPDIR_WORK}/save_wasi.json" > "${TMPDIR_WORK}/ckpt_report.wasi"
compare_outputs "checkpoint report locked_door (seed 42)" "${TMPDIR_WORK}/ckpt_report.native" "${TMPDIR_WORK}/ckpt_report.wasi"
compare_outputs "checkpoint save locked_door (seed 42)" "${TMPDIR_WORK}/save_native.json" "${TMPDIR_WORK}/save_wasi.json"

# Cross-target restore: WASI loads native save, native loads WASI save!
run_wasi checkpoint fixtures/scenarios/locked_door.json --load "${TMPDIR_WORK}/save_native.json" --out "${TMPDIR_WORK}/cross_wasi_from_native.json" > "${TMPDIR_WORK}/cross_report.wasi"
"${NATIVE_BIN}" checkpoint fixtures/scenarios/locked_door.json --load "${TMPDIR_WORK}/save_wasi.json" --out "${TMPDIR_WORK}/cross_native_from_wasi.json" > "${TMPDIR_WORK}/cross_report.native"
compare_outputs "cross-target restore report (native <-> WASI)" "${TMPDIR_WORK}/cross_report.native" "${TMPDIR_WORK}/cross_report.wasi"
compare_outputs "cross-target checkpoint restore (native <-> WASI)" "${TMPDIR_WORK}/cross_wasi_from_native.json" "${TMPDIR_WORK}/cross_native_from_wasi.json"
compare_outputs "restored checkpoint matches original canonical snapshot" "${TMPDIR_WORK}/save_native.json" "${TMPDIR_WORK}/cross_wasi_from_native.json"

echo ""
echo "=== WASI qualification complete: ALL checks passed ==="
echo "Note: thinkbrain-cli integration tests (tests/*.rs) spawn subprocesses via std::process::Command,"
echo "      which is unsupported in WASI preview 1 (no fork/exec); equivalent end-to-end CLI commands"
echo "      are exercised directly above under wasmtime."
