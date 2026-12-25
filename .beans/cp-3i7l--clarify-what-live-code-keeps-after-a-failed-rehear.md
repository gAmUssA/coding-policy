---
# cp-3i7l
title: Clarify what live-code keeps after a failed rehearsal
status: completed
type: task
priority: low
created_at: 2026-12-25T05:13:42Z
updated_at: 2026-12-25T19:19:06Z
---

Follow-up to cp-p0p9 and PR #276. The release review on 93b2fc8 noted that skills/live-code/references/guide.md suggests inspecting a failed step with --keep. In skills/live-code/live_code.py, temporary_replay runs reset before preserving the workspace. Reset may remove the failed step’s data, and the helper drops command output.

- [x] Clarify that --keep retains the workspace after reset. Suggest rerunning the command off-screen for diagnostics.
- [x] Check the wording against a disposable failing rehearsal with a reset that removes its generated file.

Keep the change limited to guidance and its release fragment. Preserve existing reset and log handling.

## Evidence

A disposable offline Git demo with synthetic data ran `rehearse . --keep` and confirmed its preview. The preview exited 3 and the run exited 1. Step 1 wrote `generated.txt`, printed a marker built at run time and exited 7. Reset ran `rm generated.txt && touch reset-ran`.

- The workspace survived the failed run.
- It held `reset-ran` and no `generated.txt`.
- The marker was absent from the preview, the report, stderr and the kept folder.
- Rerunning the step command by hand in the kept folder printed the marker.

The kept folder was then removed.

## Summary of Changes

The guide now says `rehearse --keep` retains the workspace after the reset attempt, that generated files can be gone and that command output is not saved. It directs the presenter to rerun the failing command off-screen. Added a patch changelog fragment. Helper code, reset behaviour and log handling are unchanged.
