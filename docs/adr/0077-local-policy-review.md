# Run the policy review locally through Rex

## Status

accepted

## Date

2026-12-17

## Context

The hosted Codex reviewer can finish without a verdict when subscription authentication expires. The maintainer already has signed-in CLIs and wants independent review without coordinating a team. Renewing the hosted credential would retain that maintenance burden. Removing review altogether would lose the independent check.

## Decision

Enroll this repository with `.github/workflows/rex-policy.md` and retire its Codex workflow. The release watcher recognizes the marker on the PR base or head and runs one owner-authorized reviewer through Rex on same-repository changes. A pass applies to one watch and one base and head pair. CI and the advisory Claude quality workflow continue unchanged. Existing hosted consumers keep their enrollment under [ADR 0067](0067-codex-lane-owed-where-enrolled.md).

## Consequences

The local reviewer needs no Actions credential. The selected CLI can use hosted inference. Review results stay with the operator and cannot satisfy GitHub branch protection. Direct merges outside the watcher bypass local enforcement. Removing a marker still requires review of that PR. A missing result stops delivery.
