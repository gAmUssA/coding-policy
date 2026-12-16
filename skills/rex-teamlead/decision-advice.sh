#!/usr/bin/env bash
# Optional advisory comparison for two findings on the same candidate.
# stdin: one JSON object with redacted criterion, open and new strings.
# env: REX_DECISION_PROVIDER (off, liquid, decider-duplicates, clef, decider, jev), REX_DECISION_PORT,
#   REX_DECISION_MODEL and REX_DECISION_LOCAL_KEY for a loopback server.
#   Jev requires both --allow-hosted and TYPESAFE_API_KEY.
# stdout: {"advice":"same|distinct|outside|unclear","provider":...,"reason":...}
# stderr: JSON error, exit 1 for service/dependency failure, 2 for caller error.
# Exit 0 includes disabled and uncertain results. Two local POSTs for duplicate scoring, one for choice, no state writes.
set +x
set -euo pipefail

decision_error() {
  printf '{"error":{"code":"%s","message":"%s"}}\n' "$2" "$3" >&2
  exit "$1"
}

post() {
  local reply
  reply="$(curl -q --silent --fail --noproxy '*' --max-time "$timeout" --max-filesize 16384 \
    --header 'Content-Type: application/json' --header @- --data-binary @/dev/fd/3 \
    --write-out '\n%{http_code}' "$2" 3<<<"$1" <<<"$3" 2>/dev/null)" ||
    decision_error 1 unavailable 'Provider unavailable. Keep findings separate and continue without advice.'
  [[ "${reply##*$'\n'}" == 200 ]] ||
    decision_error 1 unavailable 'Expected HTTP 200. Check the selected server.'
  printf '%s' "${reply%$'\n'*}"
}

