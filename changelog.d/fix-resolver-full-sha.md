---
bump: patch
---

### Fixed

- `skills/release/resolve-publish-run.sh` rejects an abbreviated `<head-sha>` with exit 2 and a hint to use the full 40-character SHA, instead of polling until the budget runs out.
