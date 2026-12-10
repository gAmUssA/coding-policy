---
# cp-ng1x
title: 'rexlead: fix the real bugs from the rust-review pass (#215)'
status: in-progress
type: bug
priority: normal
created_at: 2026-12-10T11:57:37Z
updated_at: 2026-12-10T21:54:23Z
---

Tracked in https://github.com/gAmUssA/coding-policy/issues/215. Three fixed here; the open items stay in the issue.

- [x] Read the files a record names through the bounded regular-file reader
- [x] Replace the lead marker atomically
- [x] Refuse a repeated spawn at another commit or kind
- [ ] #215 1: a launch with an unknown outcome keeps the worktree and names or closes the tab
- [ ] #215 2: `unseat` keeps the original cause when closing the tab fails
- [ ] #215 3: a paste or Enter failing with `RexError::Other` opens `delivery_unconfirmed`
- [x] #215 4: a deadline kills the child's whole process group
- [ ] #215 5: status reads inside a wait are bounded by the wait's budget
- [ ] #215 6: `save` fsyncs the records directory after the rename
- [ ] #215 7: task names starting with `lead-` are a usage error
- [ ] #215 8: the standup markdown escapes worker text
