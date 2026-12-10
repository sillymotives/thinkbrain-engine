#!/usr/bin/env bash
# Local development only. Explicit provisional N; never rely on the CLI default.
set -euo pipefail
cd -- "$(dirname -- "${BASH_SOURCE[0]}")/../.."
case "${1:-play}" in
  play)
    if (( $# > 2 )); then
      echo "Usage: $0 play [seed]" >&2
      exit 2
    fi
    exec cargo run --locked -p thinkbrain-cli -- play-text --admission expanded \
      fixtures/second_pint/secret.json --aliases fixtures/second_pint/aliases.json \
      --seed "${2:-42}"
    ;;
  play-factored)
    if (( $# > 2 )); then
      echo "Usage: $0 play-factored [seed]" >&2
      exit 2
    fi
    exec cargo run --locked -p thinkbrain-cli -- play-text --admission expanded \
      fixtures/second_pint/secret.json --aliases fixtures/second_pint/grammar.json \
      --seed "${2:-42}"
    ;;
  compile)
    if (( $# != 1 )); then exit 2; fi
    exec cargo run --locked -p thinkbrain-cli -- compile --admission expanded \
      fixtures/second_pint/secret.json --emit-core
    ;;
  test)
    if (( $# != 1 )); then exit 2; fi
    exec cargo test --locked -p thinkbrain-cli --test second_pint
    ;;
  *)
    echo "Usage: $0 {play [seed]|play-factored [seed]|compile|test}" >&2
    exit 2
    ;;
esac
