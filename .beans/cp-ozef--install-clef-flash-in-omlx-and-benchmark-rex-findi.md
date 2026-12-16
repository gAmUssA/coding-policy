---
# cp-ozef
title: Install Clef Flash in oMLX and benchmark Rex finding comparisons
status: completed
type: task
priority: normal
created_at: 2026-12-16T08:08:15Z
updated_at: 2026-12-16T08:13:50Z
---

- [x] Verify and install compatible model data in oMLX.
- [x] Label redacted historical comparisons before inference.
- [x] Measure grouping errors, abstentions and latency through the installed Rex helper.
- [x] Record rollout decision and verify local state.

## Summary of Changes

Keep decision advice off by default under ADR 0072. Installed [MLX Clef Flash 4-bit](https://huggingface.co/mlx-community/clef-flash-4bit/tree/b5adbe2c3a95200d4bf04a0727c8ec457157d5e1) as model data only. Checked 12 files against their published digests. The oMLX 0.8.5 decision engine loaded the model locally. After restarting the idle managed server, its inventory gained only clef-flash-4bit. A synthetic comparison through the installed v3.21.0 helper reached that server. No hosted inference or changes to the model default.

### Replay

Across 13 historical candidates with objections from multiple roles, take the first blocking finding per role and compare all role pairs on the same candidate. Manually label redacted paraphrases before inference. The 25 pairs contain 13 duplicates and 12 distinct findings. Swap the report order as a sensitivity check. These are correlated examples, with no independent second labeler or examples explicitly labeled outside or unclear.

- The installed Rex helper abstained on all 25 pairs in original order. Reversed, it identified one true duplicate and abstained on 24. No false matches, but insufficient coverage for daily use.
- Warm end-to-end latency across the 50 calls was 114 ms median and 135 ms p95. A separate first cold request hit the five-second timeout. The model loaded at about 6.1 GB.
- A two-option choice at the same threshold identified no duplicates. A native yes/no question with plain text recovered six duplicates in original order and two in reverse, with only two consistent matches and no false matches. These exploratory prompt changes used the same sample. No production prompt or threshold changed.
- Redacted inputs, labels, per-call times and scores remain local in the clef-2026-12-16 benchmark folder. Never send raw worker reports to a provider.
