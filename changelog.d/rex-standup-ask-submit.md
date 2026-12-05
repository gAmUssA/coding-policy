---
bump: patch
---
### Fixed

- **`standup --ask` now confirms the question reached a copilot worker**. Copilot can drop the first Enter while it loads startup state, so the question could sit unsubmitted and the row read `no_answer` with no obligation opened. The question now presses Enter again until the worker's status moves, up to `SUBMIT_RETRIES` and never past the `--timeout` budget the whole round shares; a worker that never reacts is `unconfirmed` and opens a `delivery_unconfirmed` obligation (#139)