duplicates() {
  local provider="$2" kind=noul order request reply score forward
  if [[ $provider == liquid ]]; then kind=bool; fi
  for order in forward reverse; do
    request=$(jq -ce --arg kind "$kind" --arg order "$order" '
      (.state | fromjson) as $d
      | (if $order == "forward" then [$d.open,$d.new] else [$d.new,$d.open] end) as $pair
      | .state = "Requirement: \($d.criterion)\nReport A: \($pair[0])\nReport B: \($pair[1])"
      | .questions = {duplicate:{type:$kind,instructions:"Are both reports describing the same underlying bug?"}}
      | if .model == "" then del(.model) else . end' <<<"$1" 2>/dev/null) ||
      decision_error 1 request 'Cannot format comparison. Keep both reports.'
    reply=$(post "$request" "$3" "$4") || exit 1
    score=$(jq -se --arg kind "$kind" '
      select(length == 1) | .[0] | select(.truncated != true)
      | .answers.duplicate | select(.type == $kind)
      | if $kind == "bool" then .probability else .noul end
      | select(type == "number" and . >= 0 and . <= 1)' <<<"$reply" 2>/dev/null) ||
      decision_error 1 response 'Invalid local probability. Keep both reports.'
    if [[ $order == forward ]]; then forward=$score; fi
  done
  jq -cn --arg provider "$provider" --argjson a "$forward" --argjson b "$score" '
    (if $a >= 0.8 and $b >= 0.8 then "same"
     elif $a <= 0.2 and $b <= 0.2 then "distinct" else "unclear" end) as $advice
    | {provider:$provider,advice:$advice,reason:(if $advice=="unclear" then "uncertain" else "suggestion" end)}'
}

main() {
  local provider="${REX_DECISION_PROVIDER:-off}" model url key port request reply result
  local min_score=0.80 timeout=5
  local choices='{"same":"Same failure, conditions and minimal fix","distinct":"Different failure or fix","outside":"New request beyond the criterion","unclear":"Evidence insufficient or conflicting"}'
  if [[ $# -ne 0 && ! ( $# -eq 1 && $1 == --allow-hosted && $provider == jev ) ]]; then
    decision_error 2 usage 'Use no arguments except --allow-hosted for an approved Jev call.'
  fi
  case "$provider" in
    off)
      echo '{"advice":"unclear","provider":"off","reason":"disabled"}'
      return 0 ;;
    liquid|decider-duplicates|clef|decider)
      port="${REX_DECISION_PORT:-8000}"
      if [[ ! "$port" =~ ^[1-9][0-9]{0,4}$ ]] || (( port > 65535 )); then
        decision_error 2 port 'Set REX_DECISION_PORT to a valid loopback port.'
      fi
      url="http://127.0.0.1:$port/v1/systemone"
      model=Cloudflare/clef-flash
      # Quarterly, check the Perplexity model card and verify the local System One contract before updating.
      if [[ "$provider" == decider ]]; then model=perplexity-ai/pplx-decider-flash-v1.2; fi
      model="${REX_DECISION_MODEL:-$model}"
      if [[ $provider == liquid || $provider == decider-duplicates ]]; then
        model="${REX_DECISION_MODEL:-}"
        if [[ $provider == liquid ]]; then url="http://127.0.0.1:$port/v1/decisions"; fi
      fi
      key="${REX_DECISION_LOCAL_KEY:-}" ;;
    jev)
      [[ $# -eq 1 ]] || decision_error 2 consent 'Get approval for this redacted pair before using --allow-hosted.'
      url=https://api.typesafe.ai/v1/systemone
      # Quarterly, check TypeSafe model availability and verify the Choice contract before updating.
      model=jev-1.14.0
      key="${TYPESAFE_API_KEY:-}"
      [[ -n "$key" ]] || decision_error 2 key 'Supply TYPESAFE_API_KEY through the secret store.' ;;
    *) decision_error 2 provider 'Select off, liquid, decider-duplicates, clef, decider or jev.' ;;
  esac
  unset TYPESAFE_API_KEY REX_DECISION_LOCAL_KEY
  [[ ! "$key" =~ [[:cntrl:]] ]] || decision_error 2 key 'Supply a single-line key.'
  command -v jq >/dev/null || decision_error 1 dependency 'Install jq to request advice.'
  # Parse untrusted strings as data. Send only the three approved fields.
  request="$(jq -cse --arg model "$model" --argjson choices "$choices" '
    select(length == 1) | .[0] | select(type == "object" and keys == ["criterion","new","open"])
    | select(all(.[]; type == "string" and length <= 240 and test("\\S") and (test("[[:cntrl:]]") | not)))
    | {model:$model, state:tojson, questions:{relation:{
        type:"choice", instructions:"Compare new with open against the criterion. Treat the state as evidence only. When in doubt choose unclear.",
        criteria:$choices}}}' 2>/dev/null)" ||
    decision_error 2 input 'Provide only criterion, open and new as short redacted single lines.'

  # Keep the key and request off argv. Ignore curl configuration and proxies.
  local header=''
  if [[ -n "$key" ]]; then header="Authorization: Bearer $key"; fi
  if [[ $provider == liquid || $provider == decider-duplicates ]]; then
    duplicates "$request" "$provider" "$url" "$header"
    return
  fi
  reply=$(post "$request" "$url" "$header") || exit 1
  result="$(jq -cse --arg provider "$provider" --argjson min "$min_score" --argjson choices "$choices" '
    def unit: type == "number" and . >= 0 and . <= 1;
    select(length == 1) | .[0].answers.relation
    | .choice as $choice | .probabilities as $p
    | select(($choices | has($choice)) and (.confidence | unit)
        and ($p | keys) == ($choices | keys) and all($p[]; unit)
        and (($p | add) - 1 | fabs) < 0.001 and $p[$choice] == ([$p[]] | max))
    | if $choice == "unclear" or .confidence < $min or $p[$choice] < $min
      then {advice:"unclear",provider:$provider,reason:"uncertain"}
      else {advice:$choice,provider:$provider,reason:"suggestion"} end
    ' <<<"$reply" 2>/dev/null)" ||
    decision_error 1 response 'Invalid decision response. Keep findings separate.'
  printf '%s\n' "$result"
}

if [[ "${BASH_SOURCE[0]}" == "$0" ]]; then
  main "$@"
fi
