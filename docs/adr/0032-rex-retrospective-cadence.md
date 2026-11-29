# Rex Retrospective Cadence

## Status

accepted

## Date

2026-11-30

## Context

ADR 0028 saved retrospectives but left the cadence out, calling it "not ported" because Rex has no scheduler. The operator then chose full parity except what is tied to Herdr's panes, and a cadence is not tied to a pane: Herdr computes when a retrospective is due and tells the lead, without waking an inactive team.

Options considered:

- **A scheduler or timer that opens a retrospective.** Rex rounds are bounded and have no daemon, and Herdr's utility also never wakes an inactive team.
- **A computed advisory the lead reads.** `status` and `standup` already run at resume and between waits.
- **Block commands while a retrospective is due.** A due retrospective is advice; transition coverage (a separate slice) is the blocking form.

## Decision

- `status` and `standup` report `retro: {due, reason, last_at}`, computed from the record and the lead's clock.
- Due means any worker has an assignment and the latest retrospective is `RETRO_INTERVAL_SEC` (24 hours) old or older, or none exists. Work with no usable history is due at once. A team with no assignment is not due.
- The skill tells the lead to run Step 21 when it is due, on resume and between waits. Nothing is scheduled and no command refuses.

## Consequences

- Easier: a long round gets a retrospective prompt without a scheduler, in the commands the lead already runs.
- Harder: nothing enforces it; a lead that ignores the advice has no retrospective until it writes one.
- Later work must honor: transition coverage builds the blocking form on the same retrospective list.
