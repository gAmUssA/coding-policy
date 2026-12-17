# Consumer setup

Start from the consumer root. Use the [onboarding skill](../skills/onboard-repo/SKILL.md) from a trusted coding-policy checkout or installation. Set `ONBOARD_DIR` to its absolute directory. Choose only the work you want.

## Install or upgrade guidance

```bash
bash "$ONBOARD_DIR/setup.sh" guidance codex
```

ACR installs the published package and realizes local instructions. For a local package, append the absolute path of a clean checkout without build outputs. Keep machine-specific paths out of commits. Reuse the same source for upgrades. Existing projects should keep their adapter selections, freshness settings, pins and holds. Check these before installation.

Use `claude-code`, `grok` or `cursor` for those clients. For Antigravity, select both `antigravity` and `codex` in `agents.yaml` with top-level `sharedSkills: true`, then use `guidance antigravity`. The clients share root instructions.

This path needs no reviewer workflow, subscription credential, Beans setup or ADR backfill.

## Opt into local PR review

For an owned repository, follow Step 3 of [onboard-repo](../skills/onboard-repo/SKILL.md) to install the Rex marker. The [release watcher](../skills/release/references/rex-review.md) runs Claude or Grok locally and requires a fresh verdict before merging. The provider can receive committed changes and policy text. No Actions credential is needed.

## Opt into hosted Codex PR review

Export `RELEASE_DIR` as the absolute directory containing the matching release skill. Set `target` to the intended host-qualified repository, for example `github.com/alice/demo`. Run on a trusted machine on a feature branch.

```bash
bash "$ONBOARD_DIR/setup.sh" reviewer "$target"
```

Enrollment checks ownership before any upload ([ADR 0070](adr/0070-opt-in-reviewer-enrollment.md)). A missing repository secret needs a ChatGPT sign-in via `codex login`. Only enroll where you trust same-repo workflow writers. Document an empty `CODEX_AUTH_JSON=` in `.env.example` with its purpose, source and the actual `https://github.com/<owner>/<repo>/settings/secrets/actions` URL. Never commit the credential.

The workflow and `.github/codex-review/` files review same-repo PRs against the current public policy checkout. Check renewal of action and CLI pins in the consumer. Blocking findings request changes. A clean review may post a comment because GitHub restricts bot approvals.

Append `--override` to refresh clean templates. Refresh preserves the secret. If a token expires, an authorized owner rotates it separately in Actions settings.

## Add a launch check

```bash
bash "$ONBOARD_DIR/setup.sh" web
```

Set `BUILD_COMMAND` and `WEB_ROOT` in the generated workflow. Reapply these settings after a requested refresh. To enroll in both checks together, append `--web` to the reviewer command. Web alone never provisions a secret.

## Native hooks

ACR 0.18.0 handles instructions and skills. Check the realized project with
`acr check`. Freshness follows the project's ACR policy. Use `acr outdated`
for an explicit check. Upgrading a project never requires a registry login.

For hooks, use a stable, trusted checkout. The Codex marketplace plugin already
registers its handlers. For other native installs, run the following from
the checkout, substituting `claude-code` for Claude Code.

```bash
bash hooks/native-config.sh codex
```

The command prints JSON and writes nothing. Review the commands and merge
the groups once into the project's native hooks configuration. Use
`.codex/hooks.json` for Codex or `.claude/settings.json` for Claude Code.
Keep the checkout at the same path. Avoid duplicate registrations and
remove retired bindings when migrating. Do not register these blocking
hooks for other clients. Use the direct sync, tracking and handoff checks
from the rules when native hooks are unavailable.

## First project onboarding

Run `bash "$ONBOARD_DIR/setup.sh" project` from a Git root when adopting
Beans and decision records. Install Beans first. The command initializes
missing tracking and proposes an initial build record when it recognizes
a build descriptor. It preserves an existing ADR directory. Check local
conventions first and follow the onboarding skill for custom layouts or
decisions that require project knowledge. Repeat installs of guidance alone
do not change project tracking.
