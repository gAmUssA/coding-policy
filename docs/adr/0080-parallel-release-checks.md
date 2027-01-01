# Run independent release checks on one pinned commit

## Status

accepted

## Date

2027-01-01

## Context

The 18 published releases in the cp-49hy survey took a median 10m12s from merge. Linux waited for both macOS checks. The checks share source files and need no output from one another.

Reusing a successful push run by branch name would break the source guarantee in [ADR 0065](0065-acr-publish-path-behind-a-switch.md). On PR #250 the main tests checked b19d659 while the queued publisher picked up 7bf6e00. Selecting fewer tests would also miss inputs read at runtime.

## Decision

Within the existing release queue, pin the current main on push or the dispatch commit for a rehearsal. Run the cold Rust crate checks, the bootstrap tests and Linux validation in separate read-only jobs on that commit. Require the pin and all three jobs to succeed before the final job checks out the same commit. Keep the tip checks, publication switch, dispatch dry run and push-only writes.

On Linux, run the suites under `skills/` alongside the remaining suites after diagnostics. Discover once, preserve the individual proof checks and join both results on the same runner. Default local execution stays serial.

## Consequences

This costs an extra macOS checkout and setup. Runner availability can limit the time saved. Keep both main workflows and measure elapsed time separately from runner minutes. A failed or missing group cannot authorize a release. Omitting `--parallel` restores serial suite execution without changing discovery.
