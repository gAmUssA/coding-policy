---
# cp-izfr
title: ACR publish path behind a switch
status: in-progress
type: task
priority: normal
created_at: 2026-12-12T03:16:42Z
updated_at: 2026-12-12T03:19:11Z
---

Operator: build the publish path behind a switch (2026-12-11). github-release-version.sh, install-acr.sh, publish-acr.sh, publish.yml steps gated on repo variable ACR_PUBLISH, release skill and ci-safety GitHub-release wording, ADR 0065. Stays off until the 24 KB Antigravity AGENTS.md limit is cleared (cp-7dfu).

- [x] github-release-version.sh, install-acr.sh, publish-acr.sh with tests
- [x] publish.yml steps behind ACR_PUBLISH; release skill and ci-safety wording; ADR 0065
- [ ] gates, PR, release
