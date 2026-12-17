# Keep round evidence on the existing Rex board

## Status

accepted

## Date

2026-12-16

## Context

The operator uses Trellis for the Beans backlog and Rex tabs. A separate dashboard would require another window and a second refresh mechanism. Worker records disappear on teardown, before release.

## Decision

Expose optional versioned round detail on the read-only board. Save a bounded summary alongside the checked task under its existing lock. Only the lead reports decisions and release observations, each tied to the latest checked commit. Trellis joins rows to beans by project and task, and presents them alongside live agent status.

## Consequences

Older board readers ignore the extra fields. Older tasks can lack detail. The summary excludes arguments, output, screenshots and reasoning. Every new check resets observations. The lead can report a release after teardown. No gate, repair allowance or merge permission depends on dashboard data.
