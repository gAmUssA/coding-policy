#!/usr/bin/env bash
# Usage: verify-merge-ci.sh OWNER REPO PR HEAD BASE
# Requires the fetched commit and first parent in the consumer repo, git, gh, jq and Ruby 2.6+ with standard YAML and JSON.
# Read-only gh queries and watches. stdout: {base,merge_sha,runs:[database ids]}.
# Exit 0 confirmed, 1 unknown or unsuccessful, 2 misuse. Diagnostics on stderr.
set -euo pipefail

# Work from the merged tree. Unsupported filter syntax is unknown evidence.
push_workflows() {
  local sha=$1 base=$2 files changes path selected
  files=$(git ls-tree --full-tree -r -z --name-only "$sha" -- .github/workflows |
    jq -Rs 'split("\u0000") | map(select(test("^\\.github/workflows/[^/]+\\.ya?ml$")))') || return 1
  [[ $files != '[]' ]] || return 0
  changes=$(git diff --no-renames --name-only -z "$sha^1" "$sha" -- |
    jq -Rs 'split("\u0000") | map(select(length>0))') || return 1
  files=$(jq -r '.[] | if test("[[:cntrl:]]|/[-]") then error("unsupported workflow filename") else . end' <<<"$files") || return 1
  while IFS= read -r path; do
    # Psych reads an unquoted on key as boolean true. Never construct YAML objects.
    selected=$({
      printf '%s\n' "$changes"
      git cat-file blob "$sha:$path" |
        ruby --disable-gems -ryaml -rjson -e 'doc = YAML.safe_load(STDIN.read); puts JSON.generate(doc.fetch("on") { doc.fetch(true) })'
    } | jq -sr --arg base "$base" '
        .[0] as $changes |
        def matches($value):
          if type != "array" or length == 0 then error("expected a filter list") else
            reduce .[] as $p (false;
              ($p | ltrimstr("!")) as $pattern |
              if ($pattern | test("^[a-zA-Z0-9_./@ *-]+$") | not) then error("unsupported push filter")
              else
                ($pattern | split("**/") | map(split("**") | map(split("*") |
                  map(split(".") | join("\\.")) | join("[^/]*")) | join(".*")) |
                  join("(.*/)?")) as $regex |
                if $value | test("^" + $regex + "$") then ($p | startswith("!") | not)
                else . end
              end)
          end;
        def applies($key; $value):
          if has($key) then .[$key] | matches($value)
          elif has($key+"-ignore") then .[$key+"-ignore"] | matches($value) | not
          else true end;
        def push:
          if type=="string" then .=="push"
          elif type=="array" then index("push")!=null
          elif type!="object" then error("missing workflow trigger")
          elif has("push") then
            .push | if .==null then true
            elif (has("tags") or has("tags-ignore")) and (has("branches") or has("branches-ignore") | not) then false
            elif (applies("branches"; $base) | not) then false
            elif has("paths") or has("paths-ignore") then
              . as $filters | any($changes[]; . as $path | $filters | applies("paths"; $path))
            else true end
          else false end;
        if length==2 then .[1] | push else error("expected one workflow") end') ||
      { echo "error: cannot evaluate $path at $sha — check the workflow filters and Ruby YAML/JSON support" >&2; return 1; }
    if [[ $selected == true ]]; then printf '%s\n' "${path##*/}"; fi
  done <<<"$files"
}

main() {
  if (( $# != 5 )) || [[ -z $1 || -z $2 || ! $3 =~ ^[1-9][0-9]*$ || ! $4 =~ ^[0-9a-f]{40}$ || -z $5 ]]; then
    echo "usage: $0 OWNER REPO PR HEAD BASE" >&2
    return 2
  fi
  local owner=$1 repo=$2 pr=$3 head=$4 base=$5 target="github.com/$1/$2"
  local workflows workflow dir data sha run id conclusion runs='[]'
  dir=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd) ||
    { echo "error: cannot locate release scripts — verify the installation" >&2; return 1; }
  data=$(gh pr view "$pr" --repo "$target" --json state,headRefOid,baseRefName,mergeCommit) ||
    { echo "error: cannot read PR $pr from $target — check gh access and retry" >&2; return 1; }
  if ! sha=$(jq -er --arg base "$base" --arg head "$head" '
    select(.state=="MERGED" and .baseRefName==$base and .headRefOid==$head)
    | .mergeCommit.oid | strings | select(test("^[0-9a-f]{40}$"))' <<<"$data"); then
    echo "error: cannot confirm PR $pr merged $head into $base — inspect the PR before cleanup" >&2
    return 1
  fi
  workflows=$(push_workflows "$sha" "$base") ||
    { echo "error: cannot discover push workflows — fetch $sha and its first parent and check the workflow filters" >&2; return 1; }
  while IFS= read -r workflow; do
    [[ -n $workflow ]] || continue
    run=$(bash "$dir/resolve-publish-run.sh" "$owner" "$repo" "$sha" "$workflow" "$base") || return 1
    id=$(jq -er '.database_id | numbers' <<<"$run") ||
      { echo "error: invalid resolver output for $workflow — inspect the run for $sha" >&2; return 1; }
    gh run watch "$id" --repo "$target" >&2 ||
      { echo "error: watch failed for $workflow run $id — retry verification" >&2; return 1; }
    conclusion=$(gh run view "$id" --repo "$target" --json conclusion --jq '.conclusion') ||
      { echo "error: cannot read $workflow run $id — retry verification" >&2; return 1; }
    if [[ $conclusion != success ]]; then
      echo "error: $workflow run $id for $sha on $base ended in ${conclusion:-unknown} — inspect its logs" >&2
      return 1
    fi
    runs=$(jq -c --argjson id "$id" '. + [$id]' <<<"$runs") ||
      { echo "error: failed to record run $id — verify jq and retry" >&2; return 1; }
  done <<<"$workflows"
  jq -cn --arg base "$base" --arg sha "$sha" --argjson runs "$runs" \
    '{base:$base,merge_sha:$sha,runs:$runs}'
}

if [[ "${BASH_SOURCE[0]}" == "$0" ]]; then main "$@"; fi
