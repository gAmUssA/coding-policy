#!/usr/bin/env bash
# Run the CLI with curl replaced at the transport boundary. System One choice
# contract from https://docs.typesafe.ai/primitives/choice and mlx-decision's SERVER.md.
set -euo pipefail
summary_token="${TEST_SUMMARY_TOKEN:-}"
unset TEST_SUMMARY_TOKEN

run_case() {
  local expected="$1" value="$2" rc=0
  shift 2
  : > "$tmp/calls"
  env -i PATH="$tmp:$PATH" FIXTURE="$tmp" REX_DECISION_PROVIDER="$provider" \
    REX_DECISION_PORT="$port" TYPESAFE_API_KEY="$hosted" REX_DECISION_LOCAL_KEY="$local_key" \
    REX_DECISION_MODEL="$model" REPLY_CODE="$http" \
    bash "$script" "$@" <<<"$pair" >"$tmp/out" 2>"$tmp/err" || rc=$?
  if [[ $rc -ne $expected ]] || grep -Eq 'fixture-key|PRIVATE' "$tmp/out" "$tmp/err"; then
    echo "unexpected status or disclosure in $provider case $value (exit $rc)" >&2
    exit 1
  fi
  if (( rc == 0 )); then
    [[ ! -s "$tmp/err" ]]
    jq -se --arg advice "$value" --arg provider "$provider" \
      'length == 1 and .[0].advice == $advice and .[0].provider == $provider' "$tmp/out" >/dev/null
  else
    [[ ! -s "$tmp/out" ]]
    jq -se --arg code "$value" 'length == 1 and .[0].error.code == $code' "$tmp/err" >/dev/null
  fi
  if [[ "$rc" == 2 || "$provider" == off ]]; then
    [[ ! -s "$tmp/calls" ]]
  elif [[ $rc == 0 && ( $provider == liquid || $provider == decider-duplicates ) ]]; then
    [[ "$(cat "$tmp/calls")" == $'call\ncall' ]]
  else
    [[ "$(cat "$tmp/calls")" == call ]]
  fi
  passed=$((passed + 1))
}

