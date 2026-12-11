#!/usr/bin/env bash
# Runs every ```sh block of docs/palimpsest/ERRATA-AUTHOR-EXAMPLE.md from the repository root, in
# order, in one shell. Blocks fenced as ```sh oracle run only when ORACLE points at the frozen
# Python checkout. Fails on the first failing command.
set -euo pipefail
cd "$(dirname "${BASH_SOURCE[0]}")/../.."
doc=docs/palimpsest/ERRATA-AUTHOR-EXAMPLE.md
script=$(python3 - "$doc" "${ORACLE:-}" <<'PY'
import re, sys
text = open(sys.argv[1]).read()
out = ["set -euo pipefail"]
for tag, body in re.findall(r"^```sh( oracle)?\n(.*?)^```", text, flags=re.M | re.S):
    if tag and not sys.argv[2]:
        out.append('echo "skipped: oracle block (set ORACLE)"')
        continue
    out.append(body)
print("\n".join(out))
PY
)
blocks=$(grep -c '^```sh' "$doc")
bash -c "$script"
echo "author example: ${blocks} shell blocks run"
