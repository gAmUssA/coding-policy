#!/usr/bin/env bash
# Outcome-based tests for stop-handoff-hygiene.sh.
#
# The hook shells out to real git, so tests build real local repos (a bare
# "origin" plus working clones) and drive git offline — no network, fully
# deterministic. Diagnostics scenarios stub shellcheck/pyright on PATH so the
# changed-set gate is exercised without depending on the real engines.
#
# Each scenario builds its OWN origin so scenarios share no mutable state and run
# in any order (rules/testing-standards.md Independence). The harness drops
# `set -e` to aggregate results, so every fixture-setup command is checked
# explicitly and aborts with a fatal diagnostic (rules/error-handling.md
# aggregate-reporting carve-out).
#
# Covers:
#   1. Loop guard      -> stop_hook_active:true allows even with leftovers.
#   2. Clean repo      -> allow (no stdout), exit 0.
#   3. Gone branch     -> block; reason names the branch + `git branch -d`.
#   4. Orphaned wt     -> block; reason names the worktree + `git worktree remove`,
#                         and does NOT also list it as a leftover branch.
#   5. Dirty tree only -> allow (report-only, not a block).
#   6. Diag finding    -> block; changed uncommitted .sh with a failing engine.
#   6b. Info-only      -> allow; a shellcheck run with only info/style notes is
#                         reported on stderr, never blocked.
#   6c. Mixed           -> block on the warning; the note is still reported.
#   6d. Real SC2012     -> the real engine's info finding is allowed and reported.
#   7. Diag clean      -> changed uncommitted .sh, engines clean -> no diag block.
#   8. No jq           -> fail-open allow, exit 0.
#   9. Not a repo      -> allow, exit 0.
#  10. Engine absent   -> block with install guidance (changed .sh, no shellcheck).
#  12. Rust            -> a changed .rs file runs cargo fmt --check and clippy per crate:
#                         clean allow, fmt or clippy finding blocks, a deadline allows with a note,
#                         no manifest warns, no cargo blocks with install guidance.
#
# Run: bash hooks/tests/test_stop_handoff_hygiene.sh
set -uo pipefail

# The runner's per-suite token binds this suite's summary line to this
# suite (scripts/run-tests.sh header). Unset it so a harness run from
# here prints an empty token and never stands in for this one.
SUMMARY_TOKEN="${TEST_SUMMARY_TOKEN:-}"
unset TEST_SUMMARY_TOKEN
# A Rex team worker runs this suite with the worker marker set; every case
# that needs the marker sets it explicitly.
unset REX_TEAM_TASK REX_TEAM_ROLE

HOOK="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)/stop-handoff-hygiene.sh"

die() { echo "fatal: $*" >&2; exit 2; }
cleanup() { [[ -n "${TMP:-}" ]] && ! rm -rf "$TMP" && echo "warn: could not remove $TMP" >&2; return 0; }
g() { git "$@"; }

# mk_origin <prefix>: sets globals BARE, SEED (fresh, independent origin with c1).
mk_origin() {
  local prefix="$1"
  BARE="$TMP/${prefix}.git"; SEED="$TMP/${prefix}-seed"
  g init -q --bare -b main "$BARE"                || die "mk_origin: init bare failed"
  g clone -q "$BARE" "$SEED" 2>/dev/null          || die "mk_origin: clone seed failed"
  g -C "$SEED" symbolic-ref HEAD refs/heads/main  || die "mk_origin: symbolic-ref failed"
  printf 'c1\n' > "$SEED/f"                        || die "mk_origin: write f failed"
  g -C "$SEED" add f                              || die "mk_origin: add failed"
  g -C "$SEED" commit -q -m c1                    || die "mk_origin: commit failed"
  g -C "$SEED" push -q origin main                || die "mk_origin: push failed"
}

clone_from() { g clone -q "$1" "$2" || die "clone_from: $1 -> $2 failed"; }

# Make a branch whose upstream is gone: push it, delete it on origin, prune.
# Run from the given worktree dir. <dir> <branch>
make_gone_branch() {
  local dir="$1" br="$2"
  g -C "$dir" push -q -u origin "$br"     || die "make_gone_branch: push $br failed"
  g -C "$dir" push -q origin --delete "$br" || die "make_gone_branch: delete $br failed"
  g -C "$dir" fetch -q --prune            || die "make_gone_branch: prune failed"
}

mk_stub_bin() { # <dir> <sc_rc> <py_rc>
  mkdir -p "$1" || die "mk_stub_bin: mkdir $1 failed"
  # The shellcheck stub speaks gcc format: a warning line when it is told to
  # fail, since the hook splits findings by level and a bare exit 1 reports nothing.
  printf '#!/usr/bin/env bash\n[[ %s -eq 0 ]] || echo "stub.sh:1:1: warning: stub finding [SC0000]"\nexit %s\n' "$2" "$2" > "$1/shellcheck" || die "stub shellcheck failed"
  printf '#!/usr/bin/env bash\nexit %s\n' "$3" > "$1/pyright"    || die "stub pyright failed"
  chmod +x "$1/shellcheck" "$1/pyright" || die "chmod stubs failed"
}

mk_pyright_probe() { # <path>
  cat > "$1" <<'PROBE' || die "could not write Pyright environment probe"
#!/usr/bin/env bash
set -euo pipefail
printf '%s\n' "$0" "$@" > "${PYRIGHT_PROBE_LOG:?}"
if [[ -n "${PYRIGHT_REQUIRED_INTERPRETER:-}" ]]; then
  if [[ "${1:-}" != --pythonpath || "${2:-}" != "$PYRIGHT_REQUIRED_INTERPRETER" ]]; then
    echo 'reportMissingImports: interpreter does not expose the project dependency'
    exit 1
  fi
  shift 2
elif [[ "${1:-}" == --pythonpath ]]; then
  echo 'unexpected override of default/config interpreter'
  exit 1
fi
if [[ $# != 1 || "$1" != 'changed file.py' || ! -f "$1" ]]; then
  echo 'changed Python file was not resolved from the repository root'
  exit 1
fi
if [[ -n "${PYRIGHT_PROBE_FINDING:-}" ]]; then
  printf '%s\n' "$PYRIGHT_PROBE_FINDING"
  exit 1
fi
PROBE
  chmod +x "$1" || die "could not enable Pyright environment probe"
}

mk_python_probe() { # <path>
  mkdir -p "${1%/*}" || die "could not create environment directory"
  printf '#!/bin/sh\nexit 0\n' > "$1" || die "could not write interpreter fixture"
  chmod +x "$1" || die "could not enable interpreter fixture"
}

# run_hook <repo> <stop-json> [path] -> OUT, RC
run_hook() {
  local repo="$1" json="$2" pathspec="${3:-$PATH}"
  OUT="$(cd "$repo" && printf '%s' "$json" | PATH="$pathspec" bash "$HOOK" 2>/dev/null)"
  RC=$?
}

# mk_fake_rex <dir> <session> <live-block|none>: a `rex` on PATH that lists one session and its blocks.
# It stands in for the Rex server, the process boundary the hook asks whether a worker is live.
mk_fake_rex() {
  local dir="$1" session="$2" live="$3"
  mkdir -p "$dir" || die "mk_fake_rex: mkdir failed"
  cat > "$dir/rex" <<FAKE || die "mk_fake_rex: write failed"
#!/usr/bin/env bash
set -euo pipefail
cat >/dev/null
case "\$*" in
  "ls --json") printf '{"sessions":[{"session_id":"${session}"}]}\n' ;;
  "do -s ${session} -e return rex.session.list_blocks{}") if [[ "${live}" == none ]]; then printf '{"blocks":[]}\n'; else printf '{"blocks":[{"block_id":"${live}"}]}\n'; fi ;;
  *) exit 2 ;;
esac
FAKE
  chmod +x "$dir/rex" || die "mk_fake_rex: chmod failed"
}

