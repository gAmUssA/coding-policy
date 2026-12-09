# rexlead Cutover to Rust

## Status

superseded by 0052

## Date

2026-12-08

## Context

ADR 0047 started the Rust port of the Rex team lead (issue #184) and kept Python live until
a cutover slice. Three slices then ported every command: the record store, `board` and the
Stop gate's reader; the session commands; the gate and note commands. A coverage list
mapped every Python test to a Rust test, `pending` or `dropped` with a reason. The task
records have one owner, so the switch had to be a whole binary, never per command.

The Stop hook runs on every stop in every agent session that installs the plugin. It
cannot wait on a first build of a minute or more, and it must not fetch crates or take a
lock.

Options considered for the hook: build on demand as `rex-team.sh` does; ship a second
bootstrap for the gate; or only locate what `rex-team.sh` already built, keeping the
hold-once fallback that ADR 0029 gives a missing interpreter.

## Decision

- `rex-team.sh` runs `build-rexlead.sh`, then the `rexlead` binary it names, with the same
  paths, commands, JSON, exit codes and error envelope.
- The bootstrap builds and publishes `rexlead-stop` beside `rexlead`, `rexlead` last, so a
  present `rexlead` stays the only ready marker. `build-rexlead.sh --locate` answers only
  binaries already built and private: no cargo, no write and no lock.
- `hooks/rex-team-stop.sh` returns at once outside Rex or in a worker's terminal. Otherwise
  it locates and runs `rexlead-stop`, and with no ready binary takes the hold-once
  fallback.
- The Python package, its tests, the Python/Rust compatibility suites and the coverage
  list are deleted once every entry is `rust` or `dropped`: 500 ported, 3 dropped.
  `git log -- skills/rex-teamlead/rexlead/team.py` finds the last Python version.
  Comments citing `team.py` name the Python code each piece was ported from.
- The crate directory becomes `skills/rex-teamlead/rexlead`, and its tests stay out of
  the published plugin.
- `hooks/rex_team_status.py` stays a Python reader, outside `rexlead`. Its record-version
  test reads the writer's `SCHEMA_VERSION` from `rexlead/src/schema.rs`.

## Consequences

- Rex team rounds need macOS on Apple Silicon and cargo 1.100 or later, and the first
  command of each plugin version builds for a minute or more. uv is no longer needed for
  them.
- Until any `rex-team.sh` command has run for the installed plugin version, the Stop gate
  cannot evaluate: a marked lead is held once per stop chain, and every other Rex
  terminal that is not a worker's is allowed with a stderr warning on each stop.
- A lead marked by an older plugin version still holds through the fallback after an
  update, until the first `rex-team.sh` command builds the new binaries.
- The Rust owner refuses a symlink or another user's entry under `$REX_TEAM_HOME/<task>/`
  (`unsafe_path`) where Python followed it, and it flushes each record to disk before the
  rename.
- Behavior specification now lives only in the Rust suites. A change to the commands
  changes Rust and its tests together.
- The pull request checks (`tests.yml` `rust-macos`) are the Rust gate today: the publish
  job runs no Rust check, so a merge landing between a pull request's checks and the
  publish run is published without a Rust check of the merged tree. The publish-time gate
  is pending in [#191](https://github.com/gAmUssA/coding-policy/issues/191).
