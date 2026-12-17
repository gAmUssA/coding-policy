---
# cp-y5x2
title: Benchmark Perplexity Decider Flash and Liquid d1 for Rex and screenshot comparisons
status: completed
type: task
priority: normal
created_at: 2026-12-16T08:21:48Z
updated_at: 2026-12-16T08:29:13Z
---

- [x] Verify available model variants and isolated local inference.
- [x] Replay the frozen Clef pairs with both report orders.
- [x] Test screenshot pairs with labeled visual changes and controls.
- [x] Record results, limits and rollout recommendation.

## Summary of Changes

Keep default advice off. No shipped changes. Ran [Perplexity Decider Flash v1.2](https://huggingface.co/perplexity-ai/pplx-decider-flash-v1.2) at original precision with mlx-decision 1.4.0 and Liquid d1-2B, d1-3B, d1-Omni-2B and d1-Omni-600M at 8-bit with mlx-vlm 0.8.5. Verified 51 model files against revision digests. All inference ran locally. A temporary loopback adapter selected each loaded model for the installed Rex helper. Reused cp-ozef text results for 4-bit Clef and benchmarked its vision head through oMLX 0.8.5.

Replayed the original 25 manually labeled pairs from 13 candidates in both orders. No model confidently recognized a duplicate in both orders with the shipped four-way prompt. The experimental yes/no prompt gave Decider seven stable true matches out of 13. It falsely grouped a distinct pair in reverse order only. Liquid d1-2B recognized five in both orders and made no false match in either order. Clef recognized two. No independent test set.

### Screenshot matching

Captured four browser screens from one synthetic template. Each had three controls and five changes. For a match require a score of at least 0.80 in both orders, for a difference at most 0.20 in both. Otherwise refer to review. The table counts each pair once.

| Model | Controls matched / 12 | Changes detected / 20 | False matches | False differences | To review |
| --- | ---: | ---: | ---: | ---: | ---: |
| Decider Flash | 12 | 13 | 0 | 0 | 7 |
| Clef Flash | 12 | 11 | 0 | 0 | 9 |
| d1-2B | 12 | 0 | 0 | 0 | 20 |
| d1-Omni-2B | 0 | 0 | 0 | 0 | 32 |
| d1-3B | 12 | 1 | 8 | 0 | 11 |
| d1-Omni-600M | 0 | 20 | 0 | 12 | 0 |

Both Decider and Clef accepted all four missing buttons with the reference shown first. Reversing the order moved all four cases to review under the agreement rule. Keep deterministic UI checks for required controls and values. Timing varies with runner and precision. Retained the local report, screen fixtures, revision IDs, scores and raw answers under decision-2026-12-16. No historical reports or private screenshots were uploaded.
