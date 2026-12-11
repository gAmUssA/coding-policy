# The Codex SessionStart Adapter Runs in Bash With jq

## Status

accepted

## Date

2026-12-11

## Context

`hooks/codex-session-start.py` was the last Python runtime hook. It needed Python 3.11, carried its own process-group and timeout code beside `hooks/bounded-run.sh`, and kept a direct-Python exception in the README. The other session-start and Stop hooks already require Bash and `jq`.

Options considered:

- Keep Python. One more runtime on Codex hosts, two timeout implementations.
- Port to `rexlead`. The hook runs before a cargo build can be assumed.
- Port to Bash on `bounded-run.sh`. The contract and tests carry over.

## Decision

- `hooks/codex-session-start.sh` replaces the Python adapter with the same stdin, argv, stdout and exit contract.
- Child hooks run under `hooks/bounded-run.sh`; the adapter has no process-group code of its own.
- The Codex hook's runtime dependency changes from Python 3.11 to Bash and `jq`. A missing `jq` exits 1 with the install step named.

## Consequences

- One runtime for every hook, one deadline implementation.
- A Codex host without `jq` loses the policy-loading hook until it installs it; the error says so.
- The README's direct-Python exception paragraph for this hook is gone. The rule's carve-out in `rules/dependency-management.md` stays for other repositories.
