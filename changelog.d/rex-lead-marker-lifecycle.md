---
bump: patch
---
### Fixed

- **The Rex lead marker is written only after `up` succeeds and removed when the round closes**. `up` wrote `leads/<session id>` before it had loaded or validated the task, so a failed `up` still marked the terminal, and a marker that could not be written failed `up`. The marker is now written after success, an unwritable one is a warning, `down` that leaves a task with no workers removes it unless another round the terminal leads still has workers, is of a version this plugin does not read, or cannot be read, and `spawn` writes it again. The skill's `up` and `down` rows name the marker, and the shell test's header no longer carries a stray line. An unreadable Stop input still allows the stop with a warning, with the reason recorded. See [ADR 0030](docs/adr/0030-rex-lead-marker-lifecycle.md), which supersedes the marker lifecycle of ADR 0029. Closes #116.
