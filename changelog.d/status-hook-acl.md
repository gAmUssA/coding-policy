---
bump: patch
---
### Fixed

- **`hooks/rex-team-status.sh` no longer reads a records directory it cannot stat as absent** (#205). With a macOS `deny readattr` ACL on `~/.rex-team` and no built rexlead, `proven_absent` stopped at the readable parent and the cold path stayed silent. It now lists that parent and treats a listed name, or a listing error, as unknown, so the hook prints "state unknown". A macOS test sets the ACL and failed before the change; it skips on other hosts.
