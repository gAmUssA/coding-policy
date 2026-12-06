---
bump: patch
---
### Fixed

- **Changelog and timestamp checks reject lookalike inputs**. `scripts/check-changelog-fragment.sh` accepts `CHANGELOG.md` and `changelog.d/README.md` only when the tree entry is a regular file (mode `100644` or `100755`). A directory, a symlink (mode `120000`), or any other mode is refused. The lookup is anchored at the repository root, so a deletion is still caught when the script runs from a subdirectory. `teamlead.chronology.parse_iso8601` requires a canonical `T` after the date token, including the basic form `20261014T120000Z`. `chronology.timestamp` uses that parser, so the separator rule also reaches attention, attention_view, memory, retrospective, historical, recovery, and no_work_recovery, plus new herdr preflight and supervision input. `2026-10-14x12:00:00+00:00` and a space separator are refused. `2026-10-14T12:00:00+00:00`, the `Z` form, `2026-10-14T12:00:00.5-04:00`, and the basic form stay valid. A supervision record already stored with an older separator, including a space, still loads. New `--now` input does not. `teamlead/qualification.py` is not in the tree, so it is not part of the helper.
