---
# cp-gk87
title: Offer optional Clef, Perplexity Decider and Jev advice on overlapping Rex findings
status: completed
type: feature
priority: normal
created_at: 2026-12-16T06:28:53Z
updated_at: 2026-12-16T06:44:46Z
---

- [x] Verify System One protocols for all three providers.
- [x] Implement bounded opt-in advice, with hosted use separate.
- [x] Test abstention, provider contracts and skill integration.

## Summary of Changes

Integrated a single optional System One comparison at Step 20, off by default. Local Clef and Decider stay on loopback. Jev requires separate explicit approval. No result changes a verdict or allowance. Tested 35 cases including authentication separation and abstention, and real curl requests to a disposable loopback server for both model IDs. No weights were installed and no hosted request was made. Model accuracy remains unmeasured.