FAIL=0; PASS=0
# rs_case <name> <cargo-body> [budget] [layout]: a fresh origin with an untracked crate/src/lib.rs, a fake `cargo` on PATH
# whose body is <cargo-body> (it logs each call to $TMP/<name>.log first), and the hook run over it.
# layout "nomanifest" leaves the Cargo.toml out. Sets OUT, RC and ERRFILE.
rs_case() {
  local name="$1" body="$2" budget="${3:-15}" layout="${4:-crate}" repo bin
  mk_origin "o-${name}"; repo="$TMP/${name}"; clone_from "$BARE" "$repo"
  mkdir -p "$repo/crate/src" || die "${name} crate dir failed"
  printf 'pub fn f() {}\n' > "$repo/crate/src/lib.rs" || die "${name} lib.rs failed"
  printf 'pub fn g() {}\n' > "$repo/crate/src/other.rs" || die "${name} other.rs failed"
  [[ "$layout" == nomanifest ]] || printf '[package]\nname = "c"\n' > "$repo/crate/Cargo.toml" || die "${name} Cargo.toml failed"
  bin="$TMP/${name}-bin"; mkdir -p "$bin" || die "${name} bin failed"
  cat > "$bin/cargo" <<FAKE || die "${name} fake cargo failed"
#!/usr/bin/env bash
set -euo pipefail
printf '%s: %s\n' "\${PWD##*/}" "\$*" >> "$TMP/${name}.log"
${body}
FAKE
  chmod +x "$bin/cargo" || die "${name} fake cargo chmod failed"
  ERRFILE="$TMP/${name}.err"
  OUT="$(cd "$repo" && printf '%s' '{"stop_hook_active":false}' | STOP_HYGIENE_RUST="${RS_OPTIN-1}" STOP_HYGIENE_RUST_BUDGET_SEC="$budget" PATH="$bin:$PATH" bash "$HOOK" 2>"$ERRFILE")"; RC=$?
}

# write_fixed_rex <dir> <ls-json> <do-json>: a `rex` that answers `ls` and `do` with fixed text.
write_fixed_rex() {
  local dir="$1" ls_json="$2" do_json="$3"
  cat > "$dir/rex" <<FAKE || die "write_fixed_rex: write failed"
#!/usr/bin/env bash
set -euo pipefail
cat >/dev/null
case "\$1" in
  ls) printf '%s' '${ls_json}' ;;
  *) printf '%s' '${do_json}' ;;
esac
FAKE
}

# live_case <name> <record> <rex> [budget]: a fresh origin, clone, worktrees ($name-wt-dev, $name-wt-test, spent),
# Rex home and fake rex per scenario. <record> is "ok", "forgotten", "ok-via-symlink", "ok-unenterable",
# "symlinked-record", "unlistable-dir", "dup-session", "dup-workers", "nan", "inf", "ok-strict" or "raw:<json>". Sets RC, OUT and ERRFILE.
live_case() {
  local name="$1" record="$2" rexkind="$3" budget="${4:-5}" n repo rexbin home dev test wtdev wttest
  n=$((LIVE_N+1)); LIVE_N=$n
  local id="${name}-${n}"
  LIVE_ID="$id"
  mk_origin "o-${id}"; repo="$TMP/${id}"; clone_from "$BARE" "$repo"
  dev="$TMP/${id}-wt-dev"; test="$TMP/${id}-wt-test"
  g -C "$repo" worktree add -q "$dev" -b "team/${id}-dev" || die "${id} dev add failed"
  g -C "$repo" worktree add -q "$test" -b "team/${id}-test" || die "${id} test add failed"
  g -C "$repo" worktree add -q "$TMP/${id}-spent" -b "review/${id}-spent" || die "${id} spent add failed"
  home="$TMP/${id}-home"; mkdir -p "$home" || die "${id} home failed"
  wtdev="$dev"; wttest="$test"
  [[ "$record" != ok-via-symlink ]] || { ln -s "$TMP" "$TMP/${id}-link" || die "${id} link failed"; wtdev="$TMP/${id}-link/${id}-wt-dev"; wttest="$TMP/${id}-link/${id}-wt-test"; }
  case "$record" in
    forgotten) printf '{"schema_version":16,"task":"live","session":"session:s1","workers":{}}\n' > "$home/live.json" || die "${id} record failed" ;;
    raw:*) printf '%s\n' "${record#raw:}" > "$home/live.json" || die "${id} raw record failed" ;;
    symlinked-record|unlistable-dir) printf '{"schema_version":16,"task":"real","session":"session:s1","workers":{}}\n' > "$TMP/${id}-real.json" || die "${id} real record failed"
      [[ "$record" != symlinked-record ]] || ln -s "$TMP/${id}-real.json" "$home/linked.json" || die "${id} record link failed" ;;
    dup-session|dup-workers|nan|inf|ok-strict)
      local lead="" tail=""
      case "$record" in
        dup-session) lead='"session":"session:gone",' ;;
        dup-workers) tail=',"workers":{}' ;;
        nan) lead='"x":NaN,' ;;
        inf) lead='"x":[1,-Infinity],' ;;
        ok-strict) lead='"x":1.5,"y":[{"a":1},{"a":2}],"z":{},' ;;
      esac
      printf '{"schema_version":16,"task":"live",%s"session":"session:s1","workers":{"dev":{"worktree":"%s","block":"block:b1"},"test":{"worktree":"%s","block":"block:b1"}}%s}\n' "$lead" "$wtdev" "$wttest" "$tail" > "$home/live.json" || die "${id} record failed" ;;
    *) printf '{"schema_version":16,"task":"live","session":"session:s1","workers":{"dev":{"worktree":"%s","block":"block:b1"},"test":{"worktree":"%s","block":"block:b1"}}}\n' "$wtdev" "$wttest" > "$home/live.json" || die "${id} record failed" ;;
  esac
  [[ "$record" != ok-home-link ]] || { mv "$home" "${home}-real" || die "${id} home move failed"; ln -s "${home}-real" "$home" || die "${id} home link failed"; }
  [[ "$record" != ok-unenterable ]] || chmod 000 "$dev" || die "${id} chmod worktree failed"
  [[ "$record" != unlistable-dir ]] || chmod 000 "$home" || die "${id} chmod home failed"
  rexbin="$TMP/${id}-rexbin"; mkdir -p "$rexbin" || die "${id} rexbin failed"
  case "$rexkind" in
    rex_live) mk_fake_rex "$rexbin" "session:s1" "block:b1" ;;
    rex_gone) mk_fake_rex "$rexbin" "session:s1" "none" ;;
    rex_badsessions) write_fixed_rex "$rexbin" '{"sessions":["session:s1"]}' '{"blocks":[]}' ;;
    rex_badblocks) write_fixed_rex "$rexbin" '{"sessions":[{"session_id":"session:s1"}]}' '{"blocks":["block:b1"]}' ;;
    rex_hang) printf '#!/usr/bin/env bash\nset -euo pipefail\nsleep 30\n' > "$rexbin/rex" || die "${id} hang rex failed" ;;
    rex_absent) : ;;
  esac
  [[ "$rexkind" == rex_absent ]] || chmod +x "$rexbin/rex" || die "${id} rex chmod failed"
  ERRFILE="$TMP/${id}.err"
  local path="$rexbin:$PATH"
  if [[ "$rexkind" == rex_absent ]]; then
    path="$rexbin"
    for tool in git jq bash find cat dirname env mktemp rm sed grep awk sort head tail tr wc cut uniq ls; do
      p="$(command -v "$tool" 2>/dev/null)" || die "${id} needs ${tool} on PATH"
      ln -sf "$p" "$rexbin/$tool" || die "${id} could not link ${tool}"
    done
  fi
  OUT="$(cd "$repo" && printf '%s' '{"stop_hook_active":false}' | REX_TEAM_HOME="$home" STOP_HYGIENE_REX_BUDGET_SEC="$budget" PATH="$path" bash "$HOOK" 2>"$ERRFILE")"; RC=$?
  [[ "$record" != ok-unenterable ]] || chmod 755 "$dev" || die "${id} chmod worktree restore failed"
  [[ "$record" != unlistable-dir ]] || chmod 755 "$home" || die "${id} chmod home restore failed"
}
no_removal() { ! grep -q "Orphaned worktrees" <<<"$OUT"; }
err_has() { grep -q "$1" "$ERRFILE"; }
LIVE_N=0; LIVE_ID=""

