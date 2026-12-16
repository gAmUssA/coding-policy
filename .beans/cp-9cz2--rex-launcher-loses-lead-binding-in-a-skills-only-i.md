---
# cp-9cz2
title: Rex launcher loses lead binding in a skills-only installation
status: todo
type: bug
created_at: 2026-12-16T05:02:29Z
updated_at: 2026-12-16T05:02:29Z
---

The cp-ofgv pilot reproduced a separate launcher failure on v3.19.0. With REX_BLOCK set and REX_SESSION unset, run `bash skills/rex-teamlead/rex-session.sh` from an extracted release. It reports whoami_failed (exit 127). The same command in the source checkout returns the session. The resolver invokes ../../hooks/bounded-run.sh and releases carry skills and rules without hooks. The launcher can lose the stop gate on a resumed terminal. The existing local plugin with hooks is unaffected. The new earlier-sessions helper resolves its own lead.

- [ ] Reproduce through the launcher in a skills-only fixture with REX_BLOCK and no REX_SESSION.
- [ ] Preserve a deadline and verify the actual lead binding without hooks.
