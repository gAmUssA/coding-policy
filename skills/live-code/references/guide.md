# Live-code guide

## Ask for it

Plain language works in any client that has the skill installed:

- "Use the live-code skill. I'm presenting, wait for my cues."
- "End the live-code session."
- "Use live-code to rehearse demos/hello for a 20 minute slot."
- "Use live-code to checkpoint the names step."
- "Use live-code to rescue step 3."

Some clients also offer a shortcut such as a slash command or skill picker. The name and syntax depend on the client and install method, so check its skill list. If a client does not load skills, ask it to read this skill's `SKILL.md`, or run the helper yourself.

Start the session before you go on stage. Session-start messages then stay off-screen.

## Requirements

Git, [uv](https://docs.astral.sh/uv/getting-started/installation/) and Python 3.11 or later on macOS or Linux. The helper uses only the Python standard library and never downloads Python. Presenter mode needs none of these.

## demo.yaml

You own this file. Nothing in the skill writes it. Commit it in the demo folder, which can be any folder in the repository. Write it in JSON syntax, which is also valid YAML. Block-style YAML is refused. Indent with spaces.

| Field | Since | Required | Meaning |
|---|---|---|---|
| `schema_version` | 1 | yes | `1` |
| `requires` | 1 | no | Commands that must be on `PATH` |
| `env` | 1 | no | Names of environment variables that must be set. Never values |
| `setup` | 1 | no | Command that creates configuration and data |
| `reset` | 1 | yes | Command that returns the demo to its start. Safe to run twice |
| `timeout_seconds` | 1 | no | Limit for each command, 1 to 1800. Default 120 |
| `steps` | 1 | yes | 1 to 50 steps, in order |

Each step has:

| Field | Since | Required | Meaning |
|---|---|---|---|
| `name` | 1 | yes | Starts with a letter, then `a-z`, `0-9` and hyphens |
| `run` | 1 | yes | Command that performs the step |
| `expect` | 1 | yes | Exact text that must appear in the output |
| `commit` | 1 | no | Full ID of an earlier commit to switch the code to before this step |

List every `env` name in the demo's `.env.example` with a placeholder value, what it is for and where to get it. Keep real values out of the repository.

Commands run with `/bin/sh` in the demo folder, with your environment and no keyboard input. A command must finish. Processes it leaves in the background are stopped with it: they get SIGTERM and up to 2 seconds to clean up, then are killed. Start a service with a tool that detaches it, such as `docker compose up -d --wait`, and stop it in `reset`.

On stage you type the edit. In rehearsal `run` has to make it. Pick one:

- Keep each finished file in the repository and copy it into an ignored working folder, as the [hello example](../examples/hello/README.md) does.
- Keep one commit per step and name it in `commit`. Use `git rev-parse TAG` to get the ID. Have commands write only to ignored files.

Unknown fields are refused. A later schema version will keep reading version 1.

## Rehearse from a README

1. Read the README's prerequisites, start, demo and reset commands.
2. Draft a manifest in a temporary folder outside the project. Copy the commands as written and take each `expect` from output the README promises.
3. If the README has no reset or no expected output, tell the presenter. Use `"reset": "true"` only when they confirm the demo keeps no state.
4. Rehearse with `--manifest FILE`. List the commands and confirm trust as usual. Editing the draft after the listing needs a new listing.
5. Offer the draft for the presenter to commit as `demo.yaml`. Do not add it to the project unasked.

Checkpoints need the committed file.

## What rehearse proves

The demo runs twice from one clean checkout: setup, every step, reset, then all of it again. A reset that leaves state behind fails the second pass. `measured_seconds` covers setup and steps in the first pass. The slot margin subtracts only that, so leave room for talking and typing.

Output from commands is checked and dropped. To diagnose a failure, rerun the failing command off-screen. `rehearse --keep` retains the workspace after the helper attempts reset. Generated files can be gone, and command output is not saved.

## Checkpoints

A checkpoint marks the end of a step. It is saved only after setup and every step up to that one pass in a clean checkout. It is a Git ref in your local repository, `refs/live-code/<hash>/<number>-<name>`, that points at the verified commit. `<hash>` is the first 12 hex digits of the SHA-256 of the demo folder's path in the repository with a trailing slash, such as `demos/hello/`, or of empty text at the repository root. It holds no data, environment values or uncommitted files. Git owns the storage format: see [git-update-ref](https://git-scm.com/docs/git-update-ref) and [gitrepository-layout](https://git-scm.com/docs/gitrepository-layout).

- Change the demo, commit, then prepare the checkpoint again. The output names the one it replaced.
- List them with `git for-each-ref refs/live-code`. Remove one with `git update-ref -d REF`.
- `git push` and `git push --tags` leave them local. `git push --mirror` publishes them.

Rescue replays setup and the steps up to the checkpoint in a new folder beside the repository, named `<repository>-rescue-<step>`. Use `--into DIR` to choose another new folder. It never reuses a folder. A failed rescue keeps the new folder so you can run `reset` there. Delete rescue folders yourself after the talk.

## Trust

Demo commands run as you. They can read your files, use your credentials and reach the network. A separate Git checkout protects your working files from accidents. It is not a sandbox. Run only demos you have reviewed.

- Nothing runs without `--confirm` or `--trust`. Without them the helper lists the commit, the commands and a `confirm` value.
- `--confirm VALUE` runs only what that listing showed. If the commit, the `--manifest` file, the action or the step differs, nothing runs and you list again. Agents use this for rehearsals and checkpoints.
- `--trust` runs the demo as it is now. Use it when you type the command yourself for a demo you trust. Rescue on stage also uses it, on the commit your checkpoint saved.
- Neither choice is stored. The next run needs its own.
- Keep credentials out of commands. The listing shows them as written.
- Rescue folders share ports, containers, databases and cloud accounts with your original demo. Use separate names and ports, or stop the original first.
- The helper never contacts a remote. New folders have no Git remote.
- Submodules and Git LFS content are not downloaded.
