---
# cp-nbuv
title: Bound Rex repairs across handoffs and surface open gates
status: completed
type: feature
priority: normal
created_at: 2026-12-16T00:40:52Z
updated_at: 2026-12-16T00:55:01Z
---

Implement cp-l3yf convergence before local arbitration. Work with cp-spms and cp-jhhz.

- [x] Enforce budget, explicit progress and stop across writers
- [x] Keep blocking advisers visible and align the lead sequence
- [x] Verify behavior, compatibility and delivery checks locally

## Summary of Changes

Bound the default repair budget to two across all writers and require progress evidence for the second. A stop or exhausted budget covers plain assignments. Read-only roles share a candidate and return one set of findings. The board waits for seated advisers. See ADR 0071, cp-spms and cp-jhhz.

The regression fixtures reproduced the old restart, replacement and board faults before the changes. The full runner passed 60 suites. The focused dispatch suite passed all 51 cases including a final malformed evidence test. CI-pinned diagnostics passed. The owner's ledger command migrated isolated copies of 47 schema 15 records without altering existing fields. No live team or model was started.
