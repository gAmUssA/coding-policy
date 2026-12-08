# rexlead in Rust

## Status

accepted

## Date

2026-12-07

## Context

Issue #184: the Rex team lead (`skills/rex-teamlead/rexlead`, about 3,000 lines of Python
run through `uv`) is to be rewritten in Rust. The operator decided on 2026-12-07: rewrite
in Rust; support macOS installs only for now; ship Rust source in the plugin and build it
with cargo on first use; commit no compiled file; keep the Python tests as the behavior
specification rather than a test harness shared by both implementations; give Rust native
tests. Options considered for distribution were a committed binary, a binary attached to a
release, and a source build on first use; for parsing, `clap` against a parser written to
argparse's rules; for the cache, a lock-guarded shared build against isolated builds.

## Decision

One Cargo package, `skills/rex-teamlead/rexlead-rs`, holds a library and the `rexlead`
binary, with `Cargo.lock` committed and the toolchain pinned in `rust-toolchain.toml`.
It ports the Python command line first: every subcommand and option parses as Python 3.13's
argparse parses them, usage errors answer the same `{"error": …}` envelope with exit 2, and
every command answers `not_ported` until a later slice ports it. Numbers accept what
Python 3.13's `int` and `float` accept: Unicode 15.1 decimal digits and whitespace, PEP 515
underscores and at most 4,300 integer digits. The one bounded contract: an integer beyond
`i64` keeps only its sign, which every option's range check refuses. Slices add a crate only
when they use it, each with its version and the standard-library alternative rejected; the
first slice uses none.

`skills/rex-teamlead/build-rexlead.sh` builds the binary on first use into
`~/Library/Caches/coding-policy/rexlead/<arch>-<key>/`, keyed by the hash of the manifest,
lock file and sources. Cargo runs `--locked` from the cache under a cleared environment,
so the calling project's cargo and rustup settings never apply; config on the cache's own
ancestor path, `~/.cargo/config.toml` among it, still does.
Concurrent first runs build in isolation and publish by atomic rename, and the binary is
the only ready marker. Every cache directory and the binary must be the user's own, no
symlink, and writable by nobody else, or the bootstrap refuses. Cargo's output is discarded,
never written to the cache or the error: a failed step names the command that shows it when
run by hand. Only macOS on Apple Silicon is supported.

`scripts/rexlead-coverage.tsv` maps every Python test to its Rust test, `pending`, or
`dropped` with a reason, and `scripts/check-rexlead-coverage.py` keeps it complete.
Python stays the only live implementation until a cutover slice selects the Rust binary
in `rex-team.sh`. The pull request checks on macOS Apple Silicon (`tests.yml` `rust-macos`)
are the Rust gate for now; the publish job runs no Rust check. Binding publication to the
Rust-validated source is tracked in [#191](https://github.com/gAmUssA/coding-policy/issues/191)
and is due before the cutover slice.

## Consequences

Consumers need cargo 1.100 or later and, for the first build, the network when the lock
names crates; a warm cache needs neither. Nothing compiled enters git or the published
plugin (`target/` is in `.gitignore` and `.tesslignore`). The bootstrap is proven only by
the PR's macOS arm64 job, which runs the cargo checks directly. The Darwin branches of
`scripts/run-tests.sh` and `scripts/run-diagnostics.sh` are proven by their own suites
under a fake `uname`; no CI job runs either script against the real crate on macOS. Linux
jobs skip the Cargo packages with a note. A merge that lands between a PR's checks and the
publish run is published without a Rust check of the merged tree until #191 lands. Intel Macs
and other systems need their own build evidence before they are supported. Old cache entries are not pruned yet.
`hooks/stop-handoff-hygiene.sh` does not run the Rust checks on the changed set; #187
tracks adding them without the Stop hook building rexlead. Each later slice ports commands
with their Python tests moved from `pending` to a Rust test.
