# Rex Team Lead State Schema

Owner: the Rust `rexlead` binary in `skills/rex-teamlead/rexlead` (the `team` command,
run through `rex-team.sh`; [Coding Policy ADR 0049](https://github.com/gamussa/coding-policy/blob/main/docs/adr/0049-rexlead-cutover-to-rust.md)). It is the
only writer. It is the only reader that migrates; `rexlead-stop`
(the Stop gate, `skills/rex-teamlead/rexlead/src/hook.rs`, run by `hooks/rex-team-stop.sh`), `rexlead --session-start-status` (Session-Start Reader, below), `hooks/stop-handoff-hygiene.sh` (Worktree Reader, below) and the `board` command
(`skills/rex-teamlead/rexlead/src/board.rs`) are non-owner readers, described below. One record per task at
`$REX_TEAM_HOME/<task>.json` (default `~/.rex-team/<task>.json`), written
whole and atomically through a temporary file of its own (`<task>.json.<random>.tmp`),
flushed to disk, then renamed into place, and the directory flushed after the rename. Every command that writes the record does so under the advisory
lock `$REX_TEAM_HOME/<task>.lock` (`flock(2)`, reentrant within a thread), so
writers in separate processes lose no entry: `up`, `assign`, `diagnose`, `down`,
`resolve`, `stow` and `retro` hold it for the whole command; `check`, `spawn` and
the notes `authority`, `package`, `verdict` and `wait` leave in the ledger and
attention list re-read the record and save it inside a short locked section, so
their slow work (the runs, the agent starting, the network) never holds it.
`board` reads every record and never locks, migrates or writes one (Board, below).
`status`, `standup`, `ledger`, `attention`, `resume` and `retros` only read, except that
`standup --ask` holds the lock around each worker's live check and paste, and saves an
obligation in a short locked section as `wait` does, and except that
any of these commands that reads an older record migrates it under the same lock, on a fresh
read, and skips the save when another writer already migrated it. Report files
live in `$REX_TEAM_HOME/<task>/reports/`. `check` keeps no command output.

Until ADR 0049 the Python `rexlead` package owned these records, under the same lock
and temporary-file names. The Rust owner reads, validates and migrates every record
the Python owner wrote (`schema_version` 1 to 12), and writes the same bytes for every
record whose text and file names are UTF-8. Where a command writes under
`$REX_TEAM_HOME/<task>/`, a symlink or another user's entry is refused (`unsafe_path`).

## Record, `schema_version` 16

Every field is required unless marked optional; none has a default. The
writer writes every field on every save.

| Field | Type | Meaning |
| --- | --- | --- |
| `schema_version` | integer | `16` |
| `legacy_fixes` | positive integer, optional | Version 16 migration only. Spent repairs above the new budget after existing diagnosis grants. Never exceeds the spent count minus two. |
| `prior_fixes` | nonnegative integer or null | Required from version 16. Total marked repairs of removed writers. Null until a writer with a dispatch is removed. Zero preserves a spent initial assignment. |
| `title` | string or null | Required at `schema_version` 14. One line of 1 to 80 characters after trimming, with no control characters, or null. `up --title` stores the trimmed text. A repeated `up --title` replaces it. A repeated `up` without `--title` leaves it, and the first `up` with none stores null. When it is a non-empty string, `spawn`, `assign`, `wait` and `check` prefix the worker tab with `<title> · `. Added in `schema_version` 14 |
| `task` | string | Task id, `[a-z][a-z0-9-]{0,30}`. `up` refuses a task id starting with `lead-` unless a record of that name exists as a regular file that loads; a missing entry, a symlink, a directory, an unreadable file or a record that does not load is refused before the lock. A record already named `lead-*` stays valid from `schema_version` 14: `up` on it and every other command, the board and the status hint read and operate on it as before. Its `<task>.lock` lies in the namespace of the lead-marker locks `lead-<session id>.lock`, which is why new ones are refused |
| `repo` | string | Absolute path of the repository the round works on |
| `base` | string | Commit the round started from (`HEAD` at `up`) |
| `session` | string | The task's Rex session id (`session:<uuid>`) |
| `workers` | object | Role name → worker, below |
| `retros` | array | Required at `schema_version` 8, empty by default; each entry is a retrospective, below. Added in `schema_version` 8 |
| `lead_session` | string or null | Required at `schema_version` 7. The `REX_SESSION` of the terminal where `up` last ran inside Rex, which binds the Stop gate (`hooks/rex-team-stop.sh`) to that lead; null until `up` runs in a Rex terminal, and an `up` outside Rex leaves it as it was. Added in `schema_version` 7 |
| `attention` | array | Required at `schema_version` 6, empty by default; each entry is an obligation, below. Added in `schema_version` 6 |
| `stows` | array | Required at `schema_version` 6, empty by default; each entry is a stowed note, below. Added in `schema_version` 6 |
| `ledger` | array | Required at `schema_version` 5, empty by default; each entry is a ledger entry, below. Added in `schema_version` 5 |
| `diagnoses` | array | Required at `schema_version` 4, empty by default; each entry is a diagnosis, below. Added in `schema_version` 4 |

Obligation, one per thing the operator owes an answer; exactly these keys:

| Field | Type | Meaning |
| --- | --- | --- |
| `id` | string | `a<n>`, unique in the record |
| `kind` | string | `blocked`, `error`, `stall`, `fix_exhausted`, `delivery_unconfirmed` or `stopped` |
| `role` | string | The worker the obligation is about |
| `detail` | string | A fixed sentence the command wrote; never a tool's or an agent's text |
| `opened_at` | string | ISO-8601 with a UTC offset |
| `resolved_at`, `resolution` | string or null | Both null while open, both set when resolved. Two writers resolve: `resolve`, whose `resolution` is the lead's words, and `diagnose`, whose `resolution` is the generated sentence `the judge ruled <remedy> and granted <n> more fix round(s)` or `the judge ruled stop`. Either is 1 to `RESOLUTION_MAX` characters |

`wait` opens `blocked`, `error` and `stall`; `assign` opens `fix_exhausted` and
`delivery_unconfirmed`; `diagnose` opens `stopped` and, in the same save, resolves
the writer's open `fix_exhausted` obligation (a ruling answers the exhaustion). A command opens nothing when
an open obligation of the same `kind` and `role` exists. `attention` lists the
open ones, `--all` the resolved too. A resolved obligation never reopens; the
next occurrence opens a new `a<n>`.

Retrospective, one per `retro`; exactly these keys:

| Field | Type | Meaning |
| --- | --- | --- |
| `id` | string | `r<n>`, unique in the record |
| `path` | string | `$REX_TEAM_HOME/<task>/retros/<id>.md` |
| `sha256` | string | SHA-256 of the file when saved; `retros --id` refuses with `retro_unverified` once it differs or is gone |
| `at` | string | ISO-8601 with a UTC offset |
| `covers` | object | Non-negative integers `ledger`, `diagnoses`, `attention`, `stows`, `workers`: what the digest counted |

The file's first line is `schema_version: 1`, its format version: `retros --id`
refuses any other with `retro_unverified` and never migrates it. The rest is the digest `retro` computed from the record (base, each worker's
assignments and fix rounds, ledger entries by event, each diagnosis, obligations
opened and resolved) followed by the lead's conclusions, UTF-8 and written once
by an exclusive create, never overwritten: a later retrospective is a new `r<n>`.

Stowed note, one per `stow`; exactly these keys:

| Field | Type | Meaning |
| --- | --- | --- |
| `id` | string | `s<n>`, unique in the record |
| `path` | string | `$REX_TEAM_HOME/<task>/memory/<id>.md`, the note's copy |
| `sha256` | string | SHA-256 of the copy when stowed |
| `at` | string | ISO-8601 with a UTC offset |

`resume` reads the latest stow, or `--id`, and refuses with `memory_unverified`
when the file is missing or its hash differs. What it returns is a hint for a
lead that lost its conversation, never proof of the task's state: the lead
rebuilds the state from `status` and `ledger`.

Ledger entry, one per fact a command reached an answer on. Every entry carries
`event` and `at` (ISO-8601 with a UTC offset) and exactly the fields its event
names; no other key is allowed:

| `event` | Fields | Written by |
| --- | --- | --- |
| `authority` | `repo`, `viewer_login`, `owner_login` (strings), `authorized` (boolean) | `authority`, on a verdict |
| `check` | `role`, `candidate`, `verdict` (strings) | `check`, once its runs are classified |
| `package` | `candidate`, `package` (strings) | `package` |
| `verdict` | `role`, `candidate`, `verdict`, `report` (strings) | `verdict`, on a valid report |

An entry is not added when the latest entry for the same subject already says
it: the subject is the `repo` of an `authority`, the `role` and `candidate` of a
`check` or `verdict`, the `candidate` of a `package`. A result that changes and
changes back is therefore recorded each time, and `at` is the first time of the
latest run of identical entries. A refused command adds nothing. `ledger` prints the entries in
the order the facts arrived, with each recorded diagnosis. The ledger is a
last-seen snapshot of what each command answered, never proof the branch is
still there.

Diagnosis, one per recorded `diagnose`:

| Field | Type | Meaning |
| --- | --- | --- |
| `judge` | string | The judge role that ruled |
| `nonce` | string | The judge dispatch's nonce; one dispatch records once |
| `remedy` | string | `continue`, `restructure` or `stop` |
| `bound` | integer, optional | 1 to `BOUND_CEILING`; present for `continue` and `restructure`; absent, never null, for `stop` |
| `candidate` | string | The commit the judge reviewed |
| `report` | string | The judge's report path |
| `report_sha256` | string | SHA-256 of that report when recorded; any writer assignment refuses with `diagnosis_unverified` once the file is missing or differs |
| `assessment` | string | The investigator report the judge cited |
| `recorded_at` | string | ISO-8601 with a UTC offset (`+00:00`), as `sent_at` |

Worker:

| Field | Type | Meaning |
| --- | --- | --- |
| `agent` | string | `claude`, `codex` or `grok`; `pi` from `schema_version` 10; `copilot` from `schema_version` 11; `agy` from `schema_version` 12 |
| `model`, `effort` | string or null, optional | For Copilot Fusion, `effort` selects a tier (`standard`, `high` or `max`) at launch. Launch flags given to `spawn`; absent or null means the agent's default. A `pi` worker requires `model` as `<provider>/<id>` |
| `allow_all` | boolean | Required at `schema_version` 9. `true` when `spawn` added the agent's allow-all flag. `false` means the worker was started without the allow-all flag. `launch_mode` says what that means. Added in `schema_version` 9 |
| `launch_mode` | string | Required at `schema_version` 13. One of `allow-all`, `ask-first`, `legacy`. `spawn` records `allow-all`, or `ask-first` for a `--safe` spawn of claude, grok or codex. A worker of a record below 13 migrates to `allow-all` when `allow_all` is true, otherwise `legacy` (the launch mode is unknown). A reconnected `launch` is rebuilt from this field: `ask-first` reports the kind's ask-first flags, `allow-all` the allow-all flags, `legacy` the agent argv with no permission flags. A repeated `spawn --safe` against an allow-all or `legacy` claude, grok or codex worker is `tier_mismatch`. A repeated `spawn` without `--safe` against a `legacy` worker reconnects. At 13 the pair is invariant: `launch_mode` `allow-all` if and only if `allow_all` is true; `ask-first` and `legacy` require `allow_all` false; `ask-first` is admitted by `ASK_FIRST_SINCE` at the record's version (`claude` at 13, `grok` and `codex` at 15). Every mismatch is `state_corrupt` naming `launch_mode`. Added in `schema_version` 13 |
| `window` | string | The worker's Rex window (tab) id (`window:<uuid>`) |
| `block` | string | The worker's Rex block id (`block:<uuid>`) |
| `worktree` | string | Absolute worktree path |
| `branch` | string or null, optional | `team/<task>-<role>` for a writer; absent or null for a read-only checkout. A `pi` worker requires it: pi is a writer only |
| `commit` | string | Commit the worktree started at |
| `dispatches` | array | Each `assign`: `{nonce, report, sent_at, head, fix, progress}`; the last is current. `head` is the worktree's `HEAD` at `assign` and `fix` is `true` on a counted fix round (absent otherwise); both added in `schema_version` 3, absent on a dispatch made before it. Optional `progress` from version 16 is a nonblank string on a marked repair only. |
| `check` | object or null, optional | The latest `check` of a writer: `{candidate, verdict, checked_at}`; absent or null means none ran. Added in `schema_version` 2 |

`check.candidate` is the commit the runs tested, `check.verdict` is `pass`,
`fail` or `invalid`, and `check.checked_at` follows the `sent_at` format below.

`sent_at` is an ISO-8601 date and time with a UTC offset (`+00:00`); the
reader refuses a value without a time, without an offset, or at another
offset. The record's `task` must equal the task it is stored under. A worker's program status counts
toward `wait` only when its `updated_at` is at or after the current
dispatch's `sent_at`.

Files under `$REX_TEAM_HOME/<task>/reports/`: `<role>-<n>-<last 8 of nonce>.md` (a dispatch's
report) and `review-<base7>..<candidate7>.diff` (the package `package` writes;
rebuilt identically, never overwritten with different content). `rexlead`
owns the package schema, `schema_version: 1` on its second line, then `BASE:`, `HEAD:`,
`## Commits`, `## Stat` and `## Diff`. Only `package` writes it; the tester
reads it, refuses a missing or other `schema_version:` as BLOCKED, and never upgrades it.

## Naming

Every name is derived from the task id and the role, so a session opened on
any Rex client, Rex for iOS or a remote viewer included, reads at a glance.
Rex draws each tab's live state (working, blocked, done) itself; the labels
add who the tab is and how its last assignment ended.

| Rex object | Label | Set by |
| --- | --- | --- |
| Session | `team-<task>` | `up` |
| The session's own shell tab | `shell · <repo>` | `up` |
| Tab (window) | `<role> · <agent>` | `spawn` |
| Tab after a dispatch | `<role> · <agent> · #<n>` | `assign`, `n` counting that worker's dispatches |
| Tab after `wait` | `<role> · <agent> · #<n> delivered`, `· #<n> no report`, `· #<n> blocked: <kind>` or `· #<n> error` | `wait` |
| Tab after `check` | `<role> · <agent> · #<n> checks pass`, `· #<n> checks fail` or `· #<n> checks invalid`; no `#<n>` before the first dispatch | `check` |
| Pane (block) | `<task>-<role>`, the stable handle for `rex -b` | `spawn` |
| Branch | `team/<task>-<role>` (writers only) | `spawn` |
| Worktree | `~/.worktrees/<repo>/<task>-<role>` | `spawn` |

When `title` is a string, every worker tab label starts with `<title> · `. The shell tab and the session name stay as written.

A tab label is cosmetic: a failure to set it comes back as `tab_label_error`
in the command's JSON and never fails the command. Roles are lowercase
(`dev`, `review`, `review-2`), so a tab never needs more than its role, its
agent and its latest outcome.

## Contract

- The owner migrates on read. A record is validated by its own version's shape, then rewritten at the current version, `16`: each worker of a version-1 record gets `check: null`, a record below 4 gets `diagnoses: []`, a record below 5 gets `ledger: []`, a record below 6 gets `attention: []` and `stows: []`, a record below 7 gets `lead_session: null` (no lead is bound until `up` runs in its terminal), a record below 8 gets `retros: []`, each worker of a record below 9 gets `allow_all: false` (it was started without the allow-all flag; `launch_mode` says what that means), each worker of a record below 13 gets `launch_mode` `allow-all` when `allow_all` is true, otherwise `legacy`, a record below 14 gets `title`: null, a record below 16 gets `prior_fixes: null`, and a dispatch made before version 3 keeps no `head` or `fix`.
- `2` adds the optional worker `check`, `3` the optional dispatch `head` and `fix`, `4` the `diagnoses` list, `5` the `ledger` list, `6` the `attention` and `stows` lists, `7` the `lead_session` field, `8` the `retros` list, `9` the worker `allow_all` boolean, `10` the worker agent `pi`, `11` the worker agent `copilot`, `12` the worker agent `agy`, `13` the worker `launch_mode` string and `ask-first` for `claude` (`ASK_FIRST_SINCE`), `14` the record `title` string or null, `15` `ask-first` for `grok` and `codex` (`ASK_FIRST_SINCE`), `16` the task counter and optional dispatch `progress`. Each is additive.
- A field newer than the record's version (`check` below 2, `head` or `fix` below 3, `diagnoses` below 4, `ledger` below 5, `attention` or `stows` below 6, `lead_session` below 7, `retros` below 8, worker `allow_all` below 9, worker agent `pi` below 10, worker agent `copilot` below 11, worker agent `agy` below 12, worker `launch_mode` below 13, `title` below 14, worker `launch_mode` `ask-first` on a `grok` or `codex` worker below 15, `prior_fixes`, `legacy_fixes` or `progress` below 16) was written by no plugin and is refused with `state_corrupt`.
- Adding an `ask-first` kind is a `schema_version` bump that adds it to `ASK_FIRST_SINCE`, and this Contract lists it: `claude` at 13, `grok` and `codex` at 15. The probe procedure is `skills/rex-teamlead/references/safe-spawn.md`.
- A record with a higher integer `schema_version` was written by a newer plugin; the reader refuses it with `state_newer` and the instruction to update coding-policy, and writes nothing.
- Any other `schema_version`, a required field that is missing or of the wrong type, a dispatch without `nonce`, `report` and `sent_at`, or a `check` without `candidate`, a known `verdict` and a UTC `checked_at`, is refused with `state_corrupt`, naming the field; the reader writes nothing.
- A record whose text repeats a key, or holds `NaN` or `Infinity`, is refused with `state_corrupt` naming the key or number; the reader writes nothing. Every non-owner reader refuses it too: the Stop gate (`hook.rs`) and the lead-marker release (`markers.rs`) read it as a record that cannot be read, `board` refuses it, `rexlead --session-start-status` skips it with a warning (Session-Start Reader), and `hooks/stop-handoff-hygiene.sh` reads it as an unparseable record (Worktree Reader).
- A missing record reads as "no task", answered with `no_task` and the `team up` command to run.
- The record is a last-seen snapshot. `up` re-checks the session is live in Rex, and `assign` re-reads the worker's live status before any input.
- `status` reports each worker's recorded `block` as it stands, never a live check that the block exists.
- `check` writes the worker's `check` only after its runs are classified; a refused `check` writes nothing. A recorded `check` reports what ran at `candidate`, never that the branch is still there.
- `up` on a task whose session is gone opens a new session and keeps the base and the workers; their tabs are gone until `down` forgets them.
- `spawn` of a role whose worker is live reconnects to it, unless its `--ref`, resolved as a fresh spawn resolves it, names another commit than the recorded `commit` or the other of writer and read-only, which is exit 1 `tier_mismatch`; on a path left by an earlier spawn it adopts that worktree; a launch Rex refused removes the worktree and branch it created; a launch Rex did not answer, or answered unreadably, keeps them and names the tab that may be running; a record that cannot be saved after the launch closes the tab, then removes them, or names the tab and keeps them when the close fails; a save that failed after its rename landed, so the record already names the worker, keeps the tab and them; a failed save whose record, read back, lacks the worker closes the tab and removes them; a failed save whose record cannot be read back keeps the tab and them and names both with the `down` command.
- `down` closes each live tab, removes a read-only checkout with `--force` only after `git worktree list` shows it is still detached at the recorded `commit`, keeps a writer's worktree, and forgets each worker once its own cleanup succeeded; a checkout it cannot remove keeps its worker recorded and fails the command with `worktree_remove_failed`, so the next `down` retries it. Reports stay. Its result names the task's `session` and the `workers_left` count; it never closes the session (`skills/rex-teamlead/SKILL.md` Step 23).

## Worker Environment

Every worker runs on the operator's subscriptions or a local model, never on an API
key or other metered billing. Rex starts the worker's argv through the login shell,
whose profile may export API keys, so `spawn` removes them inside the argv itself:
`env -u <name> … REX_TEAM_TASK=<task> REX_TEAM_ROLE=<role> [COPILOT_ALLOW_ALL=true] <agent argv>`.

- The names are `WORKER_UNSET_ENV` in `skills/rex-teamlead/rexlead/src/commands/session/spawn.rs`: the provider API keys and cloud-billing switches found in the installed `claude`, `codex`, `grok`, `agy` and `pi`; copilot's own reads could not be listed. Without them no agent selects a metered provider through its environment; settings files an agent keeps on disk are not read here.
- Pi runs only on a local model. `spawn` refuses, with a usage error before any tab, worktree or record write, a `--model` whose provider (the text before the first `/`) is not in `PI_LOCAL_PROVIDERS`: the `ollama` the docs and tests name, and the installed pi's own custom providers that serve from loopback. Every pi built-in provider is hosted and absent, and an unknown provider is refused.
- A pi worker also starts without the cloud credentials pi's bundled AWS and Google SDKs read (`PI_UNSET_ENV`: the `AWS_*` key, session, profile, role, container and file variables, `GOOGLE_APPLICATION_CREDENTIALS`, `GOOGLE_GENAI_ACCESS_TOKEN`, `CLOUDSDK_CONFIG`). Other kinds keep those for the work itself; the Bedrock and Vertex switches they read are removed.
- Not removed: subscription logins (`CLAUDE_CODE_OAUTH_TOKEN`, `CODEX_ACCESS_TOKEN`, copilot's `GH_TOKEN`/`GITHUB_TOKEN`) and base URLs.
- The removal applies to every agent kind in allow-all and `--safe` mode alike; no flag keeps a variable.
- Every file a record names (a dispatch's report, a stowed note, a retrospective) is read as a regular file of at most 16 MiB, opened without following a symlink and without blocking: a symlink, FIFO, device, directory or larger file is unreadable, as a missing one is, and a command that needs it fails visibly rather than hang.
- A repeated `spawn` that reconnects to a live worker (`reused: true`) launches nothing. The reported `launch` is rebuilt from the recorded `launch_mode`: `ask-first` reports the kind's ask-first flags, `allow-all` the allow-all flags, `legacy` the agent argv with no permission flags. A repeated `spawn --safe` against an allow-all or `legacy` claude, grok or codex worker is `tier_mismatch`. A repeated `spawn` without `--safe` against a `legacy` worker reconnects. A worker started by an earlier plugin version keeps the environment and model it started with until `down` and a fresh `spawn`. A follow-up live check uses a fresh spawn.
- The record stores none of it: the launch environment is fixed by the plugin version, not by the record.

## Lead Markers

`up` writes `$REX_TEAM_HOME/leads/<session id>` (the terminal's `REX_SESSION`
without its `session:` prefix, only when it is letters, digits, `.`, `_` and `-`)
when it runs in a Rex terminal. The file is the single line `schema_version: 1`;
`rexlead` owns and writes it, and the Stop gate's failure paths (the wrapper in
shell, the gate in `rexlead-stop`) read it as the positive proof that this terminal ran `up`
as a lead, because `REX_SESSION` alone marks nothing. A reader accepts exactly that
line: a missing, empty or other-version file is no marker, a marker that exists but
cannot be read counts as one (the failure paths hold once rather than guess), and no
reader migrates it. `up` writes it only after it has succeeded (a failed `up` leaves none, and a marker
it cannot write is a warning, never a failure). `down` that leaves a task with no
workers removes it, unless another record bound to this terminal still has workers or
is of a version this plugin does not read or cannot be read; `spawn` writes it again,
so a terminal that leads workers is always marked, including on a spawn that only
reconnects. Before removing it, `down` validates every other record with the record validator.
It reads them directly; a record of any older version is migrated by the
owner before it decides. The other task's lock is tried before its record is read and held
through the read, the validation and the migration, never waited for, because this `down`
already holds its own and the marker lock (ADR 0036). A busy lock keeps the marker with a
warning, and the record is not read. A record that is malformed, names another task than its file,
or is of a version it does not read keeps the marker with a warning, and a record bound to
this terminal that still lists workers keeps it only when Rex confirms one of those
worker blocks is live; Rex unable to answer keeps the marker with a warning. The
decision to write or remove the marker runs under the advisory lock
`$REX_TEAM_HOME/lead-<session id>.lock`, and a record of a readable version but of a
shape this plugin does not accept keeps the marker. A marker that cannot be removed
is a warning, never a failed `down`. Every warning goes to stderr. On a failure the launcher passes on only
the last stderr line, the error envelope, and on a success none, so a command that succeeds
carries its warnings in its JSON result as `warnings`; a command that fails after warning
loses them. A marker that outlives its round (a lead that never ran `down`) holds that
terminal once, at most, when the gate itself fails.

## Standup Question Round

`standup --ask` pastes a four-line question to each worker whose Rex state is `idle` or
`done` and asks every other worker nothing. The answer is a file under the task's
`reports/` directory named `standup-<role>-<nonce suffix>.md`, whose first line must be
`task-nonce: <nonce>` of that question. The command records no dispatch and no ledger
entry, so asking never counts toward fix rounds, transition coverage or a stall. It
opens an obligation only for a paste whose delivery cannot be confirmed
(`delivery_unconfirmed`) or a question that ends the worker's turn `blocked` or in
`error`, including a turn that delivered an answer first. Before each paste it holds the
task lock and re-reads the worker's live state, so a worker that started a turn since
the rows were built is not asked. The counts it returns are read after the obligations
are saved. All waits share the one `--timeout` budget, a finite number of seconds from 1
to 3600. A worker that is not asked, or whose answer is absent, carries
no nonce line or has none of the four labels, is answered from the record alone.

## Retrospective Cadence

`status` and `standup` report `retro`: `{due, reason, last_at}`. A retrospective is due
when any worker has an assignment and either no retrospective is saved or the latest
one (by `at`, not by id) is `RETRO_INTERVAL_SEC` old or older. A team with no
assignment is not due: its first assignment sets the baseline. The value is computed
from the record and the lead's clock each time and stored nowhere; it is advice, and
no command refuses on it.

## Transition Coverage

`down` refuses with `retro_required`, and closes nothing, when a named worker has an
assignment and no intact retrospective was saved at or after that worker's latest
dispatch `sent_at`. Intact means the file exists, hashes to its record and carries a
`schema_version` this plugin reads. One retrospective covers every worker whose latest
assignment predates it. A worker with no assignment is exempt. Nothing is stored:
coverage is computed from `retros[].at` and `dispatches[-1].sent_at`, so the record
shape is unchanged.

## Stop Gate Reader

This gate applies only where the native Stop hook is active. ACR omits it.

`rexlead-stop` (`skills/rex-teamlead/rexlead/src/hook.rs`) reads every `$REX_TEAM_HOME/*.json` and never
writes, migrates or creates one. It accepts `schema_version` 7 up to the current one (`FIRST_VERSION` to
`SCHEMA_VERSION`; every bump since 7 is additive, which `rules/stateful-artifacts.md`
Cross-Pipeline Schema Bumps allows readers to dual-accept, and a record outlives
the plugin update until the owner next runs): an older record has no `lead_session` and is no usable prior
state, a newer one is the owner's to read (the gate warns to update coding-policy). From such a record it reads `lead_session`, each worker's last dispatch (`nonce`, `report`,
`sent_at`), `attention` (`resolved_at`, `opened_at`) and `stows` (`path`,
`sha256`, `at`). A stow counts only while its file still hashes to its
`sha256`. A record the gate cannot read holds a lead in a Rex terminal once, naming the
task, because it might be that lead's; so does a `$REX_TEAM_HOME` that exists but
cannot be listed (only a missing one holds no records), and a `rexlead-stop` that
reaches no verdict (a thread that cannot start or panics, or a verdict it cannot
write) exits non-zero, which the wrapper answers the same way. A stowed note must be
strictly newer than the assignment or obligation it covers.

## Worktree Reader

`hooks/stop-handoff-hygiene.sh` is a non-owner reader. It reads every `$REX_TEAM_HOME/*.json`
and never locks, migrates or writes one. A record needs exactly the current `schema_version`
(`LIVE_RECORD_SCHEMA` in the hook, 16, raised with `SCHEMA_VERSION`; an older or newer record is
no usable state), a non-empty `session`, an object `workers`, and a non-empty `block` and an
absolute `worktree` on every worker. It then asks the live Rex server whether each worker's
`block` is still in its `session` (`rex ls --json`, then `rex do ... list_blocks`, each under
`hooks/bounded-run.sh`): a live block keeps its worktree off the removal report, a block or
session Rex no longer shows protects nothing, and the record alone proves nothing. Any other
record, a symlink or non-regular `*.json` entry, an unlistable directory, or a Rex that cannot
answer in time makes live worktrees unknown: it warns and offers no worktree for removal. A record
whose text repeats a key, at any depth, or holds `NaN` or `Infinity` is such a record. It also
refuses a number literal past the float range (`1e1000`), which `jq` reads as `Infinity` and the
owner accepts, and a file holding more than one JSON value, which the owner refuses too.

## Session-Start Reader

`rexlead --session-start-status` (`skills/rex-teamlead/rexlead/src/session_status.rs`, run by
`hooks/rex-team-status.sh`; [Coding Policy ADR 0052](https://github.com/gamussa/coding-policy/blob/main/docs/adr/0052-rex-team-session-start-status-in-rust.md)) is a
non-owner reader. It reads every `$REX_TEAM_HOME/*.json` and never locks, migrates or writes
one. It reads the current `SCHEMA_VERSION` alone: an older record has no usable prior state,
and the reader names the `team status --task <task>` that migrates it; a newer one is skipped
with the instruction to update coding-policy. From a current record it uses `session` and, per
`workers.<role>`, `agent`, `block` and the last dispatch's `sent_at`; an empty `dispatches`
means no assignment. A task, role or agent outside `[a-z][a-z0-9-]{0,40}`, a record it cannot
parse, a record whose text repeats a key or holds `NaN` or `Infinity` (`ValueError`), and a symlink, non-regular file or record over 16 MiB are skipped with a warning. A
records directory that exists but cannot be listed is an unknown team state, never an empty
one. With no usable `rexlead` the hook reports the same unknown state whenever a `*.json`
entry may exist. `skills/rex-teamlead/rexlead/tests/status_reader.rs` reads a record the owner
writes.

## Stalls and Fix Rounds

`wait` reports a `stall` when the worker's status is `done` or `error`, no
report with the dispatch's nonce exists, and the wait ended before its budget
(a `timeout` is a worker still working, never a stall). `stall.kind`, by
precedence, comes from the worker's checkout against the dispatch's `head`:

| `kind` | Evidence | Meaning |
| --- | --- | --- |
| `partial_work` | a merge, cherry-pick, revert or rebase in progress, or staged, modified or untracked files (`dirty`, first five); `ahead` is `null` when git cannot compare the history | recoverable work, preserved as evidence |
| `committed` | a clean tree with `ahead` commits past `head`, `head` still an ancestor | finished work whose report did not arrive |
| `diverged` | a clean tree whose `HEAD` no longer descends from `head` (reset, rebase) | changed work; never retried as `no_work` |
| `no_work` | a clean tree and no commit past `head` | the dispatch produced nothing; retryable |
| `unknown_base` | the dispatch has no `head`, or git could not compare the checkout (then `reason` names the failure) | nothing is established |

The task spends the initial writer assignment once. Every later writer assignment counts,
including corrections and resends. `--fix` also counts a first dispatch. Read-only roles
never spend repairs. `status` and `standup` count active writers' marked dispatches plus
`prior_fixes`. A writer removed by `down` contributes its marked dispatches in the same
save that removes its seat. Earlier versions lost removed writers' history. Migration
keeps surviving marks and diagnoses and cannot reconstruct discarded assignments.
The owner sets `legacy_fixes` once when surviving repairs exceed two plus old grants.
It records only the excess. These tasks remain exhausted and can be diagnosed.
A later grant extends the allowance from that point.

`FIX_ALLOWANCE` starts at two. The second repair needs nonblank `--progress` or
`assign` returns `progress_missing`. Other assignments refuse the flag. At the limit
`assign` returns `fix_exhausted` for every writer. A refused paste rolls back its
dispatch. Uncertain delivery stays counted until confirmed and a resend counts again.
The lead stops at exhaustion unless the operator requests a diagnosis for that exhaustion.

## Diagnoses

`diagnose` records the judge's ruling (a repeated call returns the recorded one with `replayed: true`) on an exhausted loop, only when the
task's `fix_rounds` equal its allowance (`FIX_ALLOWANCE` plus any `legacy_fixes` and every recorded
`bound`). It binds the ruling to the candidate (`reviewed:`), to the
investigator report the judge cites (`assessment:`, which must be the current
delivered report of a `spec-investigator` role assigned after the developer's
latest attempt) and to the judge dispatch's `nonce`, so one report records once.

The ladder is `continue`, `restructure`, `stop`. A remedy never moves to an
earlier rung. The same rung repeats once, with a `progress:` line, and then is
spent. `stop` is terminal. Every writer `assign` answers `fix_stopped` and no later
diagnosis runs. A task takes at most `MAX_DIAGNOSES` diagnoses. `bound` is 1 to
`BOUND_CEILING`; a value outside it is refused, never clamped.

## Agent Usage

`suggest`, `status` and `board` read agent usage from the optional `openusage` CLI
(`skills/rex-teamlead/rexlead/src/usage.rs`; [Coding Policy ADR 0050](https://github.com/gamussa/coding-policy/blob/main/docs/adr/0050-rex-agent-usage-from-openusage.md)).
Usage is a live reading: no record, cache or file holds it, and the record schema is unchanged.

- Each command runs `openusage` at most once, with no argument, stdin closed, stderr discarded and the `WORKER_UNSET_ENV` variables removed (Worker Environment), bounded by `OPENUSAGE_TIMEOUT` and `OPENUSAGE_MAX_BYTES`
- The executable is `REX_TEAM_OPENUSAGE_BIN` when set, else `openusage`, resolved on `PATH`
- Nothing installs `openusage`
- Kinds: claude reads `claude`, codex `codex`, copilot `copilot`, grok `cursor` (Grok Build; the `grok` entry is ignored), agy `antigravity`; pi is `not_applicable`
- Counted windows: claude and codex `session`, `weekly`; grok `totalUsage`, `requests`; agy `geminiSession`, `geminiWeekly`; copilot `premiumCredits`, `orgCredits`
- Per-model windows are ignored: `suggest` takes no model
- A kind's accounts are the `providers` keys `<kind>` or `<kind>@<id>`
- The highest valid counted `utilization` over a kind's accounts counts
- A valid counted window is a resource object with a finite, non-negative `utilization`
- A counted window the provider omits is no evidence either way: an account with at least one valid counted window and the rest omitted is a complete reading
- A counted window that is present without a valid `utilization` makes the kind `unknown`, reason `malformed`
- A valid window of a fresh account at `LIMIT_UTILIZATION` or above makes the kind `known` at that window, whatever its other windows and accounts show
- Otherwise any account problem makes the kind `unknown`
- The usage object's `reason` names the cause
- `reason` values: `not_found` (no executable, or it cannot start), `timeout`, `exit` (non-zero exit, signal or read error), `malformed` (not UTF-8 JSON, no `providers` object, output past the cap, or a present counted window without a valid `utilization`), `unsupported_schema` (a `schema` other than `openusage.limits.v2`), `stale` (`stale` not `false`, or `expiresAt` past, naive or unreadable), `no_window` (no account for the kind, every counted window omitted, or a kind openusage does not cover)
- Several accounts with problems report the first `reason` in the order above
- A spawn or read error, or output past the cap, also adds a `warnings` entry to the command's result
- The other unknown cases add no warning
- Unknown usage is usable, ranked after known usage, and never counted as free
- Known usage ranks by raw `utilization`
- `used_percent` is for display only
- The usage object is `{state, used_percent, window, resets_at, reason}`
- `state` is `known`, `unknown` or `not_applicable`
- `used_percent` is the rounded whole percent
- `resets_at` is UTC ISO-8601 or null
- `window`, `used_percent` and `resets_at` are null unless `known`
- `reason` is null unless `unknown`
- `reason` is a fixed name, never openusage output
- No account id, `displayName`, `plan` or other openusage string is output, logged or stored

## Board

`board` (`skills/rex-teamlead/rexlead/src/board.rs`) is a non-owner reader of records. It reads every
regular `$REX_TEAM_HOME/*.json`, never through a symlink, never one larger than
`RECORD_MAX_BYTES`, and never a report, lock or memory file. It takes no lock, migrates
nothing, creates nothing, and keeps no cache: a missing home is an empty board. It reads
only the current `schema_version`, validated by the owner's validator, and derives stages from
that shape alone. A record of any older version has no usable prior state for the board: it
becomes `unknown` with `error` `state_older`, whose message names `team status --task <task>`,
which lets the owner migrate it. A newer record is `state_newer`. A malformed, unreadable or
vanished record, or a `schema_version` below 1, is `unknown` with its own `error`. No bad
record fails the board. A home that cannot be listed exits 1 `board_unreadable`.

A record's project is the main checkout of its `repo`: the first entry of
`git -C <repo> worktree list --porcelain -z`, resolved, so linked worktrees group under their
main checkout and separate clones stay apart. Git runs without the repository-selecting
variables (`GIT_REPOSITORY_VARIABLES` in `rexlead/src/board.rs`), so the caller's environment never
groups a record under another repository. A bad record whose JSON still names a `repo`
groups by it. A `repo` git cannot list (gone, bare, not a repository, `GIT_TIMEOUT_SEC`
exceeded) goes to the unresolved project, `repo: null`, named `Unknown project`, sorted last.
Columns come from the main checkout's `.rex-team/board.json`
(`skills/rex-teamlead/references/board-settings.md`).

Output, `schema_version` 1; every field is required, and null means unknown:

| Field | Type | Meaning |
| --- | --- | --- |
| `schema_version` | integer | `1` |
| `generated_at` | string | UTC ISO-8601 time of the snapshot |
| `projects[]` | array | Sorted by `repo`, the unresolved project last |
| `projects[].repo`, `.name` | string or null, string | Canonical main checkout and its base name |
| `projects[].settings` | object | `path` (null when unresolved), `status` (`default`, `loaded`, `invalid` or `unavailable`), `schema_version` (null unless a file named one), `error` (`{code, message}` or null) |
| `projects[].columns[]` | array | `{id, label, includes}` in configured order, then the system column `{id: "unknown", label: "Unknown", includes: ["unknown"]}` |
| `projects[].tasks[]` | array | One row per record, sorted by `task`, below |
| `usage` | object, optional for readers | Each agent kind's usage object (Agent Usage), keyed by kind in sorted order; read live from `openusage`, never from a record. This producer always writes it; a version-1 board without it, or without a kind, reads every missing kind as `unknown` |
| `markdown` | string | Plain fixed-width text of the same rows, then one usage line per kind, no line wider than `--width` cells; presentation only, never parsed |

Valid rows may also carry `round` version 1. Ignore absent or unknown extensions.
The snapshot lists seated `workers` (role, agent, model, effort, branch, assignments),
`repairs` used, `allowance`, unresolved `attention` kinds and up to 16 newest check and
verdict entries in `history` (role, candidate, verdict, at), newest first.
The optional task field `board_evidence` version 1 supplies `candidate`, `branch`,
`checks` (the first 64 runs in execution order, tool label, verdict and seconds)
and `observations` (up to 16 newest labels, newest first, defined in
`skills/rex-teamlead/references/board.md`). Each recorded check replaces this
display data under the task lock. Teardown preserves it. No stage or gate reads it.

Task row: `task` (the file name's stem), `title` (the record's `title`, a string or null), `record_schema_version`, `session`, `stage`
(`develop`, `check`, `review`, `test`, `gate`, `needs-human` or `unknown`), `column`, `stage_at`
(the evidence's time), `reason` (a generated sentence), `open_attention`, `check` (the writer's
recorded verdict), `check_candidate`, `review` and `test` (the latest ledger verdict, by ledger
position, from a `review`/`review-<n>` or `test`/`test-<n>` role on `check_candidate`), and `error`
(`{code, message}` for a record the board cannot use, else null). A row with an `error` carries
no `session`, counts or verdicts, and its `title` is null. The board's own `schema_version` stays `1`. A record with a duplicate JSON key is unusable, and
the owner's own reader refuses it with `state_corrupt` and writes nothing.

Stage, from the record alone, never from Rex, a report or a guess, first match wins:

1. Unusable record: `unknown`.
2. Any open obligation: `needs-human`, at the latest open `opened_at`.
3. No workers (a closed round keeps only ledger, attention and retros): `unknown`.
4. With one writer, a passing check since its last assignment, review approval and tester pass on that candidate, check the latest architect and design verdicts on the same candidate in that order. A change request shows `review` with role and verdict time. A seated family without a verdict shows `review` at check time.
5. With all those approvals and a latest writer assignment no newer than any of the evidence, show `gate` at the newest evidence time. A ledger `at` is the first time of
   a run of identical entries, so a repeated verdict after a newer assignment keeps the earlier
   time and shows an earlier stage, never a false `gate`.
6. Otherwise the newest observation: a writer's latest assignment is `develop`, its `check` at or
   after that assignment is `check`, a `review`/`review-<n>` assignment is `review`, a
   `test`/`test-<n>` assignment is `test`, and any other role's assignment is `unknown` (an
   adviser's mode is not recorded). Different stages at the same newest time, or no assignment
   at all, are `unknown`.

A stage is the last recorded activity, never proof that an agent is working now.
Usage is the one live reading on the board: a failing `openusage` makes it `unknown`, never fails the board.
