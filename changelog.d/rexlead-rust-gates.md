---
bump: patch
---
### Added

- **The gate and note commands answer from the Rust rexlead** (issue #184, port part 3, ADR 0047): `candidate`, `check`, `verdict`, `package`, `authority`, `diagnose`, `resolve`, `stow` and `retro`. Python stays the live implementation: `rex-team.sh` still runs it. `tests/gate_compat.rs` runs each command in Python and in Rust from the same saved home and requires the same exit code, stdout, stderr and files.
- **`check` keeps Python's process handling**: each command runs with `bash -c` in its own session with no stdin and its output discarded; its process group is killed at its timeout, once its leader exits, and when SIGINT, SIGTERM or SIGHUP interrupts the check, which then records nothing and answers `check_interrupted`. The worktree is compared by content through a temporary index inside its own git directory, whose removal can never replace the check's answer.

### Changed

- **The Rust gates refuse a symlink or another user's entry where they write under `$REX_TEAM_HOME/<task>/`** (`unsafe_path`): the `reports`, `memory` and `retros` directories, and an existing review package. `team.py` follows such a link. A package and a stowed note are written through a fresh temporary file renamed into place, so a link at the target is replaced, never written through, and two concurrent packages never share a temporary file.
- **A Rex tab label that `rex` cannot even start is reported as `tab_label_error`** in the Rust port, as every other label failure is; `team.py` lets that `OSError` fail the command after the check is already recorded.
- **Git output that is not UTF-8 no longer fails a Rust `check`**: paths in its content comparison are read as bytes and shown with U+FFFD, where Python stops with `internal_error`.
