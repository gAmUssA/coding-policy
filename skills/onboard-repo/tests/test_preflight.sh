#!/usr/bin/env bash
# Outcome-based tests for preflight.sh. Each case runs in a throwaway git repo
# with a fake `gh` first on PATH, a fixture Codex credential (CODEX_AUTH_FILE)
# and a fixture plugin mount (PLUGIN_MOUNT) — no network, no shared state.
#
# Covers:
#   1. all green (install)         -> ok, exit 0, no failures.
#   2. gh unauthenticated          -> gh-authenticated failure, exit 1.
#   3. codex credential missing    -> codex-auth failure.
#   4. codex credential not chatgpt -> codex-auth failure; one without
#      auth_mode passes; an empty, legacy-shaped or unreadable one fails.
#   5. templates missing           -> templates-present failure names tessl install.
#   6. install with a target present -> targets-absent failure (says --override).
#   7. override with dirty target  -> targets-clean failure.
#   8. override with clean target  -> ok.
#   11. --web checks the launch-readiness templates and targets as scaffold.sh --web writes them.
#   9. not a git repo              -> in-git-worktree failure.
#  10. bad argument                -> exit 2.
#
# Run: bash skills/onboard-repo/tests/test_preflight.sh
set -uo pipefail

# The runner's per-suite token binds this suite's summary line to this
# suite (scripts/run-tests.sh header). Unset it so a harness run from
# here prints an empty token and never stands in for this one.
SUMMARY_TOKEN="${TEST_SUMMARY_TOKEN:-}"
unset TEST_SUMMARY_TOKEN

# Isolate git from the operator's global/system config (a global gitignore
# that ignores .github/ would make an untracked target read as clean).
export GIT_CONFIG_GLOBAL=/dev/null GIT_CONFIG_NOSYSTEM=1

SKILL_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
SCRIPT="${SKILL_DIR}/preflight.sh"
[[ -f "$SCRIPT" ]] || { echo "fatal: preflight.sh not found at $SCRIPT" >&2; exit 2; }
command -v jq >/dev/null 2>&1 || { echo "fatal: jq required" >&2; exit 2; }

PASS=0; FAIL=0
pass() { PASS=$((PASS+1)); }
fail() { FAIL=$((FAIL+1)); echo "  ✗ FAIL: $1" >&2; }
# Setup that fails would leave a missing or truncated fixture that still
# produces the failure a negative case expects, so every write aborts the run.
die() { echo "fatal: $1" >&2; exit 2; }
fixture() { # <path> <content>
  printf '%s\n' "$2" > "$1" || die "could not write fixture $1"
}
cleanup() { [[ -n "${TMP:-}" ]] && ! rm -rf "$TMP" && echo "warn: could not remove $TMP" >&2; return 0; }

mkrepo() { # <dir>
  git -c init.defaultBranch=main init -q "$1" \
    && git -C "$1" -c user.email=t@t -c user.name=t commit --allow-empty -q -m init \
    && git -C "$1" remote add origin https://github.com/testowner/testrepo.git
}
mkmount() { # <dir> : fixture plugin mount with every template
  local t="$1/skills/onboard-repo/templates" f
  mkdir -p "$t" || die "could not create the fixture mount at $t"
  for f in review-codex.yml.md prompt.md schema.json post-review.sh mask-secrets.sh assert-no-secret-leak.sh launch-readiness.yml.md launch-readiness.sh; do
    printf '# %s\n' "$f" > "$t/$f" || die "could not write the fixture template $t/$f"
  done
}
# run <repo> [extra env...] [-- args...] -> OUT, RC
run() {
  local repo="$1"; shift
  OUT="$(cd "$repo" && env "PATH=$STUBBIN:$PATH" CODEX_AUTH_FILE="$AUTH_OK" PLUGIN_MOUNT="$MOUNT" "$@" bash "$SCRIPT" 2>/dev/null)"; RC=$?
}
has_failure() { jq -e --arg c "$1" '.failures[] | select(.check == $c)' <<<"$OUT" >/dev/null 2>&1; }

