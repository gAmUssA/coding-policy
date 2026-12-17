---
# cp-x9cx
title: Evaluate local Laya and Kev for Rex comparisons
status: completed
type: task
priority: normal
created_at: 2026-12-16T13:36:31Z
updated_at: 2026-12-16T13:44:04Z
---

- [x] Confirm model identities and local runtime support.
- [x] Replay the frozen comparisons for supported inputs in both orders.
- [x] Verify the results and document limitations without changing defaults.

## Summary of Changes

On 2026-12-16, ran 400 scored requests locally on Apple Silicon. Used [Laya English and Typed Decisions](https://huggingface.co/convaiinnovations/laya/tree/ed6524f5ce8961e6b8dbd25004fa9b8ac8e80ec5) with mlx-decision 1.4.0 and [Kev 4B](https://huggingface.co/jaredpalmer/kev-4b/tree/6cfce5c2fa4b4bd64026336ab649c5ca78857d52) and [Kev 0.8B](https://huggingface.co/jaredpalmer/kev-0.8b/tree/bf75a6a8848ea6960ff2ed108d9ed44c2941174f) with the [Kev MLX backend](https://github.com/jaredpalmer/kev/tree/3293aa87b21a121ea36939f684e740e9d1de9cc6). Verified 52 files against upstream digests. The selected decision checkpoints take text. No screenshot or hosted calls.

Replayed the 25 frozen pairs from cp-ozef in both orders. A temporary loopback adapter let the installed v3.21.0 Rex helper use each checkpoint. At the shipped thresholds, all four deferred all 25 pairs when both orders had to agree. Laya English gave one correct distinct answer in one order only.

For the experimental yes/no test, verified the plain text template and duplicate question key by reproducing all 50 earlier Clef scores. Require both scores at least 0.80 for a duplicate or both at most 0.20 for distinct. Times are warm median milliseconds per single native call.

| Checkpoint | Duplicates found / 13 | Distinct found / 12 | False merges | False splits | Deferred | ms |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Laya English | 0 | 4 | 0 | 3 | 18 | 7.1 |
| Laya Typed Decisions | 0 | 0 | 0 | 0 | 25 | 6.8 |
| Kev 4B | 0 | 4 | 0 | 0 | 21 | 64.1 |
| Kev 0.8B | 0 | 0 | 0 | 0 | 25 | 16.8 |

Keep Rex advice opt-in. Neither family improves duplicate detection on these 13 correlated, manually labeled candidates. The earlier Decider and d1-2B yes/no results were seven and five consistent duplicates respectively. No independent holdout or threshold tuning. No change to defaults or integration.

Retained scores, checksums, a replay procedure and a browser-tested offline report in the local laya-kev-2026-12-16 benchmark folder. Removed temporary model files and isolated runners.
