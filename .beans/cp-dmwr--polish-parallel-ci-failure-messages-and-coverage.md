---
# cp-dmwr
title: Polish parallel CI failure messages and coverage
status: todo
type: task
priority: low
created_at: 2027-01-01T05:09:25Z
updated_at: 2027-01-01T05:09:25Z
---

Advisories from both reviews of #281, cp-rnba. Address during the next CI edit. The dry run and timings are recorded on that PR. ADR 0057 was superseded through 0064 by 0065, which retains the exact-source guarantee referenced in 0080.

- [ ] Include each available group setup diagnostic in the combined JSON error and keep exit 2. Add a missing-jq regression case. A two-suite fixture with jq absent from PATH already returned exit 2, zero suites and the expected error in a manual check.
- [ ] Print a rerun-all-jobs diagnostic on a publish checkout mismatch. Preserve the Apple Silicon runner constraint by the macOS jobs and clarify the ADR lineage when editing the release explanation.
