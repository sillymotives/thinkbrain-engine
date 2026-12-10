# Security policy

ThinkBrain is under active development. There is no production support or stable public release line yet. Reports against main and identified development candidates are welcome; please include the affected commit SHA and version or format.

## Reporting a vulnerability

Use GitHub's private vulnerability reporting under the repository's **Security** tab if enabled. If that option is unavailable, ask a maintainer for a private reporting channel without disclosing the vulnerability or any sensitive information in a public issue.

Include a concise description, affected commit, impact, reproduction using a minimal synthetic fixture, and relevant environment details. Redact credentials, personal data, private content and machine-specific secrets. Do not publish exploit details or raw sensitive evidence before coordination with maintainers.

We do not promise a response or fix timetable while the project is experimental.

## Boundaries

Untrusted world data and snapshots must remain bounded, strictly validated and fail closed. The Core must not perform network or filesystem I/O, execute arbitrary scripts or leak creator-only state through player-facing observations. Please report violations of those boundaries, denial-of-service risks, and compromised build or distribution paths.

Never run an unreviewed third-party PR on a trusted developer machine or a persistent runner with privileged access. Keep tokens least-privileged; do not commit credentials or signing keys. Security review and exact-head qualification remain part of the normal engineering gates.
