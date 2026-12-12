---
# cp-pfiu
title: 'onboard-repo: separate coding policy setup from reviewer enrollment'
status: todo
type: feature
priority: high
tags:
    - daily-driver
created_at: 2026-12-12T02:26:17Z
updated_at: 2026-12-12T02:26:17Z
---

Installing coding guidance should work without opting a project into a hosted reviewer. Preserve the full automated path when review is requested.

## Evidence

- rule: ci-safety, Hands Off CI Config. `skills/onboard-repo/SKILL.md:4-12,19-24,50-78` routes policy setup, reviewer upgrade and web check requests through reviewer scaffolding, secret upload and release. Even an upgrade runs the credential write.
- `skills/onboard-repo/preflight.sh:80-112` requires GitHub auth and a subscription credential. A throwaway checkout with templates, origin and stubbed gh auth failed solely on `codex-auth` with a missing fixture credential.
- rule: external-repo-contributions, Default Deny. `skills/release/origin-repo.sh:13-25` checks destination identity. It does not establish namespace ownership or permission to place a personal credential there.

## Acceptance

- [ ] Map “install the policy” to guidance only. Skip reviewer files, hosted credentials and reviewer-specific checks. Keep install and upgrade idempotent.
- [ ] For explicit reviewer enrollment, resolve the intended repo and authority before writing a credential. Refreshing templates should leave a working secret alone. A web check alone should require no Codex credential.
- [ ] Test both paths with fake gh and a fixture credential. Assert zero secret writes for guidance only, web only, an ordinary refresh and an unauthorized target.
- [ ] Carry the distinction into cp-7dfu and keep cp-l3pv separate. Adding Beans or deriving historical ADRs should not become a prerequisite for using the policy.

From the solo workflow review cp-lfkf at 23349d9.
