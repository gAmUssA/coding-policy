---
# cp-9cz2
title: Rex launcher loses lead binding in a skills-only installation
status: completed
type: bug
priority: normal
created_at: 2026-12-16T05:02:29Z
updated_at: 2026-12-16T06:30:49Z
---

The cp-ofgv pilot reproduced a separate launcher failure on v3.19.0. With REX_BLOCK set and REX_SESSION unset, run `bash skills/rex-teamlead/rex-session.sh` from an extracted release. It reports whoami_failed (exit 127). The same command in the source checkout returns the session. The resolver invokes ../../hooks/bounded-run.sh and releases carry skills and rules without hooks. The launcher can lose the stop gate on a resumed terminal. The existing local plugin with hooks is unaffected. The new earlier-sessions helper resolves its own lead.

- [x] Reproduce through the launcher in a skills-only fixture with REX_BLOCK and no REX_SESSION.
- [x] Preserve a deadline and verify the actual lead binding without hooks.

## Reproduction

With REX_BLOCK set, running `env -u REX_SESSION bash skills/rex-teamlead/rex-session.sh` from the extracted v3.19.0 release exited 1 with whoami_failed and an inner exit of 127. The checkout resolved the lead successfully. This is distinct from the new helper in #261, which succeeded from a skills-only export.

With only REX_BLOCK set, the packaged rex-team.sh board command emitted lead_session_unknown. Passing REX_SESSION from rex whoami --json cleared the warning and returned project data. The Stop hook still needs a binding test.

## Summary of Changes

Moved the bounded read into the packaged resolver and shared it with earlier-sessions.sh. Removing hooks exposed four failing checks before the fix. All resolver, launcher, selector and Stop tests passed afterward. The built Rust launcher in an isolated skills-only copy, with a fake Rex process and only REX_BLOCK, saved the expected lead_session and wrote its lead marker.

Also checked an incomplete installation. A missing helper gives one structured diagnostic. The selector suite passes 48 cases.
