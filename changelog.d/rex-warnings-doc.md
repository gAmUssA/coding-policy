---
bump: patch
---
### Fixed

- **`rex-teamlead` schema doc states when `warnings` appear**. The marker section said every warning rides in the JSON result; only a successful command carries them. The launcher passes on only the error envelope after a failure, so a command that fails after warning loses its warnings. Closes #130.
