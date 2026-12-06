---
bump: patch
---
### Fixed

- **Changelog and timestamp checks reject lookalike inputs**. `scripts/check-changelog-fragment.sh` accepts `CHANGELOG.md` and `changelog.d/README.md` only when the tree entry is a regular file (mode `100644` or `100755`). A directory at either path used to satisfy `git cat-file -e`. Herdr preflight, chronology, and supervision parse timestamps through `teamlead.chronology.parse_iso8601`, which requires the canonical `T` separator. `2026-10-14x12:00:00+00:00` is refused. `2026-10-14T12:00:00+00:00` and the `Z` form stay valid. `teamlead/qualification.py` is not in the tree, so it is not part of the helper.