main() {
  TMP="$(mktemp -d)" || { echo "fatal: mktemp" >&2; exit 2; }
  trap cleanup EXIT

  STUBBIN="$TMP/bin"; mkdir -p "$STUBBIN" || die "could not create the stub dir $STUBBIN"
  cat > "$STUBBIN/gh" <<'STUB' || die "could not write the gh stub at $STUBBIN/gh"
#!/usr/bin/env bash
# Pinned to github.com, so GH_HOST can never redirect the auth check.
if [[ "$1 $2" == "auth status" ]]; then [[ "$3 $4" == "--hostname github.com" ]] || exit 97; [[ -n "${STUB_GH_UNAUTH:-}" ]] && exit 1; exit 0; fi
exit 0
STUB
  chmod +x "$STUBBIN/gh" || die "could not make the gh stub executable at $STUBBIN/gh"
  # Credential fixtures carry the shapes `codex login` writes (#21): the
  # refresh token lives under `tokens`, and `auth_mode` may be absent.
  AUTH_OK="$TMP/auth-ok.json"
  fixture "$AUTH_OK" '{"auth_mode":"chatgpt","OPENAI_API_KEY":null,"tokens":{"id_token":"i","access_token":"a","refresh_token":"r","account_id":"x"},"last_refresh":"2026-09-29T00:00:00Z"}'
  AUTH_NO_MODE="$TMP/auth-no-mode.json"
  fixture "$AUTH_NO_MODE" '{"OPENAI_API_KEY":null,"tokens":{"id_token":"i","access_token":"a","refresh_token":"r","account_id":"x"},"last_refresh":"2026-09-29T00:00:00Z"}'
  AUTH_API="$TMP/auth-api.json"; fixture "$AUTH_API" '{"auth_mode":"apikey","OPENAI_API_KEY":"sk-x","tokens":{"refresh_token":"r"}}'
  AUTH_EMPTY_RT="$TMP/auth-empty-rt.json"; fixture "$AUTH_EMPTY_RT" '{"auth_mode":"chatgpt","tokens":{"access_token":"a","refresh_token":""}}'
  AUTH_LEGACY="$TMP/auth-legacy.json"; fixture "$AUTH_LEGACY" '{"auth_mode":"chatgpt","has_refresh_token":true,"tokens":{}}'
  AUTH_BROKEN="$TMP/auth-broken.json"; fixture "$AUTH_BROKEN" '{broken'
  MOUNT="$TMP/mount"; mkmount "$MOUNT" || die "could not build the fixture plugin mount at $MOUNT"

  # 1. all green
  mkrepo "$TMP/r1"; run "$TMP/r1"
  if [[ $RC -eq 0 ]] && jq -e '.ok == true and (.failures | length == 0) and .override == false' <<<"$OUT" >/dev/null 2>&1; then pass; else fail "green: RC=$RC OUT=$OUT"; fi

  # 2. gh unauthenticated
  mkrepo "$TMP/r2"; run "$TMP/r2" STUB_GH_UNAUTH=1
  if [[ $RC -eq 1 ]] && has_failure gh-authenticated; then pass; else fail "gh unauth: RC=$RC OUT=$OUT"; fi

  # 3. codex credential missing
  mkrepo "$TMP/r3"; run "$TMP/r3" CODEX_AUTH_FILE="$TMP/nope.json"
  if [[ $RC -eq 1 ]] && has_failure codex-auth && jq -e '.failures[] | select(.check=="codex-auth") | .reason | test("codex login")' <<<"$OUT" >/dev/null; then pass; else fail "codex missing: RC=$RC OUT=$OUT"; fi

  # 4. codex credential wrong mode
  mkrepo "$TMP/r4"; run "$TMP/r4" CODEX_AUTH_FILE="$AUTH_API"
  # The fixture carries a refresh token, so only the mode check can reject it.
  if [[ $RC -eq 1 ]] && jq -e '.failures[] | select(.check=="codex-auth") | .reason | test("mode:apikey")' <<<"$OUT" >/dev/null; then pass; else fail "codex apikey: RC=$RC OUT=$OUT"; fi

  # 4b. a ChatGPT login without auth_mode passes (#21)
  mkrepo "$TMP/r4b"; run "$TMP/r4b" CODEX_AUTH_FILE="$AUTH_NO_MODE"
  if [[ $RC -eq 0 ]] && ! has_failure codex-auth; then pass; else fail "codex no auth_mode: RC=$RC OUT=$OUT"; fi

  # 4c. no usable refresh token, or an unreadable file, still fails
  for bad in "$AUTH_EMPTY_RT" "$AUTH_LEGACY" "$AUTH_BROKEN"; do
    mkrepo "$TMP/r4c"; run "$TMP/r4c" CODEX_AUTH_FILE="$bad"
    if [[ $RC -eq 1 ]] && has_failure codex-auth; then pass; else fail "codex bad credential $(basename "$bad"): RC=$RC OUT=$OUT"; fi
    rm -rf "$TMP/r4c"
  done

  # 5. templates missing
  mkrepo "$TMP/r5"; run "$TMP/r5" PLUGIN_MOUNT="$TMP/empty-mount"
  if [[ $RC -eq 1 ]] && has_failure templates-present && grep -q 'tessl install gamussa/coding-policy' <<<"$OUT"; then pass; else fail "templates: RC=$RC OUT=$OUT"; fi

  # 6. install mode, target present
  mkrepo "$TMP/r6"
  mkdir -p "$TMP/r6/.github/workflows" || die "could not create $TMP/r6/.github/workflows"
  printf 'x\n' > "$TMP/r6/.github/workflows/review-codex.yml" || die "could not write the fixture workflow in $TMP/r6"
  run "$TMP/r6"
  if [[ $RC -eq 1 ]] && has_failure targets-absent && grep -q -- '--override' <<<"$OUT"; then pass; else fail "target present: RC=$RC OUT=$OUT"; fi

  # 6b. a consumer's existing .github/copilot-instructions.md is not a target
  mkrepo "$TMP/r6b"
  mkdir -p "$TMP/r6b/.github" || die "could not create $TMP/r6b/.github"
  printf 'x\n' > "$TMP/r6b/.github/copilot-instructions.md" || die "could not write the fixture Copilot file in $TMP/r6b"
  run "$TMP/r6b"
  if [[ $RC -eq 0 ]] && ! has_failure targets-absent; then pass; else fail "copilot file not a target: RC=$RC OUT=$OUT"; fi

  # 7. override, dirty target (untracked counts as dirty)
  OUT="$(cd "$TMP/r6" && env "PATH=$STUBBIN:$PATH" CODEX_AUTH_FILE="$AUTH_OK" PLUGIN_MOUNT="$MOUNT" bash "$SCRIPT" --override 2>/dev/null)"; RC=$?
  if [[ $RC -eq 1 ]] && has_failure targets-clean; then pass; else fail "override dirty: RC=$RC OUT=$OUT"; fi

  # 8. override, committed target -> ok
  { git -C "$TMP/r6" add -A && git -C "$TMP/r6" -c user.email=t@t -c user.name=t commit -q -m add; } \
    || die "could not commit the fixture target in $TMP/r6"
  OUT="$(cd "$TMP/r6" && env "PATH=$STUBBIN:$PATH" CODEX_AUTH_FILE="$AUTH_OK" PLUGIN_MOUNT="$MOUNT" bash "$SCRIPT" --override 2>/dev/null)"; RC=$?
  if [[ $RC -eq 0 ]] && jq -e '.ok == true and .override == true' <<<"$OUT" >/dev/null 2>&1; then pass; else fail "override clean: RC=$RC OUT=$OUT"; fi

  # 11. --web: the launch-readiness templates and targets join every check
  webrun() { OUT="$(cd "$1" && env "PATH=$STUBBIN:$PATH" CODEX_AUTH_FILE="$AUTH_OK" PLUGIN_MOUNT="${WEB_MOUNT:-$MOUNT}" bash "$SCRIPT" "${@:2}" 2>/dev/null)"; RC=$?; }
  NOWEB="$TMP/mount-noweb"; mkmount "$NOWEB" || die "could not build the fixture mount at $NOWEB"
  rm "$NOWEB/skills/onboard-repo/templates/launch-readiness.sh"
  mkrepo "$TMP/r11a"; WEB_MOUNT="$NOWEB" webrun "$TMP/r11a" --web
  noweb_ok=0; [[ $RC -eq 1 ]] && has_failure templates-present && grep -q 'launch-readiness.sh' <<<"$OUT" && noweb_ok=1
  WEB_MOUNT="$NOWEB" webrun "$TMP/r11a"; plain_ok=0; [[ $RC -eq 0 ]] && plain_ok=1
  mkrepo "$TMP/r11b"; mkdir -p "$TMP/r11b/.github/launch-readiness"; printf 'x\n' > "$TMP/r11b/.github/launch-readiness/check.sh"
  webrun "$TMP/r11b" --web; present_ok=0; [[ $RC -eq 1 ]] && has_failure targets-absent && present_ok=1
  webrun "$TMP/r11b" --web --override; dirty_ok=0; [[ $RC -eq 1 ]] && has_failure targets-clean && dirty_ok=1
  { git -C "$TMP/r11b" add -A && git -C "$TMP/r11b" -c user.email=t@t -c user.name=t commit -q -m add; } || die "could not commit the fixture in $TMP/r11b"
  webrun "$TMP/r11b" --web --override; clean_ok=0; [[ $RC -eq 0 ]] && jq -e '.ok == true' <<<"$OUT" >/dev/null 2>&1 && clean_ok=1
  if (( noweb_ok && plain_ok && present_ok && dirty_ok && clean_ok )); then pass; else fail "web: noweb=$noweb_ok plain=$plain_ok present=$present_ok dirty=$dirty_ok clean=$clean_ok"; fi

  # 9. not a git repo
  mkdir -p "$TMP/r9" || die "could not create $TMP/r9"
  run "$TMP/r9"
  if [[ $RC -eq 1 ]] && has_failure in-git-worktree; then pass; else fail "not repo: RC=$RC OUT=$OUT"; fi

  # 10. bad argument
  mkrepo "$TMP/r10"; OUT="$(cd "$TMP/r10" && bash "$SCRIPT" --bogus 2>/dev/null)"; RC=$?
  if [[ $RC -eq 2 ]]; then pass; else fail "bad arg: RC=$RC"; fi

  echo "─────────────────────────────────────────────"
  if (( FAIL > 0 )); then echo "FAILED: ${FAIL} of $((PASS+FAIL)) checks" >&2; exit 1; fi
  echo "PASSED: all ${PASS} checks"
  echo "test-summary: passed=${PASS} failed=${FAIL} token=${SUMMARY_TOKEN}"
}

main "$@"
