#!/usr/bin/env bash
# hooks/rex-team-status.sh against fixed task records and a fake `rex`.
set -uo pipefail

SUMMARY_TOKEN="${TEST_SUMMARY_TOKEN:-}"
unset TEST_SUMMARY_TOKEN

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)" || { echo "setup: cannot resolve the repo root — run the suite from a checkout" >&2; exit 1; }
HOOK="$ROOT/hooks/rex-team-status.sh"
TMP="$(mktemp -d)" || exit 1
trap 'rm -rf "$TMP"; :' EXIT
FAILED=0
PASSED=0

check() { # <name> <expected> <actual>
  if [[ "$2" == "$3" ]]; then
    PASSED=$((PASSED + 1))
  else
    FAILED=$((FAILED + 1))
    printf 'FAIL %s\n  expected: %s\n  actual:   %s\n' "$1" "$2" "$3" >&2
  fi
}

cat > "$TMP/rex" <<'REX'
#!/usr/bin/env bash
set -euo pipefail
[[ ! -e "$FAKE/down" ]] || exit 1
if [[ "$1" == ls ]]; then
  echo '{"sessions":[{"session_id":"session:a"},{"session_id":"session:mute"}]}'
elif [[ "$3" == session:mute ]]; then
  exit 1
elif [[ "$5" == *list_blocks* ]]; then
  echo '{"blocks":[{"block_id":"block:dev"},{"block_id":"block:rev"},{"block_id":"block:tst"},{"block_id":"block:me"}]}'
elif [[ "$5" == *block:dev* ]]; then
  echo '{"records":[{"state":"working","updated_at":"2026-01-01T07:00:00-05:00"}]}'
elif [[ "$5" == *block:rev* ]]; then
  echo '{"records":[{"state":"done","updated_at":"2026-01-01T11:00:00+00:00"}]}'
else
  exit 1
fi
REX
chmod +x "$TMP/rex" || exit 1

mkdir -p "$TMP/home" "$TMP/empty" "$TMP/fake" || exit 1
worker() { # <agent> <block>
  printf '{"agent":"%s","block":"%s","dispatches":[{"sent_at":"2026-01-01T11:30:00+00:00"}]}' "$1" "$2"
}
cat > "$TMP/home/alpha.json" <<JSON || exit 1
{"schema_version":12,"session":"session:a","workers":{
 "dev":$(worker claude block:dev),"review":$(worker codex block:rev),"test":$(worker grok block:tst),
 "gone":$(worker codex block:gone),"self":$(worker claude block:me)}}
JSON
cat > "$TMP/home/dead.json" <<JSON || exit 1
{"schema_version":12,"session":"session:dead","workers":{"dev":$(worker claude block:dev)}}
JSON
cat > "$TMP/home/newer.json" <<JSON || exit 1
{"schema_version":99,"session":"session:a","workers":{"dev":$(worker claude block:dev)}}
JSON
cat > "$TMP/home/older.json" <<JSON || exit 1
{"schema_version":11,"session":"session:a","workers":{"dev":$(worker claude block:dev)}}
JSON
cat > "$TMP/home/mute.json" <<JSON || exit 1
{"schema_version":12,"session":"session:mute","workers":{"dev":$(worker claude block:dev)}}
JSON
echo 'not json' > "$TMP/home/broken.json"

run() { # <team home> [VAR=value ...]
  local home="$1"
  shift
  env -u REX_SESSION -u REX_TEAM_TASK -u REX_TEAM_ROLE -u SESSION_START_CHILD_DEADLINE_SEC \
    REX_BLOCK=block:me REX_TEAM_HOME="$home" REX_TEAM_REX_BIN="$TMP/rex" FAKE="$TMP/fake" "$@" \
    bash "$HOOK" 2>"$TMP/err" </dev/null
}

PREFIX='{"additionalContext": "Session-start status — rex team: '

# review's status predates its assignment and test's status call fails: both unknown.
out="$(run "$TMP/home")"; rc=$?
check "exit" 0 "$rc"
check "roster" "${PREFIX}alpha/dev (claude) working, alpha/review (codex) unknown, alpha/test (grok) unknown, 1 recorded worker(s) unknown, Rex did not list their tabs\"}" "$out"
check "warns on older, newer and broken records" 3 "$(grep -c '^rex-team-status:' "$TMP/err")"

check "no records" "" "$(run "$TMP/empty")"
check "outside Rex" "" "$(run "$TMP/home" REX_BLOCK=)"
check "worker by task" "" "$(run "$TMP/home" REX_TEAM_TASK=alpha)"
check "worker by role" "" "$(run "$TMP/home" REX_TEAM_ROLE=dev)"

touch "$TMP/fake/down" || exit 1
check "rex unreachable" "${PREFIX}state unknown, \`rex ls\` gave no answer (7 recorded workers)\"}" "$(run "$TMP/home")"

# A record version bump must reach this reader: the writer's constant is rexlead's schema.rs.
WRITER_VERSION="$(sed -n 's/^pub const SCHEMA_VERSION: i64 = \([0-9][0-9]*\);$/\1/p' "$ROOT/skills/rex-teamlead/rexlead-rs/src/schema.rs")" \
  || { echo "setup: could not read $ROOT/skills/rex-teamlead/rexlead-rs/src/schema.rs — run the suite from a checkout" >&2; exit 1; }
[[ "$WRITER_VERSION" =~ ^[0-9]+$ ]] \
  || { echo "setup: schema.rs names no SCHEMA_VERSION — point this check at the writer's record-version constant" >&2; exit 1; }
check "knows the current record version" "$WRITER_VERSION" "$(PYTHONPATH="$ROOT/hooks" python3 -B -c \
  'import rex_team_status as s; print(s.SCHEMA_VERSION)')"

echo "test-summary: passed=$PASSED failed=$FAILED token=${SUMMARY_TOKEN}"
[[ $FAILED -eq 0 && $PASSED -gt 0 ]]
