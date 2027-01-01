# 0084. Keep reader evidence and a verification case in one OpenCode proposal

## Status

accepted

## Date

2027-01-01

## Context

[ADR 0083](0083-opencode-consultation.md) gives the calling agent sole control of the checkout. Free-form reader notes can mix hypotheses with demonstrated failures. A separate judge would add another request and a decision about which proposal to trust.

## Decision

Each local reader can send one claim with confidence, evidence and a check. Keep refutations visible to the caller and out of the lead prompt. Preserve the existing empty note on timeout. In its existing reply the lead examines one failure case and predicts the result on a changed file. The driver validates the fields and file selection. It never executes a proposed check.

## Consequences

Assisted clients can read the extra fields or continue consuming the patch and note strings. A malformed claim or missing verification fails the assisted request. Solo output stays unchanged. The caller tests the change and retains every release obligation. Reader confidence confers no approval or merge authority.
