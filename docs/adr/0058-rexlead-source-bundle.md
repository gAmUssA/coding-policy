# Rexlead Source Bundle

## Status

accepted

## Date

2026-12-10

## Context

ADR 0047 moved the Rex team lead to a Rust crate under `skills/rex-teamlead/rexlead`, built on first use by `build-rexlead.sh` from the installed plugin's own source.

A consumer check on 2026-12-10 (NapTimer, `gamussa/coding-policy@2.8.0` from the registry, then a scratch project) showed the crate never arrives:

- `tessl plugin publish --dry-run -v` lists every `.rs` file, `Cargo.toml` and `Cargo.lock` in the archive it would upload.
- `tessl install <local path>` of the same tree installs all of them.
- `tessl install gamussa/coding-policy@2.8.0` installs none of them. The installed file types are `json`, `md`, `py`, `sh` and `txt`; `.rs`, `.toml`, `.lock`, `.gitignore`, `.gitattributes` and `.tesslignore` are absent.

The registry serves a package without those file types. Every `rex-team.sh` command in a registry install fails with `setup_error` ("the Rust source is missing"), and `tessl install` reports the plugin up to date. The team lead has worked only from a clone.

Options considered:

- Fetch the crate from GitHub at build time. Adds a network trust decision and a tag-to-version binding to every first build.
- Ship prebuilt binaries as a release asset. Reverses ADR 0047's build-from-source decision and needs signing.
- Rename each source file to an allowed extension. Thirty-eight renames, restored at build time, and the tree no longer builds in place.
- Carry the crate as one plain-text file of an allowed type, unpacked and verified before the build.

## Decision

The published plugin carries `skills/rex-teamlead/rexlead-source.txt`, a plain-text bundle of the crate's build inputs: `Cargo.toml`, `Cargo.lock` and `src/`. The publish workflow writes it into the checkout just before `tessl plugin publish`. It is never committed.

| Part | Rule |
| --- | --- |
| Format | Line 1 `rexlead-source 1`; one `file <sha256> <bytes> <path>` line per file; a `data` line; then each file's bytes in index order |
| Writer | `scripts/bundle-rexlead.sh`, from the crate |
| When | `scripts/publish-plugin.sh`, the one entry point `.github/workflows/publish.yml` publishes through: it writes the bundle, then runs `tessl plugin publish`, and never publishes when the bundle was not written; a `workflow_dispatch` runs it with `--dry-run` |
| Git | Untracked and not ignored. `tessl plugin publish` packs an untracked file and skips a git-ignored one, tracked or not (checked with `--dry-run -v` on 2026-12-10) |
| Reader | `build-rexlead.sh` uses `rexlead/` when it is there, else the bundle |
| Verification | Every unpacked file matches its index digest; paths are limited to the build inputs; the bundle holds no byte the index does not account for |
| Cache key | The bundle's digest and `BUILD_RECIPE` when the bundle is the source |
| By hand | `build-rexlead.sh --unpack <dir>` writes the verified source without building |

The crate stays the only source in the repository. Committing the bundle was considered and rejected: it is a generated file, and `rules/file-hygiene.md` Generated Files allows a committed one only for compiled output a platform reads directly.

## Consequences

- A registry install can build the team lead; a clone builds as before.
- The bundle cannot drift from the crate: it is written from the published commit's own tree.
- A developer who runs the writer by hand gets an untracked file; adding its path to `.gitignore` would silently drop it from every later publish.
- The package grows by the size of the crate's source, once more.
- A damaged or truncated bundle is refused before cargo runs.
- The bundle writer refuses a source path the reader would refuse, so a file name outside letters, digits, `_`, `.`, `-` and `/` fails the publish instead of every later install.
- `rust-toolchain.toml` is not bundled: a consumer build never read it (`skills/rex-teamlead/build-rexlead.sh` header), from a clone or from the bundle.
- Whether the registry keeps a `.txt` file under `skills/` is confirmed only by a registry install of the published version; `hooks/session-start-hooks.txt` is the precedent.
- If Tessl later serves every file type, the bundle step and this ADR can be retired by a superseding ADR.
