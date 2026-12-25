---
# cp-3i7l
title: Clarify what live-code keeps after a failed rehearsal
status: todo
type: task
priority: low
created_at: 2026-12-25T05:13:42Z
updated_at: 2026-12-25T05:13:42Z
---

Follow-up to cp-p0p9 and PR #276. The release review on 93b2fc8 noted that skills/live-code/references/guide.md suggests inspecting a failed step with --keep. In skills/live-code/live_code.py, temporary_replay runs reset before preserving the workspace. Reset may remove the failed step’s data, and the helper drops command output.

- [ ] Clarify that --keep retains the workspace after reset. Suggest rerunning the command off-screen for diagnostics.
- [ ] Check the wording against a disposable failing rehearsal with a reset that removes its generated file.

Keep the change limited to guidance and its release fragment. Preserve existing reset and log handling.
