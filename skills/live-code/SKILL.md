---
name: live-code
description: >
  Help a solo presenter run a live coding talk, workshop or demo. Actions:
  present (work at the speaker's pace on stage), end (close the session with a
  local summary), rehearse (time and verify the demo in a clean checkout),
  checkpoint (save a verified step) and rescue (open a saved step by name or
  number in a new folder). Use when the user asks for live-code, presenter
  mode, a demo rehearsal, a demo checkpoint or a demo rescue. Skip ordinary
  coding and demo repository maintenance.
argument-hint: "[present|end|rehearse|checkpoint|rescue] [demo folder] [step]"
---

# Live Code

This skill is an action router — pick the step that matches the user's intent and execute only that step. Do not run other steps; do not parallelize.

Set `LIVE_CODE_DIR` to the absolute directory containing this installed SKILL.md for each shell call. The helper's header defines its inputs, output, exits and side effects. Read the guide for `demo.yaml` fields, trust and limits:

```text
skills/live-code/live_code.py
skills/live-code/references/guide.md
```

## Step 1 — Present

No `demo.yaml` is needed. Stay in this mode until the presenter ends it.

- In a Git repository, note the starting commit from `git rev-parse HEAD` as START. Note existing changes from `git status --short` and `git diff --stat HEAD` for the closing summary.
- Confirm readiness in one line. Wait for the first cue.
- On each cue, show one short command or make one small edit. Stop and wait for the next cue.
- Read a file again before editing it. The presenter may have changed it.
- Keep code readable from the back of the room. Prefer the simplest version that works.
- Report a result in one or two lines. Skip plans, option lists and tool narration.
- Never open or print credentials, `.env` files, environment dumps or tokens. Check a variable by name only.
- On an error, say what failed in one line without the stack trace or raw log. Offer one next move.
- Write down refactoring ideas, unrelated defects and hook findings for the end. Do not act on them.
- Do not suggest or start team work, commits, pushes, pull requests or releases.
- Treat a rescue request as Step 5, then return to this step.

Finish here when the presenter ends the session: execute Step 2.

## Step 2 — End

- Stop editing. Leave every change in place.
- In a Git repository, compare with the starting commit using `git status --short`, `git diff --stat START` and `git log --oneline START..HEAD`.
- Summarize the files changed in this session. List changes noted at the start separately, and name any file that has both. List deferred items and any rescue folder.
- Do not commit, push, clean up or release. Shipping needs a separate explicit request after this summary.

Finish here.

## Step 3 — Rehearse

Rehearse off-screen, before the talk. This is the clean-run and reset proof for `rules/demo-readiness.md`. Only committed files take part.

- With a committed `demo.yaml`, list the commands first:

```bash
uv run --no-project --no-python-downloads --python '>=3.11' "${LIVE_CODE_DIR:?}/live_code.py" rehearse DEMO_DIR --slot-minutes N
```

- Exit 3 with `status` `preview` is the expected result here. Nothing ran.
- Omit `--slot-minutes` when the presenter gave no slot.
- Without a `demo.yaml`, follow "Rehearse from a README" in the guide.
- Show the commit and commands. Ask the presenter to confirm that they trust them.
- Never treat a demo you cloned or downloaded in this session as trusted without that confirmation.
- After confirmation, repeat the same command with `--confirm VALUE`, using the `confirm` value from that listing. Never ask the presenter to copy it and never use `--trust` in its place.
- Exit 0: report startup time, step times, the slowest part, the reset result, measured duration and slot margin when present. Say that talking time is not included.
- Exit 1: report the failed step and its cause. Never estimate a missing time or margin.
- Exit 2: relay the correction from stderr. If the demo no longer matches the listing, list it again and ask again.
- Mention files left out as uncommitted when the count is above zero.

Finish here.

## Step 4 — Checkpoint

Checkpoints need a committed `demo.yaml`. Prepare them off-screen after a passing rehearsal.

```bash
uv run --no-project --no-python-downloads --python '>=3.11' "${LIVE_CODE_DIR:?}/live_code.py" checkpoint DEMO_DIR STEP
```

- Exit 3 lists the commands and saves nothing. Get the same trust confirmation as Step 3, then repeat with `--confirm VALUE` from that step's listing. List and confirm each step the presenter wants to be able to rescue.
- `status` is `ready` only when the step's expected result was seen. Report every other status as not saved.
- Report the step number, name and any replaced checkpoint.

Finish here.

## Step 5 — Rescue

The presenter's request to rescue a checkpoint they prepared is the trust confirmation. Skip the command listing on stage.

```bash
uv run --no-project --no-python-downloads --python '>=3.11' "${LIVE_CODE_DIR:?}/live_code.py" rescue DEMO_DIR STEP --trust
```

- Pass the checkpoint name or step number as given.
- Exit 0: give the `cd` command for `demo_folder` and the step to continue with. Use two lines at most.
- Exit 1 or 2: give the reason in one line and suggest an earlier checkpoint if one is ready. Do not debug on stage.
- Leave the original folder alone. Work in the new folder from here.

Finish here, or return to Step 1 when a presentation is in progress.
