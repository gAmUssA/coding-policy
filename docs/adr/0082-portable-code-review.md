# Run requested code reviews in the invoking session

## Status

accepted

## Date

2027-01-01

## Context

[Eric Amodio's code-review skill](https://github.com/eamodio/code-review-skill/tree/a51bad7dcfd3624a961650e78a0ffd28848f2a12) pairs review instructions with a workflow that expects Antigravity's agent APIs. Requiring those APIs would exclude other clients. Automatically spawning reviewers would conflict with the operator's control of Rex rounds.

## Decision

Ship an attributed MIT adaptation as one opt-in skill. The current agent reads the target, verifies candidates and applies the review criteria. A Python standard-library helper plans the scope, identifies trusted review blobs, groups files and selects visible findings. It can prepare a GitHub comment draft and has no posting or editing capability.

Only the confirmed default branch supplies review preferences. The agent handles provider access, authorizations and explicit actions separately. Independent review and merge requirements remain with the release skill and Rex.

## Consequences

All clients share the same review levels and verification procedure. No agent profiles, additional provider calls, persistent review state or new CI checks are required by the skill. A solo pass cannot certify independent review. Incomplete coverage must be reported. Claude Code users can name Coding Policy's skill explicitly when a built-in command shares its name.
