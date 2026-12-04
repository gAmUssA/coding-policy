# Rex Seats Pi as a Developer-Only Worker

## Status

accepted

## Date

2026-12-04

## Context

A local `pi` agent running a local model costs no subscription window, and a hand-driven pi tab already built and revised a candidate in a Rex round (issue #93). Rex reports pi's program status natively (`app: pi`, states `idle` and `working`), so state detection and the nonce-bound report delivery need no new code. Pi falls back to its settings default model when the requested one cannot start, so a seat can silently run the wrong model. Its footer shows a display name (`Claude Haiku 4.5 (latest)`, `Flint (rec)`), not the model id.

Options considered:

- **Trust the launch flag.** A fallback model runs unnoticed.
- **Read the active model from pi's session files.** Couples the lead to pi's private storage.
- **Read the footer through `rex capture`.** Public surface, one comparison, fails closed.

## Decision

- `pi` joins the launch table. `--model <provider>/<id>` is required and `--effort` maps to `--thinking`.
- `--model` must be `<provider>/<id>`, both non-empty; a malformed value is a `usage_error`.
- `spawn` captures the tab's footer and refuses with `model_mismatch` unless the footer's model field, the text before the first `│`, names the requested id: the field's words, less a trailing parenthetical such as `(latest)`, equal the id's words whatever separates them. A longer name is another model (`gpt-5-mini` is not `gpt-5`, `llama3.1` is not `llama3`); a display name that does not spell the id is refused and the operator spawns with the id the footer shows. A `:<thinking>` suffix is stripped; an Ollama tag such as `:27b` is part of the id.
- A failed check closes the tab, forgets the worker and removes the worktree and branch the call created (each step runs even if an earlier one fails; an adopted worktree stays), so no worker on the wrong model stays seated and a retry is a fresh spawn. A footer that cannot be read is a refusal too.
- The first `assign` to a pi worker repeats the check, so a worker seated by a `not_ready` spawn or a reconnect is confirmed before it gets a brief.
- The worker record moves to `schema_version` 10, which admits the agent `pi`; an older record naming it is `state_corrupt`, as is a pi worker without a `<provider>/<id>` model or a writer branch.
- Pi is developer-only: a read-only role (reviewer, tester, judge) with `--agent pi` is a `usage_error`, and the independence error lists only claude, codex and grok.
- The allow-all flag for pi is `--approve`, which skips pi's project-local trust dialog (ADR 0037).

## Consequences

- A round can seat a free local developer; a reviewer stays on another kind.
- The footer check proves the model name, not the provider: two providers serving one model id are indistinguishable.
- A footer that draws later than `MODEL_CONFIRM_SEC` is refused; the operator spawns again.
- The host-size gate from issue #71 is not built; the operator names a model the host can run.
