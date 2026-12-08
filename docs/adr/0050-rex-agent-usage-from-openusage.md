# Rex Agent Usage From openusage

## Status

accepted

## Date

2026-12-08

## Context

Issue #185 asks the Rust team lead to stop seating an agent kind that is out of quota.
`suggest` ranked the installed kinds by seats held and a task-and-role rotation only, so
the lead learned a kind was exhausted when its worker stalled. The operator chose the
`openusage` CLI as the source (0.8.2-beta.3 checked): it prints what the OpenUsage app last
fetched as `openusage.limits.v2` JSON, never refreshes, signs in or reads a credential, and
exits 0, 2 for bad arguments or 4 when nothing was fetched. Provider entries are keyed by
account id, and `displayName` and `plan` can hold email addresses. Resource names differ per
provider, per-model windows exist beside account-wide ones, `utilization` (0 to 1) appears
only on bounded consumption, and an entry older than 10 minutes is `stale`.

Options considered: a usage field in the task record, a usage cache file, querying each
agent's own CLI, and one bounded read-only `openusage` run per command. ADR 0046 derives the
board's stages from records alone.

## Decision

`suggest`, `status` and `board` each run `openusage` at most once, read-only, from
`REX_TEAM_OPENUSAGE_BIN` or `PATH`, bounded by a named timeout and output cap
(`skills/rex-teamlead/rexlead/src/usage.rs`). It is optional and never installed.

- Kind mapping: claude, codex and copilot read their own provider kind, grok reads `cursor`
  (Grok Build), agy reads `antigravity`, and pi runs locally, so usage does not apply to it.
- Only the account-wide windows the agent uses count; per-model windows are ignored, as
  `suggest` takes no model. Several accounts of one kind count by their highest window.
- A listed window the provider omits is not evidence either way: providers legitimately
  lack some (codex may report only `weekly`). One valid counted window with the rest omitted
  is a complete reading; all omitted is unknown. A window that is present without a valid
  utilization makes the kind unknown, unless another valid window already reaches the limit.
- Unknown usage is any failure to read, another schema, no entry, a stale or expired entry,
  or no valid counted window. It is usable, ranked last, never counted as free, and carries a
  fixed `reason` name (`not_found`, `timeout`, `exit`, `malformed`, `unsupported_schema`,
  `stale`, `no_window`), never child output. A spawn or read error or output past the cap
  also adds a warning.
- The child starts with the worker API-key variables removed, as a worker does.
- `suggest` excludes a kind at `LIMIT_UTILIZATION` or above of any counted window, naming the
  window and its reset. Eligible kinds order by seats, then known usage with the most room,
  then unknown, then the existing rotation; room compares raw utilization, and the whole
  percent is for display. A seated role keeps its kind and its `note` names the window.
- `status` adds `usage` to each worker; `board` adds a `usage` object and a usage section to
  `markdown`. The board's stages still come from records alone, as ADR 0046 decided; usage
  is its one live reading. The board output stays `schema_version` 1: `usage` is optional
  for readers, and a missing kind reads as unknown.
- No account id, `displayName`, plan or other openusage string is output, logged or stored.
  The record schema does not change.

## Consequences

The lead skips an exhausted kind before seating it, and missing openusage changes nothing
but ranking. Usage is a live reading, not part of the round's record, so two runs may pick
differently as windows fill and reset. Each of the three commands can take up to the
openusage timeout longer. A new provider kind, resource name or schema needs a code change
here; an unknown schema degrades to unknown usage, never to a failure. Per-model windows
stay unread until `suggest` takes a model.
