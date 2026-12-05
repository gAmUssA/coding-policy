---
bump: patch
---

### Fixed

- The Rex pi replaced-worker race test seats the replacing worker through a `FakeRex` `on_capture` hook, so the real `_confirm_model` runs and no code under test is patched.
