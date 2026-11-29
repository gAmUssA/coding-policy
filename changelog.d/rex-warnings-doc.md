---
bump: patch
---
### Fixed

- **`rex-teamlead` schema doc states when `warnings` appear**. The marker section said every warning rides in the JSON result; only a successful command carries them, and a command that fails after warning carries none in its error envelope. Closes #130.
