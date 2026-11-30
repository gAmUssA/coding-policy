---
bump: patch
---
### Fixed

- **Keep Rex stderr out of Rex team error messages.** `Rex.run` no longer echoes the first 300 characters of the `rex` binary's stderr into `RexError`; the message names the command and exit code with fixed recovery guidance, the same fix #97 applied to git stderr. The now-unused `quiet_payload` flag is removed. Closes #96.
