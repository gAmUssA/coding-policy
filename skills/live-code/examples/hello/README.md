# Hello demo

A three-step greeting that runs offline. It writes only to `work/`.

Requires Bash, Git, [uv](https://docs.astral.sh/uv/getting-started/installation/) and Python 3.11 or later.

## Set up

Set `LIVE_CODE_DIR` to the absolute path of the installed `live-code` skill folder. Copy the demo into its own repository:

```sh
cp -R "$LIVE_CODE_DIR/examples/hello" ~/hello-demo
cd ~/hello-demo
git init -q && git add .
git -c user.name="Demo" -c user.email="demo@example.invalid" commit -qm "Add hello demo"
live_code() { uv run --no-project --no-python-downloads --python '>=3.11' "$LIVE_CODE_DIR/live_code.py" "$@"; }
```

## Rehearse

```sh
live_code rehearse . --slot-minutes 5          # list the commands, run nothing
live_code rehearse . --slot-minutes 5 --trust  # time and verify them
```

`--trust` runs whatever is committed at that moment. When you ask an agent, it passes `--confirm` with the value from the listing, so only the commands you saw can run.

Expect `"status": "passed"`, three timed steps and a margin.

## Prepare checkpoints

```sh
live_code checkpoint . names --trust
live_code checkpoint . count --trust
```

## Present

Ask your agent: "Use the live-code skill. I'm presenting, wait for my cues." Then give one cue at a time:

1. "Set up the demo and run the greeting." It prints `Hello, workshop!`.
2. "Greet everyone in work/names.txt." It prints `Hello, Ada!` and `Hello, Grace!`.
3. "Count the runs and the people." It prints `Run 1: greeted 2 people`.

Say "End the live-code session" for a summary of local changes.

## Rescue

```sh
live_code rescue . names --trust   # by name
live_code rescue . 3 --trust       # by number
```

Each command creates a folder beside this one and prints where to continue. Your original folder stays as it was.

## Reset

```sh
bash scripts/reset.sh
```
