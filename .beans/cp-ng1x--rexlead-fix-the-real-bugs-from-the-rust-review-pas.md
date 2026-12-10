---
# cp-ng1x
title: 'rexlead: fix the real bugs from the rust-review pass (#215)'
status: completed
type: bug
priority: normal
created_at: 2026-12-10T11:57:37Z
updated_at: 2026-12-10T22:39:59Z
---

Tracked in https://github.com/gAmUssA/coding-policy/issues/215. Three fixed here; the open items stay in the issue.

- [x] Read the files a record names through the bounded regular-file reader
- [x] Replace the lead marker atomically
- [x] Refuse a repeated spawn at another commit or kind
- [x] #215 1: a launch with an unknown outcome keeps the worktree and names or closes the tab
- [x] #215 2: `unseat` keeps the original cause when closing the tab fails
- [x] #215 3: a paste or Enter failing with `RexError::Other` opens `delivery_unconfirmed`
- [x] #215 4: a deadline kills the child's whole process group
- [x] #215 5: status reads inside a wait are bounded by the wait's budget
- [x] #215 6: `save` fsyncs the records directory after the rename
- [x] #215 7: `up` refuses a new task name starting with `lead-`; existing `lead-*` records keep working, a repeated `up` included
- [x] #215 8: the standup markdown escapes worker text

## Summary of Changes

- spawn: only a refused `rex run` removes what spawn created; a timed-out or unreadable launch keeps the worktree and names the tab; a record that cannot be saved after the launch closes the tab first, unless the save failed after its rename and the record already names the worker; a failed save whose record cannot be read back keeps the tab and worktree and names them (round 4).
- spawn `unseat`: every undo step runs and names its failure beside `model_mismatch`.
- assign, standup and the Enter retries: a paste or Enter failing with its effect unknown opens `delivery_unconfirmed`.
- process: a deadline or a SIGINT, SIGTERM or SIGHUP kills the child's whole process group; outside `check` the signal is raised again once the group is dead, on every return path of the wait, a finished child included (round 2 reversed round 1's choice to let a signal leave the group running; round 3 closed the finished-child, deadline and error paths that lost the signal; round 4 left a signal ignored at start, under `nohup` or a background job, ignored instead of catching it).
- rex `watch`: each status read is bounded by what is left of the wait, at least one second; a silent Rex is rex_failed naming that bound.
- store: `save` syncs the records directory after the rename.
- cli: `up` refuses a new task id starting with `lead-`, saying why; an existing `lead-*` record stays valid at schema 14 and a repeated `up`, every other command, the board and the status hint still read it (round 3 narrowed round 2's refusal, which had rejected existing v14 records; round 4 grandfathers only a regular-file record that loads, so a dangling symlink or other entry no longer lets `up` create a `lead-*` record).
- standup: the markdown escapes worker text with the board's `visible()`.
