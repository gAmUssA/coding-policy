---
# cp-pfiu
title: 'onboard-repo: separate coding policy setup from reviewer enrollment'
status: completed
type: feature
priority: high
tags:
    - daily-driver
created_at: 2026-12-12T02:26:17Z
updated_at: 2026-12-12T15:45:11Z
---

Installing coding guidance should work without opting a project into a hosted reviewer. Preserve the full automated path when review is requested.

## Evidence

- rule: ci-safety, Hands Off CI Config. `skills/onboard-repo/SKILL.md:4-12,19-24,50-78` routes policy setup, reviewer upgrade and web check requests through reviewer scaffolding, secret upload and release. Even an upgrade runs the credential write.
- `skills/onboard-repo/preflight.sh:80-112` requires GitHub auth and a subscription credential. A throwaway checkout with templates, origin and stubbed gh auth failed solely on `codex-auth` with a missing fixture credential.
- rule: external-repo-contributions, Default Deny. `skills/release/origin-repo.sh:13-25` checks destination identity. It does not establish namespace ownership or permission to place a personal credential there.

## Acceptance

- [x] Map “install the policy” to guidance only. Skip reviewer files, hosted credentials and reviewer-specific checks. Keep install and upgrade idempotent.
- [x] For explicit reviewer enrollment, resolve the intended repo and authority before writing a credential. Refreshing templates should leave a working secret alone. A web check alone should require no Codex credential.
- [x] Test both paths with fake gh and a fixture credential. Assert zero secret writes for guidance only, web only, an ordinary refresh and an unauthorized target.
- [x] Carry the distinction into cp-7dfu and keep cp-l3pv separate. Adding Beans or deriving historical ADRs should not become a prerequisite for using the policy.

From the solo workflow review cp-lfkf at 23349d9.

## Summary of Changes

ADR 0070 separates ACR guidance, web and opt-in reviewer setup. The setup harness passed 28 cases with fake GitHub and fixture credentials. Verified local ACR repeat installs and web scaffolding across Codex, Claude Code, Cursor, Grok and Antigravity with its Codex host. Updated cp-7dfu without adding adoption prerequisites.

## Existing consumer verification

- [x] Preserve configured freshness on repeats. ACR 0.14 changed outdated to none when passed the initial setup default.
- [x] Repair the onboarding origin contract reference to the release readiness step (Claude advisory on #255).

Verified an existing multi-agent consumer retained freshness outdated and both agent selections. ADR 0008 now references readiness by title.

## PR 256 review

- [x] Guard jq, gh and the supported ACR release before use. Show exact install commands without running them and verify automated renewal.
- [x] Align the README badge requirement with GitHub Releases after Tessl retirement.

Setup passed all 32 checks. Verified the three Renovate captures against the scripts and publish workflow, then realized a fresh Antigravity and Codex project with the documented config.
