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
- `spawn` captures the tab's footer and refuses with `model_mismatch` unless it names the requested model, comparing letters and digits only. A `:<thinking>` suffix is stripped; an Ollama tag such as `:27b` is part of the id.
- Pi is developer-only: a read-only role (reviewer, tester, judge) with `--agent pi` is a `usage_error`, and the independence error lists only claude, codex and grok.
- The allow-all flag for pi is `--approve`, which skips pi's project-local trust dialog (ADR 0037).

## Consequences

- A round can seat a free local developer; a reviewer stays on another kind.
- The footer check proves the model name, not the provider: two providers serving one model id are indistinguishable.
- A footer that draws later than `MODEL_CONFIRM_SEC` is refused; the operator spawns again.
- The host-size gate from issue #71 is not built; the operator names a model the host can run.
