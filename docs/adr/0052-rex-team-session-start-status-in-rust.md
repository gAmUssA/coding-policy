# Rex Team Status at Session Start in Rust

## Status

superseded by 0055

## Date

2026-12-08

## Context

ADR 0048 added `hooks/rex-team-status.sh`, a non-owner reader of the task records
that names each live team worker at session start. It ran `hooks/rex_team_status.py`,
the last Python in the team lead, with its own copy of the record version. ADR 0049
kept it outside `rexlead`. A schema bump had to update two languages, and the reader
followed symlinks and read FIFOs before its Rex deadline started.

Options considered:

- Keep the Python reader. Two record parsers and two version constants stay in step
  by test alone.
- Build `rexlead` at session start. A cold build takes a minute or more, needs cargo
  and the network, and overruns the host's per-child deadline.
- Locate the `rexlead` already built for this plugin version and run a private mode
  of it, as the Stop gate locates `rexlead-stop` (ADR 0049).

## Decision

- `rexlead --session-start-status` is the reader
  (`skills/rex-teamlead/rexlead/src/session_status.rs`). The binary dispatches that one
  exact argument before the `team` parser. It stays out of the help text.
- The reader uses the crate's `SCHEMA_VERSION`, JSON and timestamp code. It takes no
  lock, migrates nothing and writes nothing.
- It refuses a symlink, a non-regular file and an oversized record with a warning,
  and reads the next record.
- All `rex` calls share one monotonic deadline. A block id outside `[A-Za-z0-9:-]`
  never reaches Lua. Only checked names and the five state words reach the session.
- `hooks/rex-team-status.sh` stays the entry point and keeps its guards. It finds the
  binary with `build-rexlead.sh --locate --path` and never builds it. That mode keeps
  the locator's JSON stdout and writes the bare path on descriptor 3, so the hook
  needs no JSON parser.
- **No usable binary.** A fresh plugin version has none until a `rex-team.sh` command
  builds it, and the binary can also fail. In either case the hook checks only whether
  task records may exist, in the directory `rexlead` would read: `$REX_TEAM_HOME`,
  else `$HOME/.rex-team`, else the account home's `.rex-team` when `HOME` is unset.
  It reads the name verbatim, trailing newlines included. The hook stays silent only
  when that directory provably does not exist (its nearest existing ancestor stats
  and is either a searchable directory or not a directory at all) or a `find`
  listing by name finds no `*.json` entry and reports no error. Anything else gets
  one `state unknown` status, never "no workers": an unlistable directory, an
  unsearchable ancestor, a symlinked ancestor whose target cannot be stat'd, or a
  listed entry whose metadata cannot be read. No shell glob option changes the
  answer. The hook parses no record and calls no Rex on that path.
- The two causes get different statuses. A failed lookup names the build step (run
  any `rex-team.sh` command once, then start a new session) and warns with the
  quoted locator command that shows why. A located binary that exits non-zero names
  its exit status and `team status --task <task>` as the way to see why.
- The reader treats a records directory that exists but cannot be listed as an unknown
  state too.

## Carried Forward from ADR 0049

Everything else [ADR 0049](0049-rexlead-cutover-to-rust.md) decided still holds: the
`rex-team.sh` bootstrap, the private `--locate` and `rexlead-stop`, the Stop hook's
hold-once fallback, the deleted Python package, the macOS-on-Apple-Silicon requirement
and the pending publish-time gate (#191). Read that record for each decision.

## Consequences

- One parser and one version constant serve every record reader. A schema bump updates
  `session_status.rs` in the same crate, and `tests/status_reader.rs` covers it.
- The roster needs the binary, so it works only on macOS on Apple Silicon (ADR 0047).
  Elsewhere, and before the first build, a Rex terminal with records gets the unknown
  status. Stale, corrupt or workerless records can raise that false alarm. The design
  accepts it so a plugin update never hides live work.
- The shell harness fakes the locator and binary, so the wrapper still runs on Linux
  CI. The real hook-to-Rust path runs in the macOS cargo job.
- Readers and owners stay as before: the Stop gate (ADR 0049), the records-only board
  (ADR 0046), and the host's deadline and aggregation (ADR 0006). This record
  supersedes ADRs 0048 and 0049.
