# gamussa/coding-policy

[![GitHub release](https://img.shields.io/github/v/release/gAmUssA/coding-policy)](https://github.com/gAmUssA/coding-policy/releases/latest)

Coding policy plugin for Viktor Gamov's AI agents. Language-agnostic code quality rules, autonomous shipping discipline, stack defaults for JVM, Swift, TypeScript, and Python, plus the hooks, reviewer, and release workflow that enforce them.

A fork-in-spirit of [jbaruch/coding-policy](https://github.com/jbaruch/coding-policy), with code rules, ship-on-green, session hooks and a Codex policy reviewer. Work runs solo by default. Risky changes may prompt one [Rex](skills/rex-teamlead/SKILL.md) suggestion. Only an explicit request starts workers. Versions are assigned on merge from changelog fragments. See [CHANGELOG.md](CHANGELOG.md) for the release history.

## Installation

### ACR from a published release

From the consumer root run `acr install github:gamussa/coding-policy` (lowercase owner; add `@v<version>` to pin a release), then `acr realize`. Each release is an immutable GitHub Release carrying `acr-package.json`, `checksums.txt` and `coding-policy-<version>.tar.gz`. Antigravity needs `sharedSkills: true` in `agents.yaml` alongside Codex. Review is opt-in and separate; see [consumer setup](docs/consumer-setup.md).

### ACR from a local checkout

From the consumer root run `bash /absolute/path/to/coding-policy/skills/onboard-repo/setup.sh guidance codex /absolute/path/to/coding-policy` with a clean checkout. The setup script checks the supported ACR version before installation. Keep machine-specific local paths out of commits. Use the appropriate adapter for your client. For Antigravity select Codex and Antigravity together with `sharedSkills: true`. See [consumer setup](docs/consumer-setup.md).

Read the short rules first. Each points to binding detail under its installed skill directory. Keep git and gh in the consumer checkout. Without native hooks, perform the same sync, tracking, review and cleanup checks directly.

### Codex personal marketplace

Use the `plugin-creator` skill to register this repository as `gamussa-coding-policy` in your personal marketplace and install it. Preserve existing marketplace entries and source files. The Codex manifest is [`.codex-plugin/plugin.json`](.codex-plugin/plugin.json).

Review the plugin hooks with `/hooks` in Codex, then start a new thread. Use one installation per environment. See [docs/codex-setup.md](docs/codex-setup.md) for installation, path handling, updates, and verification.

## What's Included

### Rules

| Category | Rule | Summary |
|----------|------|---------|
| Git | [commit-conventions](rules/commit-conventions.md) | Imperative mood, one change per commit, PR hygiene, no AI attribution trailers |
| Git | [sync-before-work](rules/sync-before-work.md) | Use local files for lookups and fresh remote evidence for new work |
| Testing | [testing-standards](rules/testing-standards.md) | Outcome-based, deterministic, no binary fixtures; per-stack test conventions |
| Errors | [error-handling](rules/error-handling.md) | Specific exceptions, shell `set -euo pipefail`, actionable messages, structured logging |
| Deps | [dependency-management](rules/dependency-management.md) | Stdlib first, uv for Python execution, documented bootstrap/hook exceptions, pinned versions, lock files, no vendoring |
| Files | [file-hygiene](rules/file-hygiene.md) | Proper `.gitignore`, no generated files, entry-point guards, idempotent scripts |
| CI | [ci-safety](rules/ci-safety.md) | Never skip tests, never smuggle CI edits, always watch CI to a terminal state |
| Secrets | [no-secrets](rules/no-secrets.md) | No credentials in code; env vars or a secrets manager; `.env.example` |
| Style | [code-formatting](rules/code-formatting.md) | Use the project's formatter; stack defaults when none exists; no style-plus-logic commits |
| Style | [code-comments](rules/code-comments.md) | Preserve reasons and constraints; remove redundant comments; keep notes short and cleanup limited to comments |
| Types | [language-diagnostics](rules/language-diagnostics.md) | Enable the language engine, never silence a finding without cause, gate CI at zero |
| Discipline | [boy-scout](rules/boy-scout.md) | Leave it better than you found it; "pre-existing" is not a concept |
| Discipline | [ship-on-green](rules/ship-on-green.md) | Green gate is the approval; asking is deciding not to ship; three objective exits only |
| Discipline | [verify-before-done](rules/verify-before-done.md) | "Done" means a shown passing run; "should work" is not a state |
| Discipline | [environment-changes](rules/environment-changes.md) | State a machine-level install or a new dependency before making it |
| Communication | [response-clarity](rules/response-clarity.md) | Action first, numbered steps, plain errors, stop when complete, no preamble |
| Concurrency | [agent-worktree-isolation](rules/agent-worktree-isolation.md) | Git worktrees for concurrent agent work; cleanup; read-only exception |
| Teamwork | [agent-team-operation](rules/agent-team-operation.md) | Standalone work and Rex team rounds: one writer per worktree, no worker git on the shared checkout, and nonce-bound report files. The lead follows [`rex-teamlead`](skills/rex-teamlead/SKILL.md). |
| Review | [review-severity](rules/review-severity.md) | Blocking gates the merge, advisory never does; a change request from a reviewer outside a review lane gates until resolved |
| Review | [reviewer-feedback-reading](rules/reviewer-feedback-reading.md) | Read every reviewer's body before declaring merge-ready, `COMMENTED` included |
| Scope | [external-repo-contributions](rules/external-repo-contributions.md) | Default deny on issues, PRs, comments, and reactions in repos the operator does not own |
| Automation | [hook-action-reporting](rules/hook-action-reporting.md) | Relay `Session-start status —` hook payloads once, then act on what they name |
| Demos | [demo-readiness](rules/demo-readiness.md) | Talk and workshop repos run from a fresh clone with one command and a documented reset |
| Tracking | [work-tracking](rules/work-tracking.md) | In a repo with `.beans.yml`, track substantial investigations and changes, skip lookups |
| Scope | [cross-boundary-changes](rules/cross-boundary-changes.md) | Map producer, consumers, contract, and verification per boundary before editing; decompose a multi-component task and build one component at a time; staged migrations |
| Docs | [architecture-decisions](rules/architecture-decisions.md) | An architecture-altering change ships an ADR in `docs/adr/` in the same PR; records are immutable and superseded, never rewritten |
| Authoring | [script-delegation](rules/script-delegation.md) | Deterministic work goes in scripts, reasoning stays in the LLM; skills cite a script's contract |
| Authoring | [skill-authoring](rules/skill-authoring.md) | `SKILL.md` structure, flat step numbering, typed `Skill()` calls, manifest reference |
| Authoring | [context-artifacts](rules/context-artifacts.md) | Plugin structure, rule format and frontmatter, writing style, surface sync, manual versioning |
| Authoring | [stateful-artifacts](rules/stateful-artifacts.md) | Cross-invocation state: schema, single owner, `schema_version`, hints-not-authority, migration |

### Skills

| Skill | Description |
|-------|-------------|
| [release](skills/release/SKILL.md) | Ship a branch: readiness checks, PR, Codex policy review plus the advisory Claude quality lane, watch to a verdict, address feedback, merge on green, cleanup, and publish confirmation for plugin repos. |
| [onboard-repo](skills/onboard-repo/SKILL.md) | Install or update guidance with ACR. Opt into Codex PR review or a web launch check separately. Refresh templates without rotating credentials. |
| [design-dashboards](skills/design-dashboards/SKILL.md) | Design or review a dashboard around a decision. Use the [guide](skills/design-dashboards/references/dashboard-design-principles.md) for chart choices, comparison baselines and stale data. |
| [rex-teamlead](skills/rex-teamlead/SKILL.md) | Run a requested Rex round with a developer, independent reviewer and tester as interactive Claude Code, Codex, Grok, Pi, Copilot or Antigravity tabs in one Rex session (Pi seats a developer only), each in its own worktree, awaited on the agent's own program status and a nonce-bound report file. The lead runs the checks itself on the developer's candidate before review, classified `pass`, `fail` or `invalid`, and the lead verifies the operator owns the repository before any write, a judge never runs below a high effort, a Stop hook holds a lead whose round is open, `standup` prints where every worker stands and `retro` saves an immutable retrospective with a computed digest, a replaced lead resumes from the obligations the commands opened and a stowed handoff note, the round's authority, checks, packages and verdicts are kept in a ledger for the pull request body, only the operator requests diagnosis after exhaustion, an independent tester verifies the candidate against a review package, `suggest` ranks the installed agent kinds by the seats held now, unused kinds first, then by the usage the optional `openusage` CLI reports, skipping a kind at its limit (`status` and `board` show that usage too), a read-only designer and architect advise before development and gate the candidate afterwards (the architect on a named model at a high effort or above), `board` prints the records-and-usage JSON that the operator's live board, [Trellis](https://github.com/gAmUssA/trellis), reads, and the lead combines review and testing into one repair brief. A second repair requires progress evidence. Worker replacements share the budget. It runs as a Rust binary that `rex-team.sh` builds with cargo 1.100+ on first use, macOS on Apple Silicon only. Decisions: [ADR 0016](docs/adr/0016-rex-native-team-lead.md), [ADR 0017](docs/adr/0017-lead-runs-the-checks.md), [ADR 0020](docs/adr/0020-rex-tester-role-and-review-package.md), [ADR 0022](docs/adr/0022-rex-authority-check.md), [ADR 0023](docs/adr/0023-rex-judge-seat.md), [ADR 0024](docs/adr/0024-rex-task-ledger.md), [ADR 0025](docs/adr/0025-rex-attention-and-working-memory.md), [ADR 0026](docs/adr/0026-rex-round-tiers.md), [ADR 0027](docs/adr/0027-rex-supervision-stop-gate.md), [ADR 0028](docs/adr/0028-rex-retrospectives-and-standup.md), [ADR 0041](docs/adr/0041-rex-designer-and-architect-roles.md), [ADR 0043](docs/adr/0043-rex-suggests-agent-kinds.md), [ADR 0046](docs/adr/0046-rex-project-board.md), [ADR 0047](docs/adr/0047-rexlead-in-rust.md), [ADR 0049](docs/adr/0049-rexlead-cutover-to-rust.md), [ADR 0050](docs/adr/0050-rex-agent-usage-from-openusage.md), [ADR 0071](docs/adr/0071-bound-rex-repairs-per-task.md). |

### Hooks

| Hook | Event | Description |
|------|-------|-------------|
| [session-start](hooks/session-start.sh) | SessionStart (native for Claude Code, portable elsewhere) | The plugin's only Tessl-declared SessionStart hook. Runs every hook in [hooks/session-start-hooks.txt](hooks/session-start-hooks.txt), each under a deadline, and delivers all their statuses in one payload. The rows below are its children. See [ADR 0006](docs/adr/0006-native-aggregating-session-start.md). |
| [check-policy-freshness](hooks/check-policy-freshness.sh) | SessionStart | Warns (throttled once a day per session directory) when installed Tessl plugins, third-party pins included, are behind the registry. Informative only. |
| [check-git-sync](hooks/check-git-sync.sh) | SessionStart | Fetches origin (throttled once an hour per repo, repo hooks off, hard deadline via [hooks/bounded-run.sh](hooks/bounded-run.sh)) and fast-forwards a clean checked-out default branch that is strictly behind, never over ignored files; reports every other drift. A Rex worker never fetches. Never blocks. |
| [check-tessl-latest](hooks/check-tessl-latest.sh) | SessionStart | Runs `tessl update --yes` in a consumer with `gamussa/*` dependencies and reports each one's version transition; flags a `gamussa/*` pin that is not `latest`. In portable mode it reports installed versions without updating. Never blocks. |
| [beans-prime](hooks/beans-prime.sh) | SessionStart | In a repo with `.beans.yml`, loads scoped tracking guidance and the `beans prime` command reference; warns when the CLI is missing. Silent elsewhere. Informative only. |
| [rex-team-status](hooks/rex-team-status.sh) | SessionStart | In a Rex terminal, names each live team worker as `<task>/<role> (<agent>) <state>` from the task records and Rex's program status, through the `rexlead` binary `rex-team.sh` built (it never builds it). Reads only; silent in a worker's terminal and when no worker is live. With no usable `rexlead` it reports the team state as unknown whenever task records may exist ([ADR 0052](docs/adr/0052-rex-team-session-start-status-in-rust.md)). |
| [stop-handoff-hygiene](hooks/stop-handoff-hygiene.sh) | Stop (Claude Code + Codex) | Blocks the handoff once on leftover merged branches, spent worktrees (clean and holding nothing the default branch lacks, pushed or not), or shellcheck (warning and above) or pyright findings in the changed set. With `STOP_HYGIENE_RUST=1` it also blocks on `cargo fmt --check` and clippy findings, and a cargo call past its deadline is a note. Dirty, unmerged, locked, and detached worktrees, a dirty tree, and shellcheck info/style notes are reported, not blocked. |
| [rex-team-stop](hooks/rex-team-stop.sh) | Stop (Claude Code + Codex) | Gates the Rex lead whose terminal `team up` bound to a task (`lead_session` equals `REX_SESSION`) while a worker's latest assignment has no delivered report or an obligation is open; a stowed handoff note newer than all of them releases it. Blocks once per handoff chain and reads task records and lead markers only; when it cannot run or read a record it holds a lead once with a structured block (a lead is a terminal where `team up` ran), and never a worker or any other terminal. It runs the `rexlead-stop` binary `rex-team.sh` built and never builds it ([ADR 0027](docs/adr/0027-rex-supervision-stop-gate.md), [ADR 0029](docs/adr/0029-rex-stop-gate-failure-handling.md), [ADR 0049](docs/adr/0049-rexlead-cutover-to-rust.md)). |
| [codex-session-start](hooks/codex-session-start.sh) | SessionStart (Codex plugin) | Identifies rule paths and scopes, maps co-shipped script paths, and translates each hook in `hooks/session-start-hooks.txt` into native Codex context. Registered in [hooks/hooks.json](hooks/hooks.json). |

## Philosophy

- **Language-agnostic rules, stack-aware defaults.** The rules apply to any language. Where a tool choice matters (test runner, formatter, diagnostics engine), the rule names a default per stack and defers to whatever the project already uses.
- **Autonomous by default.** Green required checks are the approval. The agent merges, cleans up, and reports; it asks only on Red, No-undo, or Murky.
- **Proof over claims.** A task is done when the run is shown. Hooks and CI mechanize the rules that agents forget: sync at session start, hygiene at handoff, policy review on every PR.
- **One concern per rule.** Each file covers one topic so it can be read, cited, and overridden on its own.
- **Deterministic things are scripts.** Anything with fixed inputs and outputs is a tested script the skill calls; the LLM keeps the judgment calls.
- **Loaded by default, scoped by intent.** Universal rules are `alwaysApply: true`; rules that only fire in specific files declare `applyTo:` so the agent narrows when to act.

## Development

Post-merge verification and its tests require Ruby 2.6+ with its standard YAML and JSON libraries for GitHub Actions triggers, alongside Git, `gh` and `jq`. See [ADR 0069](docs/adr/0069-discover-push-workflows.md) for filter coverage.

Python tooling requires Python 3.11+ and `uv`. `scripts/run-tests.sh` also runs each Python suite through that `uv run` form, and the tests and publish workflows install a pinned `uv` and run the command below. The Python suites use the standard library; no dependency lock file is needed for these commands.

```
bash scripts/run-diagnostics.sh   # shellcheck + pyright (+ rustfmt, clippy on macOS) at zero findings
bash scripts/check-rules-budget.sh      # rules/*.md total within its byte budget
bash scripts/check-conflict-markers.sh  # no leftover merge-conflict markers
uv run --no-project --no-python-downloads --python '>=3.11' bash scripts/run-tests.sh
bash scripts/check-plugin-structure.sh  # manifests, declared rules and skills, skill front matter
```


Every PR that changes shipped content adds a changelog fragment, `changelog.d/<name>.md`, carrying its semver `bump` and its CHANGELOG entry (format: [changelog.d/README.md](changelog.d/README.md)). A PR never edits a manifest `version` or adds a `## <version>` heading; `scripts/check-changelog-fragment.sh` enforces both in CI:

```
bash scripts/check-changelog-fragment.sh origin/main
```

On merge, `.github/workflows/publish.yml` runs `scripts/assemble-release.sh` to assign the version and write the CHANGELOG entry, commits it to `main` as `chore(release): <version>` through `scripts/push-release.sh`. Tessl publication stopped ([ADR 0064](docs/adr/0064-stop-publishing-to-tessl.md)). The ACR publish path runs only while the repository variable `ACR_PUBLISH` is `true` ([ADR 0065](docs/adr/0065-acr-publish-path-behind-a-switch.md)); with it on, each assigned version publishes a GitHub Release through `scripts/publish-acr.sh`, which needs a clean worktree and one pushed `v<version>` tag at the release commit, and which `scripts/require-gated-tip.sh` guards against a newer tip. `skills/release/verify-github-release.sh` confirms a release after the run. A merge with no fragment assigns no version. The version-on-merge decision is recorded in [ADR 0003](docs/adr/0003-version-on-merge.md).

### Evals

`evals/` holds Tessl eval scenarios that compare an agent with this plugin against a baseline without it. Two scenarios hand the agent a git repository; their histories are stored as `git fast-export` streams listed in `evals/git-fixtures.tsv`. Rebuild them before a run:

```
bash scripts/eval-fixtures.sh import
tessl eval run .   # add --model <id> on a paid Tessl plan
```

After changing a fixture's history, run `bash scripts/eval-fixtures.sh export` and remove the fixture's `.git` before staging it, or git records the directory as an empty submodule link.
