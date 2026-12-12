# Consumer setup

Start from the consumer root. Use the [onboarding skill](../skills/onboard-repo/SKILL.md) from a trusted coding-policy checkout or installation. Set `ONBOARD_DIR` to its absolute directory. Choose only the work you want.

## Install or upgrade guidance

```bash
bash "$ONBOARD_DIR/setup.sh" guidance codex
```

ACR installs the published package and realizes local instructions. For a local package, append the absolute checkout path. Keep machine-specific paths out of commits. Reuse the same source for upgrades. Existing projects should keep their adapter selections, freshness settings, pins and holds. Check these before installation.

Use `claude-code`, `grok` or `cursor` for those clients. For Antigravity, select both `antigravity` and `codex` in `agents.yaml` with top-level `sharedSkills: true`, then use `guidance antigravity`. The clients share root instructions.

This path needs no reviewer workflow, subscription credential, Beans setup or ADR backfill.

## Opt into PR review

Export `RELEASE_DIR` as the absolute directory containing the matching release skill. Set `target` to the intended host-qualified repository, for example `github.com/alice/demo`. Run on a trusted machine on a feature branch.

```bash
bash "$ONBOARD_DIR/setup.sh" reviewer "$target"
```

Enrollment checks ownership before any upload ([ADR 0070](adr/0070-opt-in-reviewer-enrollment.md)). A missing repository secret needs a ChatGPT sign-in via `codex login`. Only enroll where you trust same-repo workflow writers. Document an empty `CODEX_AUTH_JSON=` in `.env.example` with its purpose, source and the [Actions secrets settings](https://github.com/<owner>/<repo>/settings/secrets/actions) URL for the actual repo. Never commit the credential.

The workflow and `.github/codex-review/` files review same-repo PRs against the current public policy checkout. Check renewal of action and CLI pins in the consumer. Blocking findings request changes. A clean review may post a comment because GitHub restricts bot approvals.

Append `--override` to refresh clean templates. Refresh preserves the secret. If a token expires, an authorized owner rotates it separately in Actions settings.

## Add a launch check

```bash
bash "$ONBOARD_DIR/setup.sh" web
```

Set `BUILD_COMMAND` and `WEB_ROOT` in the generated workflow. Reapply these settings after a requested refresh. To enroll in both checks together, append `--web` to the reviewer command. Web alone never provisions a secret.
