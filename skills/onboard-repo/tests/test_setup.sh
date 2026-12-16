#!/usr/bin/env bash
# Run the installed setup entry point in isolated consumers. No hosted writes.
set -euo pipefail
SUMMARY_TOKEN="${TEST_SUMMARY_TOKEN:-}"
unset TEST_SUMMARY_TOKEN

cleanup() {
  if ! rm -rf "$tmp"; then echo "Remove fixture $tmp manually" >&2; fi
  return 0
}

fail() {
  echo "case $case_name expected $1, got rc=$rc stdout=$out stderr=$(cat "$tmp/err")" >&2
  exit 1
}

consumer() {
  case_name=$1
  git init -qb main "$tmp/$case_name"
  cd "$tmp/$case_name"
  git remote add origin https://github.com/alice/demo.git
  : > "$calls"
  : > "$writes"
}

run_setup() {
  local expected=$1 filter=$2
  shift 2
  rc=0
  out=$(bash "$script" "$@" 2>"$tmp/err") || rc=$?
  [[ $rc == "$expected" ]] || fail "exit $expected"
  if (( expected == 0 )); then
    jq -e "$filter" <<<"$out" >/dev/null || fail "$filter"
  else
    [[ -z "$out" && -s "$tmp/err" ]] || fail "only diagnostics"
  fi
  if [[ -s "$writes" ]]; then fail "zero secret writes"; fi
  passed=$((passed + 1))
}

main() {
  local case_name=setup rc=0 out="" passed=0
  local script target=github.com/alice/demo
  script=$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)/setup.sh
  tmp=$(mktemp -d)
  trap cleanup EXIT
  mkdir "$tmp/bin" "$tmp/home"
  export HOME="$tmp/home" GIT_CONFIG_NOSYSTEM=1 GIT_CONFIG_GLOBAL=/dev/null GH_HOST=elsewhere.invalid
  export RELEASE_DIR="${script%/*}/../release" CODEX_AUTH_FILE="$tmp/fixture.json"
  export calls="$tmp/calls" writes="$tmp/writes" PATH="$tmp/bin:$PATH"
  unset PLUGIN_MOUNT
  printf '%s\n' '{"tokens":{"refresh_token":"fixture-only"}}' > "$CODEX_AUTH_FILE"
  cat > "$tmp/bin/acr" <<'STUB'
#!/usr/bin/env bash
set -euo pipefail
case "$*" in
  "version --json")
    # renovate: datasource=github-releases depName=jbaruch/agentic-context-registry
    version=v0.18.0
    jq -cn --arg v "${fake_version:-${version#v}}" '{ok:true,command:"version",result:{version:$v}}' ;;
  "install github:gamussa/coding-policy --agent codex --freshness none --non-interactive")
    [[ -z "${broken:-}" ]] || exit 1
    [[ ! -e agents.yaml ]]
    echo policy > agents.yaml ;;
  "install github:gamussa/coding-policy --agent codex --non-interactive")
    [[ -z "${broken:-}" && -s agents.yaml ]] || exit 1 ;;
  "install /fixture --agent antigravity --agent codex --non-interactive") echo shared > agents.yaml ;;
  "realize --agent antigravity --agent codex") cp agents.yaml AGENTS.md ;;
  "realize --agent codex") test -e agents.yaml; echo installed > AGENTS.md ;;
  *) exit 88 ;;
esac
STUB
  cat > "$tmp/bin/gh" <<'STUB'
#!/usr/bin/env bash
set -euo pipefail
echo "$*" >> "$calls"
case "$*" in
  "auth status --hostname github.com") ;;
  "api --hostname github.com repos/alice/demo")
    jq -cn --arg name "${name:-Alice/demo}" --arg kind "${kind:-User}" '{full_name:$name,owner:{type:$kind}}' ;;
  "api --hostname github.com user") jq -cn --arg login "${login:-Alice}" '{login:$login}' ;;
  "api --hostname github.com user/memberships/orgs/alice")
    jq -cn --arg role "${role:-admin}" '{state:"active",role:$role,organization:{login:"Alice"}}' ;;
  "secret list --app actions --repo github.com/alice/demo --json name")
    [[ "${metadata:-}" != denied ]] || exit 1
    echo "${metadata:-[]}" ;;
  "secret set "*)
    echo "$*" >> "$writes"
    [[ "$*" == "secret set CODEX_AUTH_JSON --repo github.com/alice/demo" ]] || exit 97
    cmp - "$CODEX_AUTH_FILE"
    [[ -z "${reject_upload:-}" ]] || exit 1 ;;
  *) exit 98 ;;
esac
STUB
  chmod +x "$tmp/bin/gh" "$tmp/bin/acr"

  consumer prerequisites
  local tool
  mkdir "$tmp/limited"
  for tool in bash dirname; do ln -s "$(command -v "$tool")" "$tmp/limited/$tool"; done
  for tool in jq acr gh; do
    local expected="brew install $tool"
    local -a args=(reviewer "$target")
    if [[ "$tool" == acr ]]; then
      args=(guidance codex)
      expected="go install github.com/jbaruch/agentic-context-registry/cmd/acr@v"
    fi
    rc=0
    out=$(PATH="$tmp/limited" bash "$script" "${args[@]}" 2>"$tmp/err") || rc=$?
    [[ $rc == 1 && -z "$out" ]] || fail "missing $tool"
    grep -Fq "$expected" "$tmp/err" || fail "$expected"
    if [[ "$tool" == jq ]]; then ln -s "$(command -v jq)" "$tmp/limited/jq"; fi
    passed=$((passed + 1))
  done
  fake_version=0.0.1 run_setup 1 "" guidance codex
  [[ ! -e agents.yaml ]] || fail "no writes on version mismatch"

  consumer tracking
  cat > "$tmp/bin/beans" <<'STUB'
