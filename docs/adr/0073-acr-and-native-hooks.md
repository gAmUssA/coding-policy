# Distribute guidance with ACR and keep native hooks separate

## Status

accepted

## Date

2026-12-16

## Context

ACR 0.18 declares hook events across adapters. Declaring Stop at that level would widen a blocking gate beyond Claude Code and Codex. Shared hooks also conflict with some Grok combinations. Keeping the former package manager for this purpose would retain two update paths.

## Decision

Use ACR for rule activation, skills and consumer freshness. Keep the native rule index, versions and agent-specific hook declarations in `.native-plugin/plugin.json`. The Codex marketplace reads the same source tree. Native clients can explicitly render the selected hook groups from a trusted checkout. Remove the legacy registry hooks, publishing checks and onboarding helpers. Retain historical ADRs and evaluation fixtures.

## Consequences

One release assembler stamps all three version fields. The native checkout must stay available for installed commands. Guidance installation alone grants no hook permissions. Unenrolled clients follow the equivalent checks in the rules.
