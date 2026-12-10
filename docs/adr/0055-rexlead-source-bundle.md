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

The plugin carries `skills/rex-teamlead/rexlead-source.txt`, a plain-text bundle of the crate's build inputs: `Cargo.toml`, `Cargo.lock` and `src/`.

| Part | Rule |
| --- | --- |
| Format | Line 1 `rexlead-source 1`; one `file <sha256> <bytes> <path>` line per file; a `data` line; then each file's bytes in index order |
| Writer | `scripts/bundle-rexlead.sh`, from the crate; `--check` fails on a stale bundle |
| Drift gate | `scripts/tests/test_bundle_rexlead.sh` runs `--check` on this repository in CI |
| Reader | `build-rexlead.sh` uses `rexlead/` when it is there, else the bundle |
| Verification | Every unpacked file matches its index digest; paths are limited to the build inputs; the bundle holds no byte the index does not account for |
| Cache key | The bundle's digest and `BUILD_RECIPE` when the bundle is the source |
| By hand | `build-rexlead.sh --unpack <dir>` writes the verified source without building |

The crate stays in the repository as the source of record. The bundle is a generated file committed beside it (`rules/file-hygiene.md` platform-required compiled artifacts): the registry is the platform that cannot carry the source form.

## Consequences

- A registry install can build the team lead; a clone builds as before.
- A crate change that omits `bash scripts/bundle-rexlead.sh` fails CI.
- The package grows by the size of the crate's source, once more.
- A damaged or truncated bundle is refused before cargo runs.
- Whether the registry keeps a `.txt` file under `skills/` is confirmed only by a registry install of the published version; `hooks/session-start-hooks.txt` is the precedent.
- If Tessl later serves every file type, the bundle and this ADR can be retired by a superseding ADR.
