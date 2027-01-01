# OpenCode from setup to a tested patch

The [Agent Bench study](https://gamov.io/agent-bench/bench-results/opencode-teams/) used agents with tools on disposable projects. This skill deliberately limits every model to a task and selected text. Only the calling developer or coding agent works in the actual checkout. The study's times and pass rates do not measure this narrower workflow.

## Set up once

Use [uv](https://docs.astral.sh/uv/), an installed Python 3.11 or newer, Git, [OpenCode](https://opencode.ai/docs/cli/) and a trusted [oMLX](https://github.com/jundot/omlx) server. The driver uses the Python standard library. I tested the CLI contract on OpenCode 2.5.1. The Go route requires a paid subscription.

Install [Coding Policy](https://github.com/gAmUssA/coding-policy#installation) through the existing trusted adapter, or use a clean plugin checkout. For the commands below set `TEAM_DIR` to the absolute directory containing this skill. In a coding-policy checkout run `TEAM_DIR="$PWD/skills/opencode-team"` before changing to the consumer root. The command line works without a native skills adapter.

For [native OpenCode discovery](https://opencode.ai/docs/skills/), copy the complete trusted skill directory into an opted-in consumer. Use a new destination. The following command refuses an existing installation, including a dangling link.

```bash
mkdir -p .opencode/skills &&
  test ! -e .opencode/skills/opencode-team &&
  test ! -L .opencode/skills/opencode-team &&
  cp -R "${TEAM_DIR:?}/." .opencode/skills/opencode-team
```

Start a fresh OpenCode session. The copy gives OpenCode this skill only. Keep the consumer's own policy and test commands in force. To upgrade, compare the installed files with a trusted release and replace only the owned copy. To remove it, move that copy outside the skills directory and restart OpenCode.

1. Start oMLX and expose the selected model on the keyless **loopback-only** endpoint `http://127.0.0.1:18000/v1`. Use your existing local proxy if the upstream server requires a key. Do not expose the proxy on the LAN. Choose the compatible oQ4e Inkling or Qwen4 checkpoint named in the driver. Allow two concurrent local requests for the assisted modes.
2. Define this function in the current Bash or zsh session. No global configuration changes are required.

```bash
coding_policy_team() {
  uv run --no-project --no-python-downloads --python '>=3.11' python -B "${TEAM_DIR:?}/scripts/team.py" "$@"
}
coding_policy_team doctor
```

The result names the selected lead. A null helper means solo. Preflight checks routing and model availability without generating tokens. For a quick test run `uv run --no-project --no-python-downloads --python '>=3.11' python -B "$TEAM_DIR/tests/test_team.py"`. It uses temporary Git fixtures and simulated model boundaries. Repeating the test starts clean.

## Choose a route per task

| Request | Flags after doctor or propose | Where the selected text goes |
|---|---|---|
| Small local change | None | Inkling |
| Local second opinions | `--helpers` | Two parallel Inkling readers, then Inkling |
| Local Qwen4 | `--lead qwen4` with optional `--helpers` | Qwen4 only |
| Cloud lead | `--lead kimi --balance-off` or `--lead luna --balance-off` | Two local Inkling readers, then Kimi K3.1 Pro or GPT-6 Luna through Go |

For Go, sign in through `opencode auth login` with OpenCode OAuth. Disable [Use balance](https://opencode.ai/docs/console/go/) in the subscription console. Confirm this with `--balance-off` on each invocation. The CLI can inspect quota, not the billing switch. A zero reported cost is a post-request check. The driver rejects unsupported authentication, missing usage data and low quota. It never supplies an API key or switches to a paid fallback.

The lead receives the task, **complete selected files** and any reader notes. OpenCode can retain a session in its data store. Check the contents yourself, including credentials embedded in source. The filename checks are not a secret scanner. Your parent client may already be hosted. For local-only work use the terminal directly or a local parent. Treat saved JSON as private.

## Use it in a repository

With the skill installed, ask your coding agent to use OpenCode Team for a concrete change and name the paths and route. For example, “Use OpenCode Team with two local readers on src/pricing.py. Fix rounding, add a regression test and keep the change local.” Pick a trusted project, sync it and use a clean task branch or worktree.

For direct use, review the tracked files first. Use an existing text file below in place of `src/pricing.py`. Repeat `--file` for a related test. Select regular files that match their index paths. Avoid hidden paths, symlinks, generated files and binary data. The input must use UTF-8, LF endings and a final newline. A task can end in one extra newline. See the input limits in `skills/opencode-team/scripts/team.py`. The script rejects oversized tasks, ambiguous edits and stale source.

```bash
scratch=$(mktemp -d)
printf '%s\n' 'Round each invoice line to cents before summing.' |
  coding_policy_team propose --helpers --file src/pricing.py > "$scratch/result.json"
```

For an approved public task, run `coding_policy_team doctor --lead kimi --balance-off` first. For the proposal replace `--helpers` with `--lead kimi --balance-off --share-selected`. Never pass `--share-selected` for unapproved content. Neither route reads the rest of the repository into the prompt. Temporary configurations deny model tools. If a reader times out its note is empty. The lead still works within the shared time budget. A reader error cancels its sibling and stops the request.

## Read an assisted result

The two readers run in parallel. Each reports one claim in `reports[]`. The `note` gives the trigger and evidence. The `check` suggests a small example that can settle it. A timeout leaves an empty `note` with no confidence or check.

| Reader confidence | How to use it |
|---|---|
| `CONFIRMED` | Trace the reported failure against the selected code. |
| `PLAUSIBLE` | Check the missing fact before acting on the risk. |
| `REFUTED` | Keep the reason in the report. The driver omits the claim from the lead's input. |

In the same reply as its edits, the lead checks one case by inspection. Read `verification.path`, `verification.case` and `verification.expected`. The driver checks that the path changed and the descriptions contain text. Only running the case can establish the observed result. A malformed report or missing verification stops the proposal. Solo requests retain the original response without `verification`.

For example, a retry after a lost acknowledgement can call a provider twice. Check whether the provider recorded only one receipt. A second network call alone cannot establish a duplicate delivery.

## Review, test and undo

After a successful proposal, extract the patch with [jq](https://jqlang.org/). Read it before applying it. Confirm only the intended files and lines are present.

```bash
jq -er '.patch' "$scratch/result.json" > "$scratch/change.patch"
git apply --check "$scratch/change.patch"
cat "$scratch/change.patch"
```

After review, run `git apply "$scratch/change.patch"`, then `git diff --check` and the project's regression and release checks. Never run commands supplied by the model. If the checkout changed, regenerate and review the patch. To undo only that patch, inspect the current diff, run `git apply -R --check "$scratch/change.patch"` and then `git apply -R "$scratch/change.patch"`. Remove the two scratch files and the empty directory after verification. Use the consumer's normal review and release flow.

If the loopback model is absent, verify the proxy and model list. For cloud refusals check OAuth, entitlement, usage and the billing setting. For an invalid reply narrow the task. To end the shell setup use `unset -f coding_policy_team` and `unset TEAM_DIR`. There is no background service to stop.