main() {
  local script provider port=8000 model='' local_key='' hosted="hosted-fixture-key" http=200 passed=0
  local sample='{"criterion":"Save","open":"PRIVATE edit lost","new":"Reload lost edit"}' pair
  script="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)/decision-advice.sh"
  tmp="$(mktemp -d)"
  trap 'rm -rf "$tmp"' EXIT
  cat >"$tmp/curl" <<'MOCK'
#!/usr/bin/env bash
set -euo pipefail
echo call >>"$FIXTURE/calls"
[[ "$1" == -q && "$*" == *"--noproxy * --max-time 5"* && "$*" != *fixture-key* && "$*" != *PRIVATE* ]]
[[ "$*" == *"--header @- --data-binary @/dev/fd/3"* && "$*" != *--location* ]]
[[ -z "${TYPESAFE_API_KEY+x}${REX_DECISION_LOCAL_KEY+x}" ]]
printf '%s\n' "${!#}" >"$FIXTURE/url"
cat >"$FIXTURE/header"
cat <&3 >"$FIXTURE/body"
if [[ "$REPLY_CODE" == timeout ]]; then echo 'PRIVATE' >&2; exit 28; fi
if [[ $(wc -l <"$FIXTURE/calls") -eq 2 && -f "$FIXTURE/reverse" ]]; then
  cat "$FIXTURE/reverse"
else
  cat "$FIXTURE/answer"
fi
printf '\n%s' "$REPLY_CODE"
MOCK
  chmod +x "$tmp/curl"
  local answer='{"answers":{"relation":{"choice":"same","confidence":0.94,"probabilities":{"same":0.97,"distinct":0.01,"outside":0.01,"unclear":0.01}}}}'
  echo "$answer" >"$tmp/answer"
  pair="$sample"
  provider=off
  run_case 0 unclear
  local rc=0
  PATH="$tmp" REX_DECISION_PROVIDER=clef /bin/bash "$script" <<<"$pair" >"$tmp/out" 2>"$tmp/err" || rc=$?
  [[ $rc -eq 1 && ! -s "$tmp/out" && ! -s "$tmp/calls" ]]
  jq -e '.error.code == "dependency"' "$tmp/err" >/dev/null
  passed=$((passed + 1))
  provider=unknown
  run_case 2 provider
  provider=clef
  run_case 2 usage --allow-hosted
  run_case 0 same
  [[ "$(cat "$tmp/url")" == http://127.0.0.1:8000/v1/systemone && -z "$(cat "$tmp/header")" ]]
  jq -e --argjson pair "$sample" '.model == "Cloudflare/clef-flash" and (.state|fromjson) == $pair
    and (.questions|keys) == ["relation"] and .questions.relation.type == "choice"
    and (.questions.relation.criteria|keys) == ["distinct","outside","same","unclear"]' "$tmp/body" >/dev/null
  provider=decider
  local_key="local-fixture-key"
  port=8123
  run_case 0 same
  [[ "$(cat "$tmp/url")" == http://127.0.0.1:8123/v1/systemone ]]
  [[ "$(cat "$tmp/header")" == "Authorization: Bearer local-fixture-key" ]]
  jq -e '.model == "perplexity-ai/pplx-decider-flash-v1.2"' "$tmp/body" >/dev/null
  model=local-alias
  run_case 0 same
  jq -e '.model == "local-alias"' "$tmp/body" >/dev/null
  for port in 0 65536 '8000@example.org'; do run_case 2 port; done
  port=8000
  for pair in '{}' 'null' "$sample$sample" '{"criterion":"c","open":"","new":"a"}' \
      '{"criterion":"c","open":"o","new":"a","log":"raw"}' 'PRIVATE'; do run_case 2 input; done
  pair="$sample"
  http="timeout"
  run_case 1 unavailable
  http=302
  run_case 1 unavailable
  http=200
  for bad in 'null' 'PRIVATE' "$answer$answer" "${answer/same/invented}" "${answer/0.94/2}" \
    "${answer/0.97/0.30}" "${answer/0.01/-0.01}"; do
    echo "$bad" >"$tmp/answer"
    run_case 1 response
  done
  echo "${answer/0.94/0.2}" >"$tmp/answer"
  run_case 0 unclear
  jq '.answers.relation.probabilities |= (.same=0.55 | .distinct=0.43)' <<<"$answer" >"$tmp/answer"
  run_case 0 unclear
  jq '.answers.relation.choice="distinct"' <<<"$answer" >"$tmp/answer"
  run_case 1 response
  for label in distinct outside unclear; do
    jq --arg label "$label" '.answers.relation |= (.choice=$label | .probabilities.same=0.01 | .probabilities[$label]=0.97)' \
      <<<"$answer" >"$tmp/answer"
    run_case 0 "$label"
  done
  model=""
  provider=liquid
  echo '{"answers":{"duplicate":{"type":"bool","probability":0.8}}}' >"$tmp/answer"
  run_case 0 same
  [[ $(cat "$tmp/url") == http://127.0.0.1:8000/v1/decisions ]]
  jq -e '.questions.duplicate.type=="bool" and (has("model")|not) and
    .state=="Requirement: Save\nReport A: Reload lost edit\nReport B: PRIVATE edit lost"' "$tmp/body" >/dev/null
  echo '{"answers":{"duplicate":{"type":"bool","probability":0.1}}}' >"$tmp/reverse"
  run_case 0 unclear
  rm "$tmp/reverse"
  provider=decider-duplicates
  run_case 1 response
  echo '{"answers":{"duplicate":{"type":"noul","noul":0.2}}}' >"$tmp/answer"
  run_case 0 distinct
  [[ $(cat "$tmp/url") == http://127.0.0.1:8000/v1/systemone ]]
  echo '{"answers":{"duplicate":{"type":"noul","noul":1.1}}}' >"$tmp/answer"
  run_case 1 response
  http="timeout"
  run_case 1 unavailable
  http=200
  provider=jev
  run_case 2 consent
  hosted=''
  run_case 2 key --allow-hosted
  hosted=$'bad\nheader'
  run_case 2 key --allow-hosted
  hosted="hosted-fixture-key"
  echo "$answer" >"$tmp/answer"
  run_case 0 same --allow-hosted
  [[ "$(cat "$tmp/url")" == https://api.typesafe.ai/v1/systemone ]]
  [[ "$(cat "$tmp/header")" == "Authorization: Bearer hosted-fixture-key" ]]
  jq -e '.model == "jev-1.14.0"' "$tmp/body" >/dev/null
  printf 'test-summary: passed=%s failed=0 token=%s\n' "$passed" "$summary_token"
}

if [[ "${BASH_SOURCE[0]}" == "$0" ]]; then
  main "$@"
fi
