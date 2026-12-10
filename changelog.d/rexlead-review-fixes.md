---
bump: patch
---
### Fixed

- **`rexlead` no longer hangs or grows on a report that is not a regular file** (issue #215). A worker writes the report and note files a record names, and `read_bytes` followed a symlink and blocked on a FIFO, so a worker could hang the lead's Stop gate. Those reads now go through the bounded regular-file reader (16 MiB cap); a symlink, FIFO, device or oversize file reads as unreadable.
- **The lead marker is replaced atomically**, so a Stop gate that runs during `team up` or `spawn` never reads it half-written.
- **A repeated `spawn` refuses a different commit or kind.** `team spawn --role review --ref <new sha> --read-only` on a live reviewer used to reconnect to the old checkout while the brief named the new SHA; it is now `tier_mismatch`, as is asking a writer for read-only or the reverse.
