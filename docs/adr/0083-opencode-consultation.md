# 0083. Keep OpenCode consultation separate from release authority

## Status

accepted

## Date

2027-01-01

## Context

In [Agent Bench](https://gamov.io/agent-bench/bench-results/opencode-teams/), Inkling and Qwen4 together passed 15 of 18 attempts solo and 15 of 18 with helpers. A Go lead passed nine of nine with Inkling readers. The study lacks a solo Go control. Giving a remote model a checkout would also expand the disclosure boundary.

## Decision

One writer invokes the on-demand skill. Local solo is the default. Explicit team requests run two local readers in parallel and give their notes to one lead. An explicitly approved Go route uses subscription OAuth for the lead only. Temporary OpenCode configurations deny tools. The script sends a bounded file selection and builds a patch from exact text replacements. Only the caller can apply it.

## Consequences

This fits small changes to existing text files. A proposal cannot explore a repository, run its own tests, approve a PR or replace a Rex reviewer. The caller supplies context and verifies the result. Anyone using a hosted parent must account for that parent's visibility separately.
