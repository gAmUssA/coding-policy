---
# cp-cvmf
title: Evaluate hosted Jev on explicitly authorized inputs
status: completed
type: task
priority: normal
created_at: 2026-12-16T08:37:08Z
updated_at: 2026-12-16T08:41:14Z
---

- [x] Confirm the evaluation scope and the 1Password mapping.
- [x] Check the provider contract and run only approved inputs.
- [x] Record results, limits and rollout recommendation.

## Preparation

Located the TypeSafe mapping in the dotfiles 1Password references. Verified the prior text checksum and the PNG fixtures locally. The full replay would make 50 four-way text calls, 50 yes/no text calls and 64 image calls, comparing each pair in both orders. The operator approved the 25 redacted pairs and 32 synthetic screenshot pairs in both orders. Only the TypeSafe mapping is needed for this run.

## Summary of Changes

On 2026-12-16, ran 164 approved TypeSafe Jev 1.14.0 requests with the TypeSafe credential already available in the shell. The 1Password CLI had no account configured, so no new prompt was needed. Only redacted inputs and synthetic screenshots were submitted. No credential, raw report or personal screenshot was included in the results.

The same pairs as cp-y5x2 ran in both orders. Require both directions to agree at the existing confidence threshold. For yes/no, accept a match at 0.80 or higher and a difference at 0.20 or lower. Otherwise defer.

- Jev detected 20 of 20 screenshot regressions and accepted 11 of 12 controls. It deferred a two-pixel shift. It caught all four missing buttons in both directions where Decider and Clef had each accepted all four with the reference first. Median single-call image latency was 66.7 ms and p95 was 82.4 ms over HTTPS. These four synthetic screens share a template.
- On 25 historical text pairs, neither the shipped question nor the experimental yes/no question consistently matched any of the 13 duplicates. Both consistently separated four distinct pairs and deferred 21. The yes/no prompt matched a different duplicate in each direction. The local Decider found seven stable duplicates and d1-2B found five.
- Keep hosted use opt-in and retain deterministic UI checks. The screen results justify further testing on separately approved examples. No change to the skill or defaults.

Verified all 164 outcomes and all 32 interactive selections in the local jev-2026-12-16 report. The original local benchmark remains unchanged.
