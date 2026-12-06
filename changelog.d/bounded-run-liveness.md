---
bump: patch
---
### Fixed

- **bounded-run waits for the group after SIGKILL**. `stop_group` returned as soon as the leader was reaped, so a member whose parent had already died could still be exiting when the runner returned 124. It now polls `group_alive` for `KILL_WAIT_POLLS` polls and warns on stderr if members remain. Proven by a bounded-run test against a fake `ps` that fails with the wait removed.
- **Test liveness reads ps state, not `kill -0`**. On Darwin 27 `kill -0` succeeds on an unreaped zombie, so the `stopped` helper in `test_bounded_run.sh` and the hung-ssh checks in `test_check_git_sync.sh` could count a stopped process as alive. Both now use a `pid_alive` helper that treats state `Z` or an absent process as stopped. Closes #64.