pass() { PASS=$((PASS+1)); }
fail() { FAIL=$((FAIL+1)); echo "  ✗ FAIL: $1" >&2; }
reason_has() { printf '%s' "$OUT" | jq -e --arg re "$1" '.reason | test($re)' >/dev/null 2>&1; }

main() {
  command -v jq  >/dev/null 2>&1 || die "jq required for these tests"
  command -v git >/dev/null 2>&1 || die "git required for these tests"
  [[ -f "$HOOK" && -r "$HOOK" ]] || die "hook not found/readable at $HOOK"

  TMP="$(mktemp -d -t stop-hygiene-test.XXXXXX)" || die "mktemp failed"
  trap cleanup EXIT
  TMP="$(cd "$TMP" && pwd -P)" || die "could not resolve fixture root"
  # No scenario reads the machine's own Rex team records.
  export REX_TEAM_HOME="$TMP/rex-home"
  mkdir -p "$REX_TEAM_HOME" || die "could not create the Rex home fixture"
  export HOME="$TMP/home"; mkdir -p "$HOME" || die "could not create isolated HOME"
  export GIT_CONFIG_NOSYSTEM=1
  export GIT_AUTHOR_NAME=t GIT_AUTHOR_EMAIL=t@t GIT_COMMITTER_NAME=t GIT_COMMITTER_EMAIL=t@t

  FAIL=0; PASS=0

  # 1. loop guard: active:true allows even with a gone branch present.
  mk_origin o1; clone_from "$BARE" "$TMP/r1"
  g -C "$TMP/r1" switch -qc feat/foo || die "r1 branch failed"
  make_gone_branch "$TMP/r1" feat/foo
  g -C "$TMP/r1" switch -q main || die "r1 switch main failed"
  run_hook "$TMP/r1" '{"stop_hook_active":true}'
  if [[ $RC -eq 0 && -z "$OUT" ]]; then pass; else fail "loop guard: expected allow/silence, got RC=$RC OUT=$OUT"; fi

  # 2. clean repo -> allow.
  mk_origin o2; clone_from "$BARE" "$TMP/r2"
  run_hook "$TMP/r2" '{"stop_hook_active":false}'
  if [[ $RC -eq 0 && -z "$OUT" ]]; then pass; else fail "clean: expected allow/silence, got RC=$RC OUT=$OUT"; fi

  # 3. gone branch -> block naming the branch + delete command.
  mk_origin o3; clone_from "$BARE" "$TMP/r3"
  g -C "$TMP/r3" switch -qc feat/bar || die "r3 branch failed"
  make_gone_branch "$TMP/r3" feat/bar
  g -C "$TMP/r3" switch -q main || die "r3 switch main failed"
  run_hook "$TMP/r3" '{"stop_hook_active":false}'
  if [[ $RC -eq 0 ]] && reason_has "feat/bar" && reason_has "git branch -d" \
     && [[ "$(printf '%s' "$OUT" | jq -r '.decision')" == "block" ]]; then
    pass; else fail "gone branch: expected block naming feat/bar, got RC=$RC OUT=$OUT"; fi

  # 4. orphaned worktree -> block naming the worktree, not as a leftover branch.
  mk_origin o4; clone_from "$BARE" "$TMP/r4"
  g -C "$TMP/r4" worktree add -q "$TMP/r4-wt" -b feat/wt || die "r4 worktree add failed"
  make_gone_branch "$TMP/r4-wt" feat/wt
  g -C "$TMP/r4" fetch -q --prune || die "r4 prune failed"
  run_hook "$TMP/r4" '{"stop_hook_active":false}'
  if [[ $RC -eq 0 ]] && reason_has "Orphaned worktrees" && reason_has "worktree remove" \
     && ! reason_has "Leftover local branches"; then
    pass; else fail "orphaned worktree: expected worktree block only, got RC=$RC OUT=$OUT"; fi

  # A clean, merged worktree needs cleanup even if its branch was never pushed.
  mk_origin o4a; clone_from "$BARE" "$TMP/r4a"
  g -C "$TMP/r4a" worktree add -q "$TMP/r4a-review" -b review/never-pushed || die "r4a worktree add failed"
  run_hook "$TMP/r4a" '{"stop_hook_active":false}'
  if [[ $RC -eq 0 ]] && reason_has "Orphaned worktrees" && reason_has "r4a-review"; then
    pass; else fail "never-pushed worktree: expected an orphaned report, got RC=$RC OUT=$OUT"; fi

  # 4c. A worktree a Rex worker record lists is protected only while Rex still shows the worker.
  # Each case builds its own origin, clone, worktrees, Rex home and fake rex, so order never matters.
  live_case live-ok  "ok"    rex_live
  if [[ $RC -eq 0 ]] && reason_has "spent" && ! reason_has "${LIVE_ID}-wt-dev" && ! reason_has "${LIVE_ID}-wt-test"; then
    pass; else fail "live worker worktrees: expected only the spent one reported, got RC=$RC OUT=$OUT"; fi

  live_case live-gone "ok"   rex_gone
  if [[ $RC -eq 0 ]] && reason_has "${LIVE_ID}-wt-dev" && reason_has "spent"; then
    pass; else fail "stale record: expected both worktrees reported, got RC=$RC OUT=$OUT"; fi

  live_case live-badsess "ok" rex_badsessions
  if [[ $RC -eq 0 ]] && no_removal && err_has "could not confirm with Rex"; then
    pass; else fail "malformed rex sessions: expected no removal offered, got RC=$RC OUT=$OUT"; fi

  live_case live-badblk "ok" rex_badblocks
  if [[ $RC -eq 0 ]] && no_removal && err_has "could not confirm with Rex"; then
    pass; else fail "malformed rex blocks: expected no removal offered, got RC=$RC OUT=$OUT"; fi

  live_case live-hang "ok"   rex_hang 1
  if [[ $RC -eq 0 ]] && no_removal && err_has "could not confirm with Rex"; then
    pass; else fail "hanging rex: expected no removal offered after the deadline, got RC=$RC OUT=$OUT"; fi

  live_case live-norex "ok"  rex_absent
  if [[ $RC -eq 0 ]] && no_removal && err_has "could not confirm with Rex"; then
    pass; else fail "rex unavailable: expected no removal offered and a warning, got RC=$RC OUT=$OUT"; fi

  live_case live-forgot "forgotten" rex_live
  if [[ $RC -eq 0 ]] && reason_has "${LIVE_ID}-wt-dev" && reason_has "spent"; then
    pass; else fail "forgotten worker worktree: expected both reported, got RC=$RC OUT=$OUT"; fi

  live_case live-link "ok-via-symlink" rex_live
  if [[ $RC -eq 0 ]] && reason_has "spent" && ! reason_has "${LIVE_ID}-wt-dev"; then
    pass; else fail "symlinked record path: expected the live worktree kept, got RC=$RC OUT=$OUT"; fi

  live_case live-homelink "ok-home-link" rex_live
  if [[ $RC -eq 0 ]] && reason_has "spent" && ! reason_has "${LIVE_ID}-wt-dev"; then
    pass; else fail "symlinked records home: expected the live worktree kept, got RC=$RC OUT=$OUT"; fi

  live_case live-nocd "ok-unenterable" rex_live
  if [[ $RC -eq 0 ]] && no_removal && err_has "could not enter the recorded worktree ${TMP}/${LIVE_ID}-wt-dev"; then
    pass; else fail "unsearchable recorded worktree: expected a warning and no removal, got RC=$RC OUT=$OUT"; fi

  for sv in '"schema_version":17,' '"schema_version":15,' '"schema_version":14,' '"schema_version":12,' '"schema_version":0,' ''; do
    live_case "live-sv" "raw:{${sv}\"task\":\"live\",\"workers\":{}}" rex_live
    if [[ $RC -eq 0 ]] && no_removal && err_has "not schema_version 16"; then
      pass; else fail "schema '${sv}': expected no removal offered and a warning, got RC=$RC OUT=$OUT"; fi
  done

  for body in '"schema_version":1.5,"task":"live","workers":{}' '"schema_version":16,"task":"live"' '"schema_version":16,"task":"live","workers":null' \
              '"schema_version":16,"task":"live","session":"session:s1","workers":{"dev":{"worktree":"relative/path"}}' \
              '"schema_version":16,"task":"live","session":"session:s1","workers":{"dev":{"worktree":7}}' '"schema_version":16,"task":"live","session":"session:s1","workers":{"dev":{}}'; do
    live_case "live-shape" "raw:{${body}}" rex_live
    if [[ $RC -eq 0 ]] && no_removal && err_has "live worker worktrees are unknown"; then
      pass; else fail "malformed record {${body}}: expected no removal offered and a warning, got RC=$RC OUT=$OUT"; fi
  done

  # A repeated key or NaN/Infinity reads as an unparseable record; its twin without them reads.
  for kind in dup-session dup-workers nan inf; do
    live_case "live-${kind}" "$kind" rex_live
    if [[ $RC -eq 0 ]] && no_removal && err_has "live worker worktrees are unknown"; then
      pass; else fail "${kind} record: expected no removal offered and a warning, got RC=$RC OUT=$OUT"; fi
  done
  live_case live-strict-ok "ok-strict" rex_live
  if [[ $RC -eq 0 ]] && reason_has "spent" && ! reason_has "${LIVE_ID}-wt-dev" && ! reason_has "${LIVE_ID}-wt-test" && ! err_has "unknown"; then
    pass; else fail "strict twin record: expected only the spent one reported, got RC=$RC OUT=$OUT"; fi

  live_case live-corrupt "raw:not json" rex_live
  if [[ $RC -eq 0 ]] && no_removal && err_has "live worker worktrees are unknown"; then
    pass; else fail "unreadable record: expected no removal offered and a warning, got RC=$RC OUT=$OUT"; fi

  live_case live-linkrec "symlinked-record" rex_live
  if [[ $RC -eq 0 ]] && no_removal && err_has "symlink or not a regular file"; then
    pass; else fail "symlinked record: expected no removal offered and a warning, got RC=$RC OUT=$OUT"; fi

  live_case live-nodir "unlistable-dir" rex_live
  if [[ $RC -eq 0 ]] && no_removal && err_has "could not list the Rex team records"; then
    pass; else fail "unlistable records directory: expected no removal offered and a warning, got RC=$RC OUT=$OUT"; fi

  # A repository with no linked worktrees never asks Rex.
  mk_origin o4N; clone_from "$BARE" "$TMP/r4N"
  mkdir -p "$TMP/rexbin-spy" || die "r4N spy dir failed"
  cat > "$TMP/rexbin-spy/rex" <<FAKE || die "r4N spy write failed"
#!/usr/bin/env bash
set -euo pipefail
touch "$TMP/rex-was-called"
exit 2
FAKE
  chmod +x "$TMP/rexbin-spy/rex" || die "r4N spy chmod failed"
  run_hook "$TMP/r4N" '{"stop_hook_active":false}' "$TMP/rexbin-spy:$PATH"
  if [[ $RC -eq 0 && ! -e "$TMP/rex-was-called" ]]; then
    pass; else fail "no linked worktrees: expected rex never called, got RC=$RC called=$([[ -e "$TMP/rex-was-called" ]] && echo yes || echo no)"; fi

  # A detached worktree is reported on stderr, never offered for removal.
  mk_origin o4b; clone_from "$BARE" "$TMP/r4b"
  g -C "$TMP/r4b" worktree add -q --detach "$TMP/r4b-detached" || die "r4b detached add failed"
  ERRFILE="$TMP/r4b.err"
  OUT="$(cd "$TMP/r4b" && printf '%s' '{"stop_hook_active":false}' | bash "$HOOK" 2>"$ERRFILE")"; RC=$?
  ERRTEXT="$(cat "$ERRFILE")"
  if [[ $RC -eq 0 ]] && [[ "$ERRTEXT" == *"r4b-detached"* ]] \
     && [[ "$ERRTEXT" == *"never removes a detached worktree"* ]] \
     && ! reason_has "r4b-detached"; then
    pass; else fail "detached worktree: expected a report, not a removal instruction, got RC=$RC OUT=$OUT ERR=$ERRTEXT"; fi

  # 4a-ii-b. A LOCKED worktree is reported to the operator and never listed
  # under "remove them": Writers and Checkouts requires both.
  mk_origin o4f; clone_from "$BARE" "$TMP/r4f"
  g -C "$TMP/r4f" worktree add -q "$TMP/r4f-locked" -b review/locked || die "r4f worktree add failed"
  g -C "$TMP/r4f" worktree lock "$TMP/r4f-locked" || die "r4f lock failed"
  OUT="$(cd "$TMP/r4f" && printf '%s' '{"stop_hook_active":false}' | bash "$HOOK" 2>"$TMP/r4f.err")"; RC=$?
  if [[ $RC -eq 0 ]] && ! reason_has "r4f-locked" \
     && [[ "$(cat "$TMP/r4f.err")" == *"r4f-locked"* ]] \
     && [[ "$(cat "$TMP/r4f.err")" == *"locked"* ]]; then
    pass; else fail "locked worktree must be reported, never listed for removal: RC=$RC OUT=$OUT ERR=$(cat "$TMP/r4f.err")"; fi

  # 4a-ii-c. A gone upstream is a reason to look, never a licence: a tree with
  # unmerged commits is reported, not listed for removal, even then.
  mk_origin o4g; clone_from "$BARE" "$TMP/r4g"
  g -C "$TMP/r4g" worktree add -q "$TMP/r4g-wt" -b feat/gone-ahead || die "r4g worktree add failed"
  make_gone_branch "$TMP/r4g-wt" feat/gone-ahead
  printf 'ahead\n' > "$TMP/r4g-wt/h" || die "r4g write failed"
  g -C "$TMP/r4g-wt" add h || die "r4g add failed"
  g -C "$TMP/r4g-wt" commit -q -m ahead || die "r4g commit failed"
  g -C "$TMP/r4g" fetch -q --prune || die "r4g prune failed"
  OUT="$(cd "$TMP/r4g" && printf '%s' '{"stop_hook_active":false}' | bash "$HOOK" 2>"$TMP/r4g.err")"; RC=$?
  if [[ $RC -eq 0 ]] && ! reason_has "r4g-wt" && [[ "$(cat "$TMP/r4g.err")" == *"r4g-wt"* ]]; then
    pass; else fail "a gone upstream with unmerged work must be reported, not removed: RC=$RC OUT=$OUT ERR=$(cat "$TMP/r4g.err")"; fi

  # 4a-iii. Real unmerged work is NOT reported, on a branch or detached.
  mk_origin o4c; clone_from "$BARE" "$TMP/r4c"
  g -C "$TMP/r4c" worktree add -q "$TMP/r4c-work" -b feat/ahead || die "r4c worktree add failed"
  printf 'new\n' > "$TMP/r4c-work/g" || die "r4c write failed"
  g -C "$TMP/r4c-work" add g || die "r4c add failed"
  g -C "$TMP/r4c-work" commit -q -m ahead || die "r4c commit failed"
  OUT="$(cd "$TMP/r4c" && printf '%s' '{"stop_hook_active":false}' | bash "$HOOK" 2>"$TMP/r4c.err")"; RC=$?
  if [[ $RC -eq 0 ]] && ! reason_has "r4c-work" \
     && [[ "$(cat "$TMP/r4c.err")" == *"r4c-work"* ]] && [[ "$(cat "$TMP/r4c.err")" == *"unmerged"* ]]; then
    pass; else fail "unmerged worktree: report, never remove: RC=$RC OUT=$OUT ERR=$(cat "$TMP/r4c.err")"; fi

  # 4a-iv. A dirty worktree is not reported either, even when its commits are
  # all in main: the uncommitted work is the thing that would be lost.
  mk_origin o4d; clone_from "$BARE" "$TMP/r4d"
  g -C "$TMP/r4d" worktree add -q "$TMP/r4d-dirty" -b review/dirty || die "r4d worktree add failed"
  printf 'uncommitted\n' > "$TMP/r4d-dirty/scratch.txt" || die "r4d write failed"
  g -C "$TMP/r4d-dirty" add scratch.txt || die "r4d add failed"
  OUT="$(cd "$TMP/r4d" && printf '%s' '{"stop_hook_active":false}' | bash "$HOOK" 2>"$TMP/r4d.err")"; RC=$?
  if [[ $RC -eq 0 ]] && ! reason_has "r4d-dirty" \
     && [[ "$(cat "$TMP/r4d.err")" == *"r4d-dirty"* ]] && [[ "$(cat "$TMP/r4d.err")" == *"dirty"* ]]; then
    pass; else fail "dirty worktree: report, never remove: RC=$RC OUT=$OUT ERR=$(cat "$TMP/r4d.err")"; fi

  # `status.showUntrackedFiles=no` must not hide untracked work from the cleanliness check.
  mk_origin o4j; clone_from "$BARE" "$TMP/r4j"
  g -C "$TMP/r4j" worktree add -q "$TMP/r4j-hidden" -b review/hidden-untracked || die "r4j worktree add failed"
  g -C "$TMP/r4j-hidden" config status.showUntrackedFiles no || die "r4j config failed"
  printf 'untracked\n' > "$TMP/r4j-hidden/scratch.txt" || die "r4j write failed"
  OUT="$(cd "$TMP/r4j" && printf '%s' '{"stop_hook_active":false}' | bash "$HOOK" 2>"$TMP/r4j.err")"; RC=$?
  if [[ $RC -eq 0 ]] && ! reason_has "r4j-hidden" \
     && [[ "$(cat "$TMP/r4j.err")" == *"r4j-hidden"* ]] && [[ "$(cat "$TMP/r4j.err")" == *"dirty"* ]]; then
    pass; else fail "showUntrackedFiles=no must not make an untracked file invisible: RC=$RC OUT=$OUT ERR=$(cat "$TMP/r4j.err")"; fi

  # 4a-iv-c. A tag named like the worker's branch must not shadow it: with
  # short refs, `main..feat/x` resolved the TAG (on main, zero ahead) and
  # listed an unmerged checkout for removal. Fully qualified refs judge the
  # branch itself.
  mk_origin o4k; clone_from "$BARE" "$TMP/r4k"
  g -C "$TMP/r4k" worktree add -q "$TMP/r4k-wt" -b feat/shadowed || die "r4k worktree add failed"
  printf 'ahead\n' > "$TMP/r4k-wt/k" || die "r4k write failed"
  g -C "$TMP/r4k-wt" add k || die "r4k add failed"
  g -C "$TMP/r4k-wt" -c user.name=t -c user.email=t@t commit -q -m ahead || die "r4k commit failed"
  g -C "$TMP/r4k" tag feat/shadowed main || die "r4k tag failed"
  OUT="$(cd "$TMP/r4k" && printf '%s' '{"stop_hook_active":false}' | bash "$HOOK" 2>"$TMP/r4k.err")"; RC=$?
  if [[ $RC -eq 0 ]] && ! reason_has "r4k-wt" \
     && [[ "$(cat "$TMP/r4k.err")" == *"r4k-wt"* ]] && [[ "$(cat "$TMP/r4k.err")" == *"unmerged"* ]]; then
    pass; else fail "a tag named like the branch must not make an unmerged worktree removable: RC=$RC OUT=$OUT ERR=$(cat "$TMP/r4k.err")"; fi

  # 4a-v. A worktree the check cannot read is never reported removable: the
  # guard fails closed rather than passing a tree it never inspected.
  mk_origin o4e; clone_from "$BARE" "$TMP/r4e"
  g -C "$TMP/r4e" worktree add -q "$TMP/r4e-gone" -b review/vanished || die "r4e worktree add failed"
  rm -rf "$TMP/r4e-gone" || die "r4e rm failed"
  OUT="$(cd "$TMP/r4e" && printf '%s' '{"stop_hook_active":false}' | bash "$HOOK" 2>"$TMP/r4e.err")"; RC=$?
  if [[ $RC -eq 0 ]] && ! reason_has "r4e-gone" && [[ "$(cat "$TMP/r4e.err")" == *"r4e-gone"* ]]; then
    pass; else fail "unreadable worktree: report, never remove: RC=$RC OUT=$OUT ERR=$(cat "$TMP/r4e.err")"; fi

  # 4a-ii-d. With no default branch to judge containment against, what IS
  # observable still reaches the operator, and nothing is listed for removal.
  mk_origin o4h; clone_from "$BARE" "$TMP/r4h"
  g -C "$TMP/r4h" worktree add -q "$TMP/r4h-wt" -b review/nobase || die "r4h worktree add failed"
  g -C "$TMP/r4h" remote remove origin || die "r4h remote remove failed"
  OUT="$(cd "$TMP/r4h" && printf '%s' '{"stop_hook_active":false}' | bash "$HOOK" 2>"$TMP/r4h.err")"; RC=$?
  if [[ $RC -eq 0 ]] && ! reason_has "r4h-wt" \
     && [[ "$(cat "$TMP/r4h.err")" == *"r4h-wt"* ]] \
     && [[ "$(cat "$TMP/r4h.err")" == *"containment unknown"* ]]; then
    pass; else fail "no default branch: report what is observable, remove nothing: RC=$RC OUT=$OUT ERR=$(cat "$TMP/r4h.err")"; fi

  # 4a-ii-e. With no base AND an unreadable tree, the failure is named rather
  # than passing as clean.
  mk_origin o4i; clone_from "$BARE" "$TMP/r4i"
  g -C "$TMP/r4i" worktree add -q "$TMP/r4i-wt" -b review/nobase-gone || die "r4i worktree add failed"
  g -C "$TMP/r4i" remote remove origin || die "r4i remote remove failed"
  rm -rf "$TMP/r4i-wt" || die "r4i rm failed"
  OUT="$(cd "$TMP/r4i" && printf '%s' '{"stop_hook_active":false}' | bash "$HOOK" 2>"$TMP/r4i.err")"; RC=$?
  if [[ $RC -eq 0 ]] && ! reason_has "r4i-wt" \
     && [[ "$(cat "$TMP/r4i.err")" == *"r4i-wt"* ]] \
     && [[ "$(cat "$TMP/r4i.err")" == *"missing"* ]]; then
    pass; else fail "no base + missing tree: name the failure: RC=$RC OUT=$OUT ERR=$(cat "$TMP/r4i.err")"; fi

  # A Rex worker must not receive cleanup instructions for its linked worktree.
  OUT="$(cd "$TMP/r4-wt" && printf '%s' '{"stop_hook_active":false}' \
    | REX_TEAM_TASK=t1 bash "$HOOK" 2>/dev/null)"; RC=$?
  if [[ $RC -eq 0 && -z "$OUT" ]]; then
    pass; else fail "rex worker session: expected silence, got RC=$RC OUT=$OUT"; fi

  # 4b-ii. A worker's OWN changed files still gate: only branch/worktree
  # cleanup is suppressed, never the diagnostics its handoff depends on.
  # An unused variable is a warning-tier finding (SC2034), so the real engine
  # blocks on it; an unquoted `$x` would be info-tier only.
  printf '#!/usr/bin/env bash\nfoo=1\n' > "$TMP/r4-wt/bad.sh" || die "r4-wt bad.sh failed"
  OUT="$(cd "$TMP/r4-wt" && printf '%s' '{"stop_hook_active":false}' \
    | REX_TEAM_TASK=t1 bash "$HOOK" 2>/dev/null)"; RC=$?
  if [[ $RC -eq 0 ]] && reason_has "shellcheck findings" && ! reason_has "Orphaned worktrees"; then
    pass; else fail "worker diagnostics: expected a diagnostics block without the worktree finding, got RC=$RC OUT=$OUT"; fi
  rm -f "$TMP/r4-wt/bad.sh" || die "r4-wt cleanup failed"

  # A lead without the worker marker still receives the cleanup block.
  OUT="$(cd "$TMP/r4" && printf '%s' '{"stop_hook_active":false}' \
    | bash "$HOOK" 2>/dev/null)"; RC=$?
  if [[ $RC -eq 0 ]] && reason_has "Orphaned worktrees"; then
    pass; else fail "lead session: expected the worktree block, got RC=$RC OUT=$OUT"; fi

  # 4c-rex. The Rex marker alone marks a worker, even in the main checkout:
  # no lead-only worktree block.
  OUT="$(cd "$TMP/r4" && printf '%s' '{"stop_hook_active":false}' \
    | REX_TEAM_TASK=t1 bash "$HOOK" 2>/dev/null)"; RC=$?
  if [[ $RC -eq 0 ]] && ! reason_has "Orphaned worktrees"; then
    pass; else fail "rex marker in the main checkout: expected no worktree block, got RC=$RC OUT=$OUT"; fi

  # 5. dirty tree only -> allow (report-only).
  mk_origin o5; clone_from "$BARE" "$TMP/r5"
  printf 'dirty\n' >> "$TMP/r5/f" || die "r5 dirty failed"
  run_hook "$TMP/r5" '{"stop_hook_active":false}'
  if [[ $RC -eq 0 && -z "$OUT" ]]; then pass; else fail "dirty only: expected allow/silence, got RC=$RC OUT=$OUT"; fi

  # 6. changed-set diagnostics finding -> block. Uncommitted .sh + failing engine.
  mk_origin o6; clone_from "$BARE" "$TMP/r6"
  printf '#!/usr/bin/env bash\necho hi\n' > "$TMP/r6/new.sh" || die "r6 new.sh failed"
  mk_stub_bin "$TMP/r6-bin" 1 0     # stub engine exits 1 (a finding)
  run_hook "$TMP/r6" '{"stop_hook_active":false}' "$TMP/r6-bin:$PATH"
  if [[ $RC -eq 0 ]] && reason_has "shellcheck findings" \
     && [[ "$(printf '%s' "$OUT" | jq -r '.decision')" == "block" ]]; then
    pass; else fail "diag finding: expected block, got RC=$RC OUT=$OUT"; fi

  # 6b. info/style-only finding -> allow, reported. The stub emits one gcc-format
  #     `note` line and exits 1, the shape of a lone SC2012 in a changed script.
  mk_origin o6b; clone_from "$BARE" "$TMP/r6b"
  printf '#!/usr/bin/env bash\necho hi\n' > "$TMP/r6b/new.sh" || die "r6b new.sh failed"
  mk_stub_bin "$TMP/r6b-bin" 0 0
  cat > "$TMP/r6b-bin/shellcheck" <<'STUB' || die "r6b severity stub failed"
#!/usr/bin/env bash
echo "new.sh:2:1: note: Use find instead of ls to better handle non-alphanumeric filenames. [SC2012]"
exit 1
STUB
  ERR="$(cd "$TMP/r6b" && printf '%s' '{"stop_hook_active":false}' \
    | PATH="$TMP/r6b-bin:$PATH" bash "$HOOK" 2>&1 >/dev/null)"
  run_hook "$TMP/r6b" '{"stop_hook_active":false}' "$TMP/r6b-bin:$PATH"
  if [[ $RC -eq 0 && -z "$OUT" ]] && [[ "$ERR" == *"info/style notes"* ]] && [[ "$ERR" == *"SC2012"* ]]; then
    pass; else fail "info-only finding: expected allow with a stderr report, got RC=$RC OUT=$OUT ERR=$ERR"; fi

  # 6c. mixed severities -> block on the warning; the note still reaches stderr
  #     and stays out of the block reason.
  mk_origin o6c; clone_from "$BARE" "$TMP/r6c"
  printf '#!/usr/bin/env bash\necho hi\n' > "$TMP/r6c/new.sh" || die "r6c new.sh failed"
  mk_stub_bin "$TMP/r6c-bin" 0 0
  cat > "$TMP/r6c-bin/shellcheck" <<'STUB' || die "r6c mixed stub failed"
#!/usr/bin/env bash
echo "new.sh:2:1: note: Use find instead of ls to better handle non-alphanumeric filenames. [SC2012]"
echo "new.sh:3:1: warning: foo appears unused. Verify use (or export if used externally). [SC2034]"
exit 1
STUB
  ERR="$(cd "$TMP/r6c" && printf '%s' '{"stop_hook_active":false}' \
    | PATH="$TMP/r6c-bin:$PATH" bash "$HOOK" 2>&1 >/dev/null)"
  run_hook "$TMP/r6c" '{"stop_hook_active":false}' "$TMP/r6c-bin:$PATH"
  if [[ $RC -eq 0 ]] && reason_has "warning or error" && reason_has "SC2034" && ! reason_has "SC2012" \
     && [[ "$ERR" == *"info/style notes"* ]] && [[ "$ERR" == *"SC2012"* ]]; then
    pass; else fail "mixed severities: expected a warning block plus a stderr note, got RC=$RC OUT=$OUT ERR=$ERR"; fi

  # 6e. engine failure (exit 2 or 3) -> block, naming the exit and carrying the
  #     tool's own diagnostic. shellcheck exits 2 when a file cannot be
  #     processed and 3 on bad options; neither is a finding, and treating
  #     either as "no findings" would let an unchecked script through.
  local sc_fail
  for sc_fail in 2 3; do
    mk_origin "o6e$sc_fail"; clone_from "$BARE" "$TMP/r6e$sc_fail"
    printf '#!/usr/bin/env bash\necho hi\n' > "$TMP/r6e$sc_fail/new.sh" || die "r6e new.sh failed"
    mk_stub_bin "$TMP/r6e$sc_fail-bin" 0 0
    printf '#!/usr/bin/env bash\necho "shellcheck: engine broke (stub exit %s)" >&2\nexit %s\n' "$sc_fail" "$sc_fail" \
      > "$TMP/r6e$sc_fail-bin/shellcheck" || die "r6e stub failed"
    run_hook "$TMP/r6e$sc_fail" '{"stop_hook_active":false}' "$TMP/r6e$sc_fail-bin:$PATH"
    if [[ $RC -eq 0 ]] && [[ "$(printf '%s' "$OUT" | jq -r '.decision')" == "block" ]] \
       && reason_has "shellcheck failed \\(exit ${sc_fail}\\)" && reason_has "engine broke \\(stub exit ${sc_fail}\\)"; then
      pass; else fail "engine failure exit ${sc_fail}: expected a block naming the failure, got RC=$RC OUT=$OUT"; fi
  done

  # 6d. The REAL engine on a real SC2012 (`ls | tr`): shellcheck 0.11 prints
  #     info-tier findings as `note` in gcc format, so this must be allowed and
  #     reported. Proves the level split against the engine, not a stub.
  mk_origin o6d; clone_from "$BARE" "$TMP/r6d"
  printf '#!/usr/bin/env bash\nls | tr a b\n' > "$TMP/r6d/new.sh" || die "r6d new.sh failed"
  ERR="$(cd "$TMP/r6d" && printf '%s' '{"stop_hook_active":false}' | bash "$HOOK" 2>&1 >/dev/null)"
  run_hook "$TMP/r6d" '{"stop_hook_active":false}'
  if [[ $RC -eq 0 && -z "$OUT" ]] && [[ "$ERR" == *"info/style notes"* ]] && [[ "$ERR" == *"SC2012"* ]]; then
    pass; else fail "real SC2012: expected allow with a stderr note, got RC=$RC OUT=$OUT ERR=$ERR"; fi

  # 7. changed-set diagnostics clean -> no diagnostics block (dirty tree is only
  #    report-only, so allow). Proves the changed set was linted and passed.
  mk_origin o7; clone_from "$BARE" "$TMP/r7"
  printf '#!/usr/bin/env bash\necho hi\n' > "$TMP/r7/new.sh" || die "r7 new.sh failed"
  mk_stub_bin "$TMP/r7-bin" 0 0     # engines clean
  run_hook "$TMP/r7" '{"stop_hook_active":false}' "$TMP/r7-bin:$PATH"
  if [[ $RC -eq 0 && -z "$OUT" ]]; then pass; else fail "diag clean: expected allow/silence, got RC=$RC OUT=$OUT"; fi

  # 12. Rust: a changed .rs file puts its crate through cargo fmt --check and cargo clippy (#187). Each case builds its own fixture.
  rs_case rs-clean 'exit 0'
  if [[ $RC -eq 0 && -z "$OUT" ]] \
     && [[ "$(cat "$TMP/rs-clean.log")" == $'crate: fmt --check --manifest-path Cargo.toml -- --color never\ncrate: clippy --all-targets --locked --quiet --color never --manifest-path Cargo.toml -- -D warnings' ]]; then
    pass; else fail "rust clean: expected silence and one fmt and one clippy call per crate, run from the crate's directory, got RC=$RC OUT=$OUT log=$(cat "$TMP/rs-clean.log" 2>/dev/null)"; fi

  RS_OPTIN='' rs_case rs-optout 'exit 0'
  if [[ $RC -eq 0 && -z "$OUT" && ! -e "$TMP/rs-optout.log" ]] && grep -q "were not checked" "$ERRFILE" && grep -q "crate/src/lib.rs" "$ERRFILE" && grep -q "crate/src/other.rs" "$ERRFILE" && grep -q "STOP_HYGIENE_RUST=1" "$ERRFILE"; then
    pass; else fail "rust without the opt-in: expected no cargo call and a note naming the opt-in, got RC=$RC OUT=$OUT err=$(cat "$ERRFILE")"; fi

  # shellcheck disable=SC2016 # the fake cargo's own $1, written literally
  rs_case rs-fmt 'if [[ "$1" == fmt ]]; then echo "Diff in crate/src/lib.rs"; exit 1; fi'
  if [[ $RC -eq 0 ]] && reason_has "cargo fmt findings for crate/Cargo.toml" && reason_has "Diff in crate/src/lib.rs"; then
    pass; else fail "rust fmt: expected a block naming the crate and the diff, got RC=$RC OUT=$OUT"; fi

  # shellcheck disable=SC2016 # the fake cargo's own $1, written literally
  rs_case rs-clippy 'if [[ "$1" == clippy ]]; then echo "warning: unused variable: x"; exit 101; fi'
  if [[ $RC -eq 0 ]] && reason_has "cargo clippy findings for crate/Cargo.toml" && reason_has "unused variable"; then
    pass; else fail "rust clippy: expected a block with the finding, got RC=$RC OUT=$OUT"; fi

  # shellcheck disable=SC2016 # the fake cargo's own $1, written literally
  rs_case rs-slow 'if [[ "$1" == clippy ]]; then sleep 30; fi' 1
  if [[ $RC -eq 0 && -z "$OUT" ]] && grep -q "passed its 1s deadline" "$ERRFILE"; then
    pass; else fail "rust deadline: expected an allow with a deadline note, got RC=$RC OUT=$OUT err=$(cat "$ERRFILE")"; fi

  rs_case rs-nomanifest 'exit 0' 15 nomanifest
  if [[ $RC -eq 0 && -z "$OUT" && ! -e "$TMP/rs-nomanifest.log" ]] && grep -q "no Cargo.toml above crate/src/lib.rs" "$ERRFILE"; then
    pass; else fail "rust without a manifest: expected an allow with a warning and no cargo call, got RC=$RC OUT=$OUT err=$(cat "$ERRFILE")"; fi

  # The Rust work shares one total budget: a spent budget skips the rest with a warning.
  mk_origin o-rs-total; clone_from "$BARE" "$TMP/rs-total"
  mkdir -p "$TMP/rs-total/crate-a/src" "$TMP/rs-total/crate-b/src" "$TMP/rs-total-bin" || die "rs-total dirs failed"
  printf 'pub fn f() {}\n' > "$TMP/rs-total/crate-a/src/lib.rs" || die "rs-total a failed"
  printf 'pub fn f() {}\n' > "$TMP/rs-total/crate-b/src/lib.rs" || die "rs-total b failed"
  printf '[package]\nname = "a"\n' > "$TMP/rs-total/crate-a/Cargo.toml" || die "rs-total a manifest failed"
  printf '[package]\nname = "b"\n' > "$TMP/rs-total/crate-b/Cargo.toml" || die "rs-total b manifest failed"
  cat > "$TMP/rs-total-bin/cargo" <<FAKE || die "rs-total fake cargo failed"
#!/usr/bin/env bash
set -euo pipefail
printf '%s\n' "\${PWD##*/}" >> "$TMP/rs-total.log"
sleep 30
FAKE
  chmod +x "$TMP/rs-total-bin/cargo" || die "rs-total fake cargo chmod failed"
  ERRFILE="$TMP/rs-total.err"
  OUT="$(cd "$TMP/rs-total" && printf '%s' '{"stop_hook_active":false}' | STOP_HYGIENE_RUST=1 STOP_HYGIENE_RUST_BUDGET_SEC=1 STOP_HYGIENE_RUST_TOTAL_SEC=2 PATH="$TMP/rs-total-bin:$PATH" bash "$HOOK" 2>"$ERRFILE")"; RC=$?
  if [[ $RC -eq 0 && -z "$OUT" ]] && grep -q "Rust budget is spent" "$ERRFILE" && [[ "$(wc -l < "$TMP/rs-total.log" | tr -d ' ')" -le 3 ]]; then
    pass; else fail "rust total budget: expected a spent-budget warning and at most three cargo starts, got RC=$RC OUT=$OUT err=$(cat "$ERRFILE") log=$(cat "$TMP/rs-total.log" 2>/dev/null)"; fi

  # Contracts recorded from the real tools (cargo 1.100.0, 2026-12-10): `cargo fmt --check` prints a
  # `Diff in <file>:<line>:` hunk and exits 1; `cargo clippy ... -D warnings` prints an `error:` block and exits 101.
  # The block must carry that text through to the author.
  # shellcheck disable=SC2016 # the fake cargo's own $1, written literally
  rs_case rs-rec-fmt 'if [[ "$1" == fmt ]]; then printf "Diff in /w/crate/src/lib.rs:1:\n-pub fn f(  )  {  }\n+pub fn f() {}\n \n"; exit 1; fi'
  if [[ $RC -eq 0 ]] && reason_has "cargo fmt findings for crate/Cargo.toml" && reason_has "Diff in /w/crate/src/lib.rs:1:" && reason_has "pub fn f\\(\\) \\{\\}"; then
    pass; else fail "recorded fmt contract: expected the diff hunk in the block, got RC=$RC OUT=$OUT"; fi
  # shellcheck disable=SC2016 # the fake cargo's own $1, written literally
  rs_case rs-rec-clippy 'if [[ "$1" == clippy ]]; then printf "error: unused variable: `x`\n --> src/lib.rs:2:9\n  |\n2 |     let x = 1;\n  |         ^ help: prefix it with an underscore: `_x`\n"; exit 101; fi'
  if [[ $RC -eq 0 ]] && reason_has "cargo clippy findings for crate/Cargo.toml" && reason_has "unused variable" && reason_has "src/lib.rs:2:9"; then
    pass; else fail "recorded clippy contract: expected the error block in the findings, got RC=$RC OUT=$OUT"; fi

  # A hook directory that cannot be resolved allows the stop with a warning, never a non-zero exit.
  mk_origin o-rs-nodir; clone_from "$BARE" "$TMP/rs-nodir"
  ERRFILE="$TMP/rs-nodir.err"
  OUT="$(cd "$TMP/rs-nodir" && printf '%s' '{"stop_hook_active":false}' | STOP_HYGIENE_HOOK_DIR="$TMP/no-such-dir" bash "$HOOK" 2>"$ERRFILE")"; RC=$?
  if [[ $RC -eq 0 && -z "$OUT" ]] && grep -q "cannot resolve the hook's own directory" "$ERRFILE"; then
    pass; else fail "unresolvable hook dir: expected an allow with a warning, got RC=$RC OUT=$OUT err=$(cat "$ERRFILE")"; fi

  mk_origin o-rs-nocargo; clone_from "$BARE" "$TMP/rs-nocargo"
  mkdir -p "$TMP/rs-nocargo/crate/src" "$TMP/rs-nocargo-bin" || die "rs-nocargo dirs failed"
  printf 'pub fn f() {}\n' > "$TMP/rs-nocargo/crate/src/lib.rs" || die "rs-nocargo lib.rs failed"
  printf '[package]\nname = "c"\n' > "$TMP/rs-nocargo/crate/Cargo.toml" || die "rs-nocargo Cargo.toml failed"
  for u in bash git jq cat mktemp rm dirname; do
    p2="$(command -v "$u")" || die "no $u on PATH"
    ln -s "$p2" "$TMP/rs-nocargo-bin/$u" || die "symlink $u failed"
  done
  STOP_HYGIENE_RUST=1 run_hook "$TMP/rs-nocargo" '{"stop_hook_active":false}' "$TMP/rs-nocargo-bin"
  if [[ $RC -eq 0 ]] && reason_has "cargo is not installed" && [[ "$(printf '%s' "$OUT" | jq -r '.decision')" == "block" ]]; then
    pass; else fail "rust without cargo: expected a block with install guidance, got RC=$RC OUT=$OUT"; fi

  # 8. no jq -> fail-open allow. Minimal PATH with git/bash but no jq.
  mk_origin o8; clone_from "$BARE" "$TMP/r8"
  local minbin="$TMP/minbin"; mkdir -p "$minbin" || die "minbin mkdir failed"
  local t
  for t in bash git cat env mkdir; do
    local p; p="$(command -v "$t")" || die "no $t on PATH"
    ln -s "$p" "$minbin/$t" || die "symlink $t failed"
  done
  run_hook "$TMP/r8" '{"stop_hook_active":false}' "$minbin"
  if [[ $RC -eq 0 && -z "$OUT" ]]; then pass; else fail "no jq: expected fail-open allow, got RC=$RC OUT=$OUT"; fi

  # 9. not a repo -> allow.
  mkdir -p "$TMP/notrepo" || die "notrepo mkdir failed"
  run_hook "$TMP/notrepo" '{"stop_hook_active":false}'
  if [[ $RC -eq 0 && -z "$OUT" ]]; then pass; else fail "not a repo: expected allow/silence, got RC=$RC OUT=$OUT"; fi

  # 10. engine unavailable for a present type -> block with install guidance
  #     (rules/language-diagnostics.md: the gate can't clear findings without the
  #     engine). PATH has git/jq/cat/bash but no shellcheck; a changed .sh forces
  #     the check.
  mk_origin o10; clone_from "$BARE" "$TMP/r10"
  printf '#!/usr/bin/env bash\necho hi\n' > "$TMP/r10/new.sh" || die "r10 new.sh failed"
  local engbin="$TMP/engbin"; mkdir -p "$engbin" || die "engbin mkdir failed"
  local u p2
  for u in bash git jq cat mktemp rm; do
    p2="$(command -v "$u")" || die "no $u on PATH"
    ln -s "$p2" "$engbin/$u" || die "symlink $u failed"
  done
  run_hook "$TMP/r10" '{"stop_hook_active":false}' "$engbin"
  if [[ $RC -eq 0 ]] && reason_has "shellcheck is not installed" \
     && [[ "$(printf '%s' "$OUT" | jq -r '.decision')" == "block" ]]; then
    pass; else fail "engine unavailable: expected block with install guidance, got RC=$RC OUT=$OUT"; fi

  # 11. Environment selection drives the public hook outcome. Each fixture
  # has a dependency that the probe resolves only with its intended Python.
  local shape repo interpreter engine active_env probe_log
  for shape in active dotvenv venv windows default; do
    mk_origin "py-$shape"
    repo="$TMP/python $shape"; clone_from "$BARE" "$repo"
    printf 'import project_dependency\n' > "$repo/changed file.py" || die "could not write Python fixture"
    mkdir "$repo/nested" "$TMP/bin-$shape" || die "could not create probe directories"
    mk_pyright_probe "$TMP/bin-$shape/pyright"
    active_env=""; interpreter=""; engine="$TMP/bin-$shape/pyright"
    case "$shape" in
      active)
        active_env="$TMP/active environment"
        interpreter="$active_env/bin/python"
        mk_python_probe "$repo/.venv/bin/python"
        mk_python_probe "$repo/venv/bin/python"
        ;;
      dotvenv)
        active_env="$TMP/missing environment"
        interpreter="$repo/.venv/bin/python"
        mk_python_probe "$repo/venv/bin/python"
        ;;
      venv) interpreter="$repo/venv/bin/python" ;;
      windows) interpreter="$repo/.venv/Scripts/python.exe" ;;
      default) ;;
    esac
    if [[ -n "$interpreter" ]]; then mk_python_probe "$interpreter"; fi
    if [[ "$shape" == active || "$shape" == dotvenv || "$shape" == windows ]]; then
      engine="${interpreter%/*}/pyright"
      if [[ "$shape" == windows ]]; then engine+=.exe; fi
      mk_pyright_probe "$engine"
    fi
    probe_log="$TMP/probe-$shape.log"
    VIRTUAL_ENV="$active_env" PYRIGHT_REQUIRED_INTERPRETER="$interpreter" PYRIGHT_PROBE_LOG="$probe_log" \
      run_hook "$repo/nested" '{"stop_hook_active":false}' "$TMP/bin-$shape:$PATH"
    if [[ $RC -eq 0 && -z "$OUT" && -r "$probe_log" ]] && [[ "$(head -1 "$probe_log")" == "$engine" ]]; then
      pass; else fail "$shape environment must resolve the dependency through the intended engine: RC=$RC OUT=$OUT"; fi

    if [[ "$shape" == dotvenv ]]; then
      # Local engine is sufficient even when PATH contains no Pyright.
      VIRTUAL_ENV="" PYRIGHT_REQUIRED_INTERPRETER="$interpreter" PYRIGHT_PROBE_LOG="$probe_log" \
        run_hook "$repo" '{"stop_hook_active":false}' "$engbin"
      if [[ $RC -eq 0 && -z "$OUT" ]]; then pass; else fail "local Pyright must work without a global installation: OUT=$OUT"; fi
      local finding
      for finding in reportArgumentType reportMissingImports; do
        VIRTUAL_ENV="" PYRIGHT_REQUIRED_INTERPRETER="$interpreter" PYRIGHT_PROBE_LOG="$probe_log" PYRIGHT_PROBE_FINDING="$finding" \
          run_hook "$repo" '{"stop_hook_active":false}' "$TMP/bin-$shape:$PATH"
        if [[ $RC -eq 0 ]] && reason_has "$finding" && reason_has 'pyright findings'; then
          pass; else fail "environment selection must preserve blocking $finding diagnostics: OUT=$OUT"; fi
      done
    fi
  done

  # No engine in either environment or PATH retains the explicit install gate.
  mk_origin py-missing; repo="$TMP/python missing"; clone_from "$BARE" "$repo"
  printf 'value = 1\n' > "$repo/changed file.py" || die "could not write missing-engine fixture"
  mk_python_probe "$repo/.venv/bin/python"
  VIRTUAL_ENV="" run_hook "$repo" '{"stop_hook_active":false}' "$engbin"
  if [[ $RC -eq 0 ]] && reason_has 'pyright is not installed'; then
    pass; else fail "missing Pyright must retain install guidance: OUT=$OUT"; fi

  # Shipped wiring: Claude Code runs a native hook's `command` string and
  # ignores `args`, so `"command": "bash"` plus `args` runs bare bash on the
  # hook's JSON stdin and exits 127. Every claude-code native hook must be a
  # single command string; the Stop hooks must name their scripts.
  local manifest; manifest="$(dirname "$HOOK")/../.native-plugin/plugin.json"
  if jq -e '
      ([.nativeHooks["claude-code"][][].hooks[] | select(has("args"))] | length == 0)
      and ([.nativeHooks["claude-code"].Stop[].hooks[].command] == [
            "bash \"${POLICY_PLUGIN_DIR}/hooks/stop-handoff-hygiene.sh\"",
            "bash \"${POLICY_PLUGIN_DIR}/hooks/rex-team-stop.sh\""
          ])
    ' "$manifest" >/dev/null 2>&1; then
    pass; else fail "manifest: claude-code native hooks must be single command strings (no args); Stop must run stop-handoff-hygiene.sh then rex-team-stop.sh"; fi

  echo "─────────────────────────────────────────────" >&2
  if [[ $FAIL -gt 0 ]]; then echo "FAILED: ${FAIL} failed, ${PASS} passed" >&2; exit 1; fi
  echo "PASSED: all ${PASS} checks" >&2
  echo "test-summary: passed=${PASS} failed=${FAIL} token=${SUMMARY_TOKEN}"
}

if [[ "${BASH_SOURCE[0]}" == "$0" ]]; then
  main "$@"
fi