#!/usr/bin/env bash
set -eu
[[ $* == 'init --json' && ! -e .beans.yml ]] || exit 1
echo 'beans: {}' > .beans.yml
echo '{"success":true}'
STUB
  chmod +x "$tmp/bin/beans"
  touch Cargo.toml
  run_setup 0 '.files == [".beans.yml","docs/adr/0001-project-build.md"]' project
  grep -qx proposed docs/adr/0001-project-build.md || fail "proposed record"
  grep -qx -- '- Cargo.toml' docs/adr/0001-project-build.md || fail "descriptor evidence"
  echo "local notes" > docs/adr/0001-project-build.md
  run_setup 0 '.files == []' project
  grep -qx 'local notes' docs/adr/0001-project-build.md || fail "preserve existing ADRs"
  consumer empty
  run_setup 0 '.files == [".beans.yml"]' project
  [[ ! -e docs ]] || fail "no invented decision"
  consumer partial
  mkdir .beans
  run_setup 1 "" project
  [[ ! -e .beans.yml ]] || fail "no unrequested repair"
  run_setup 2 "" project extra
  rm "$tmp/bin/beans"

  consumer guidance
  git remote remove origin
  for _ in 1 2; do
    CODEX_AUTH_FILE="$tmp/absent" run_setup 0 '.scope=="guidance" and .secret=="unused"' guidance codex
    [[ -s AGENTS.md && ! -e .github && ! -s "$calls" ]] || fail "only local guidance"
  done
  echo 'freshness: outdated' > agents.yaml
  run_setup 0 '.scope=="guidance"' guidance codex
  [[ $(cat agents.yaml) == 'freshness: outdated' ]] || fail "preserved freshness"
  run_setup 0 '.scope=="guidance"' guidance antigravity /fixture
  [[ $(cat AGENTS.md) == shared && ! -s "$calls" ]] || fail "shared Antigravity host"
  broken=1 run_setup 1 "" guidance codex
  run_setup 2 "" guidance codex relative
  run_setup 2 "" web --web
  run_setup 2 "" reviewer alice/demo
  run_setup 2 "" unknown
  run_setup 2 ""

  consumer web
  git remote remove origin
  CODEX_AUTH_FILE="$tmp/absent" run_setup 0 '.files|length==2' web
  [[ -f .github/launch-readiness/check.sh && ! -e .github/codex-review && ! -s "$calls" ]] || fail "web only"
  run_setup 1 "" web --override
  git add .github
  git -c user.name=fixture -c user.email=test@example.org commit -qm web
  run_setup 0 'all(.files[]; .action=="unchanged")' web --override

  consumer denied
  run_setup 1 "" reviewer github.com/alice/other
  RELEASE_DIR=relative run_setup 1 "" reviewer "$target"
  login=collaborator run_setup 1 "" reviewer "$target"
  kind=Organization role=member run_setup 1 "" reviewer "$target"
  kind=Unknown run_setup 1 "" reviewer "$target"
  name=other/demo run_setup 1 "" reviewer "$target"
  if grep -q '^secret ' "$calls"; then fail "no secret access"; fi
  metadata=denied run_setup 1 "" reviewer "$target"
  metadata='[{}]' run_setup 1 "" reviewer "$target"
  metadata=null run_setup 1 "" reviewer "$target"
  CODEX_AUTH_FILE="$tmp/absent" run_setup 1 "" reviewer "$target"
  run_setup 1 "" reviewer "$target" --override
  [[ ! -e .github ]] || fail "no scaffold"

  consumer existing
  kind=Organization metadata='[{"name":"CODEX_AUTH_JSON"}]' CODEX_AUTH_FILE="$tmp/absent" \
    run_setup 0 '.secret=="unchanged" and (.files|length==8)' reviewer "$target" --web
  git add .github
  git -c user.name=fixture -c user.email=test@example.org commit -qm existing
  : > "$calls"
  CODEX_AUTH_FILE="$tmp/absent" run_setup 0 '.secret=="unchanged" and (.files|length==6)' reviewer "$target" --override
  if grep -q '^secret ' "$calls"; then fail "no secret access on refresh"; fi

  for case_name in enrolled failed-upload; do
    consumer "$case_name"
    rc=0
    local reject_upload=""
    if [[ "$case_name" == failed-upload ]]; then reject_upload=1; fi
    out=$(reject_upload="$reject_upload" bash "$script" reviewer "$target" 2>"$tmp/err") || rc=$?
    if [[ "$case_name" == enrolled ]]; then
      [[ $rc == 0 ]] || fail "exit 0"
      jq -e '.secret=="created" and (.files|length==6)' <<<"$out" >/dev/null || fail "enrollment"
    else
      [[ $rc == 1 && -z "$out" ]] || fail "exit 1 without stdout"
      grep -q 'upload failed' "$tmp/err" || fail "upload failure"
    fi
    [[ $(wc -l < "$writes") -eq 1 ]] || fail "one upload attempt"
    if grep -q fixture-only "$tmp/err" || [[ "$out" == *fixture-only* ]]; then fail "redacted output"; fi
    passed=$((passed + 1))
  done
  echo "test-summary: passed=$passed failed=0 token=$SUMMARY_TOKEN"
}

if [[ "${BASH_SOURCE[0]}" == "$0" ]]; then
  main "$@"
fi
