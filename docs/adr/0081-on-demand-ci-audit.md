# Measure CI on request using workflow metadata

## Status

accepted

## Date

2027-01-01

## Context

The cp-49hy audit found slow releases, repeated work and a difference between local and hosted type checking. A workflow total alone could not show which jobs ran together. Running a broad historical query on every release would add cost to the path we want to shorten.

## Decision

Keep `ci-audit` separate from release and Rex dispatch. Use the existing signed-in `gh` CLI with read-only GitHub.com endpoints and Python's standard library. Select one workflow and event per bounded sample. Separate successful first attempts from retries and other outcomes.

The helper reports job start delays, elapsed and runner times, individual last finishes and the gap to the next job. The skill interprets these alongside the dependency graph. It records findings through the existing work-tracking policy and requires a separate decision to change CI.

## Consequences

There is no new credential, service, hook or history store. Metadata cannot prove which commit a checkout actually used or which cases ran. Reviewers still need the workflow and test evidence before consolidating checks. A failure to read a complete sample leaves the estimates unavailable.

The approach draws on [gbasin's guide to CI performance](https://gist.github.com/gbasin/14e1ca2d909ba4bfd388e09a7a9b11fe).
