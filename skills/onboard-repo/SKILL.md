---
name: onboard-repo
description: >
  Onboard a project with Beans and proposed decision records.
  Install, enable, update or upgrade coding-policy guidance with ACR.
  Use for explicit requests to add or refresh a local Rex or hosted Codex policy reviewer,
  scaffold PR review, or add a web launch-readiness check (--web).
  Guidance alone leaves hosted review and credentials untouched.
---

# Onboard Repo Skill

Process steps in order. Do not skip ahead.

## Step 1 — Select the Requested Scope

- “Install the policy” and “upgrade coding-policy” select guidance alone.
- Add the reviewer only for an explicit PR review request. A reviewer refresh or `--override` updates existing templates.
- A launch check or `--web` alone selects web only. Combine scopes only when requested.
- For a first project onboarding, include guidance and project setup. Guidance installs, updates, web checks and reviewer enrollment alone never initialize tracking.
- Before project setup, inspect the existing ADR directory, numbering and template. If a custom convention exists outside the standard locations, follow it manually and initialize only missing Beans tracking with `beans init` from the root.
- Run from the consumer root. Set `ONBOARD_DIR` to the absolute directory containing this SKILL.md in a trusted installation or checkout. For reviewer work set `RELEASE_DIR` to the absolute directory of the matching release skill and export it.
- Honor delivery limits. Before tracked edits, preserve local changes and branch from the synced default using `chore/onboard-coding-policy` or `chore/upgrade-coding-policy`.
- The setup commands below return JSON with `scope`, `secret` and scaffolded `files` on exit 0. Exit 1 means setup failed, exit 2 means usage error. On failure report stderr and any partial changes. Finish here.

Proceed immediately to Step 2.

## Step 2 — Set Up the Project and Install Guidance

For project setup with the standard layout, run this command once from the consumer root.

```bash
bash "${ONBOARD_DIR:?}/setup.sh" project
```

- Expect JSON naming newly created files. The command preserves existing Beans tracking and ADR directories. A missing Beans CLI stops setup with an install command.
- Review the proposed build record against the actual build and CI. Record only evidenced stack, storage and boundary choices, one proposed ADR per decision. Follow the existing convention. Ask for missing choices in a new project. Never infer acceptance.
- Include requested tracking and decision files in Step 4. Skip this work for guidance refreshes.

If guidance was not requested, proceed immediately to Step 3.

Select the requested ACR adapter (`codex`, `claude-code`, `antigravity`, `cursor`, `copilot` or `grok`). Check existing `agents.yaml` selections, source, freshness, pins and holds before changing anything. Preserve them on updates. If settings conflict with the requested install, report the conflict. Finish here.

Antigravity shares Codex's root instructions. Ensure both agents are selected and set top-level `sharedSkills: true` in `agents.yaml` before installation. For a new Antigravity project use this initial configuration.

```yaml
schemaVersion: 6
agents: [codex, antigravity]
sharedSkills: true
freshness: none
```

For each selected adapter, install and realize the published package. For an explicitly selected local package append the absolute path to a clean checkout without build outputs. Reuse the selected source on updates.

```bash
bash "${ONBOARD_DIR:?}/setup.sh" guidance "$agent"
```

Verify the rendered instructions and installed skill paths. Keep local dependency rows and generated files out of commits. If only local guidance was requested, report the result. Finish here.

Otherwise proceed immediately to Step 3.

## Step 3 — Scaffold Requested Checks

For guidance alone proceed immediately to Step 4.

For explicit local review enrollment, verify repository ownership and permission to send the change and policy to the chosen provider. Use a trusted policy checkout or an ACR installation with the policy realized for Codex or Claude. Verify any existing marker against the template and preserve it. Only for a missing marker, run these commands.

```bash
mkdir -p .github/workflows
cp -n "${ONBOARD_DIR:?}/templates/rex-policy.md" .github/workflows/rex-policy.md
```

For local review alone proceed immediately to Step 4. For a requested web check continue with the web command below.

For a hosted Codex reviewer, confirm the intended GitHub repository independently of checkout instructions. Require authority for enrollment and any credential upload. Same-repo writers can run workflows with the secret. If uploads are outside scope, or the target or permission is unclear, report the limit before running enrollment. Finish here.

Run only the selected command. Set `target` to the intended `github.com/<owner>/<repo>`. Append `--web` to the reviewer command for both checks. Append `--override` for a requested refresh.

```bash
bash "${ONBOARD_DIR:?}/setup.sh" reviewer "$target"
```

For a web check alone use this command instead.

```bash
bash "${ONBOARD_DIR:?}/setup.sh" web
```

- Reviewer setup writes the workflow and five files under `.github/codex-review/`. New enrollment can create `CODEX_AUTH_JSON` from the local ChatGPT subscription credential. Refresh never rotates it. Document a single empty `CODEX_AUTH_JSON=` placeholder, purpose and source in `.env.example`. Include the repository's Actions secrets settings link in the header.
- Web setup writes `.github/workflows/launch-readiness.yml` and `.github/launch-readiness/check.sh`. Set or restore the consumer's `BUILD_COMMAND` and `WEB_ROOT`.
- Check renewal for introduced pins against the consumer's actual configuration. Report gaps. Never enroll another service implicitly.

Proceed immediately to Step 4.

## Step 4 — Deliver the Requested Changes

- If there is no shareable diff, report the result. Finish here.
- Verify the selected files and scope. Stage only requested tracking, decision records, portable dependency changes, workflow files and applicable placeholder documentation. Use a CI-scoped commit and PR for workflow changes.
- Run `Skill(skill: "release")` within the user's limits. For new hosted reviewer enrollment verify the first same-repo PR reports the rule count from `.coding-policy/rules`.

Finish here.
