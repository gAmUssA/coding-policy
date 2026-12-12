# 0069 — Discover push workflows from the merged revision

## Status

accepted

## Date

2026-12-12

## Context

A run list can be empty before Actions queues a run. A caller-supplied list can omit an expected run. The release verifier needs trigger evidence from the merged revision. Bash and jq lack YAML parsing. A separate yq install needs provisioning and version management. Adding a language package and lockfile would introduce a second dependency path for the shell skill.

## Decision

Use Ruby’s standard YAML safe loader to parse the workflow triggers from Git blobs. Use jq to match branch and path filters against the actual base and first-parent diff. Resolve push runs by workflow filename, base and merge SHA. Remove the caller’s ability to assert that no workflow applies.

## Consequences

The verifier and tests require Ruby 2.6+ with standard YAML and JSON when workflows exist. Both CI test jobs pin Ruby via ruby/setup-ruby. Renovate tracks the action and runtime. Ordinary literal, star, double-star, exclusion and ignore filters are supported. Unsupported pattern syntax, unreadable evidence and missing runs block automatic confirmation. This assumes a single merge push with a first parent. External CI still requires separate verification.
