#!/usr/bin/env bash
# Apply one requested scope in the consumer root, without committing or pushing.
# Usage: setup.sh guidance AGENT [ABSOLUTE_PACKAGE_PATH]
#        setup.sh project (initialize tracking and propose a build ADR)
#        setup.sh web [--override]
#        setup.sh reviewer github.com/OWNER/REPO [--override] [--web]
# Antigravity requires Codex plus sharedSkills in agents.yaml.
# Guidance installs and realizes coding-policy via ACR. Web writes only its two files.
# Reviewer requires RELEASE_DIR (absolute installed release skill directory).
# Only new enrollment in the signed-in user's namespace or an administered org
# may seed a missing repository secret from CODEX_AUTH_FILE (~/.codex/auth.json).
# --override refreshes installed files without provisioning secrets.
# Out: JSON {scope,secret,files} with scaffold actions. Diagnostics on stderr.
# Exit: 0 applied or unchanged, 1 failed check or operation, 2 invalid usage.
set -euo pipefail

usage() {
  echo "usage: setup.sh guidance AGENT [ABSOLUTE_PACKAGE_PATH] | project | web [--override] | reviewer github.com/OWNER/REPO [--override] [--web]" >&2
  exit 2
}

fail() {
  echo "setup: $1" >&2
  exit 1
}

authorize_reviewer() {
  local target="$1" origin repo owner kind
  [[ "${RELEASE_DIR:-}" == /* ]] || fail "Set RELEASE_DIR to the absolute release skill directory."
  origin=$(bash "$RELEASE_DIR/origin-repo.sh") || fail "Fix origin before enrolling a reviewer."
  repo=$(jq -er --arg target "$target" '
    select((.target | ascii_downcase) == ($target | ascii_downcase)) | .repo
  ' <<<"$origin") || fail "The requested repository differs from origin. Check the checkout and target."
  owner=${repo%%/*}
  kind=$(gh api --hostname github.com "repos/$repo" | jq -er --arg repo "$repo" '
    select((.full_name | ascii_downcase) == ($repo | ascii_downcase)) | .owner.type
  ') || fail "Cannot confirm the canonical repository. Check for a rename or transfer."
  case "$kind" in
    User)
      gh api --hostname github.com user | jq -e --arg owner "$owner" '
        (.login | ascii_downcase) == ($owner | ascii_downcase)' >/dev/null \
        || fail "Sign in as the namespace owner or have the owner enroll the reviewer."
      ;;
    Organization)
      gh api --hostname github.com "user/memberships/orgs/$owner" | jq -e --arg owner "$owner" '
        .state == "active" and .role == "admin" and
        (.organization.login | ascii_downcase) == ($owner | ascii_downcase)' >/dev/null \
        || fail "Have an active organization admin enroll the reviewer."
      ;;
    *) fail "Unknown owner type. Verify ownership on github.com." ;;
  esac
}

check_acr() {
  local version install
  # renovate: datasource=github-releases depName=jbaruch/agentic-context-registry
  version=v0.18.0
  install="go install github.com/jbaruch/agentic-context-registry/cmd/acr@$version"
  command -v acr >/dev/null || fail "Missing acr. Run '$install' and put the Go bin directory on PATH."
  acr version --json | jq -e --arg version "$version" '
    .ok == true and .command == "version" and
    (.result.version | ltrimstr("v")) == ($version | ltrimstr("v"))' >/dev/null \
    || fail "Select acr $version on PATH or run '$install'."
}

# Only name tools evidenced by conventional build descriptors. A human
# confirms the choice and adds project-specific tradeoffs before acceptance.
start_project() {
  local root file adr=docs/adr/0001-project-build.md evidence="" date
  root=$(git rev-parse --show-toplevel) || fail "Run project setup in a Git repository."
  [[ "$root" -ef . ]] || fail "Run project setup from the repository root."
  command -v beans >/dev/null || fail "Install Beans with 'brew install --cask hmans/beans/beans' on macOS."
  if [[ ! -e .beans.yml && ! -L .beans.yml ]]; then
    [[ ! -e .beans && ! -L .beans ]] || fail "Restore .beans.yml for the existing .beans directory."
    beans init --json | jq -e '.success == true' >/dev/null || fail "Inspect the Beans initialization error."
    files='[".beans.yml"]'
  fi
  [[ -f .beans.yml && ! -L .beans.yml ]] || fail "Check .beans.yml before continuing."
  if [[ -L docs || -e docs/adr || -L docs/adr || -e docs/decisions || -e adr || -e doc/adr || -e .adr-dir ]]; then
    echo "Keep the existing ADR convention. Review design choices in the onboarding skill." >&2
    return 0
  fi
  for file in Cargo.toml go.mod pyproject.toml package.json pom.xml build.gradle build.gradle.kts Package.swift Makefile; do
    if [[ -f "$file" && ! -L "$file" ]]; then evidence+="- $file"$'\n'; fi
  done
  if [[ -z "$evidence" ]]; then
    echo "No supported build descriptor. Ask for the build decision before writing an ADR." >&2
    return 0
  fi
  date=$(date -u +%F) || fail "Check the system date."
  { mkdir -p docs && mkdir docs/adr; } || fail "Cannot create docs/adr. Inspect the existing documentation."
  (set -C; cat >"$adr" <<EOF
# Keep the current project build

## Status

proposed

## Date

$date

## Context

Onboarding found the following build descriptors in the project root.

${evidence}
We can keep these entry points or replace them with a different build.

## Decision

Keep the existing build entry points while confirming their responsibilities with the maintainer.

## Consequences

Existing build commands remain available. Confirm which descriptors drive CI and which serve supporting tools before accepting this record.
EOF
  ) || fail "Check permissions on $adr and inspect partial files."
  files=$(jq -c --arg file "$adr" '. + [$file]' <<<"$files") || fail "Cannot report created files."
}

main() {
  local scope="${1:-}" dir target="" secret=unused files='[]' result override=0
  local -a flags=() checks=()
  local arg
  local -a adapters freshness=()
  [[ -n "$scope" ]] || usage
  shift
  dir=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd) || fail "Restore the onboard-repo directory."
  command -v jq >/dev/null || fail "Missing jq. Run 'brew install jq' on macOS or 'apt install jq' on Debian/Ubuntu."
  case "$scope" in
    project)
      [[ $# == 0 ]] || usage
      start_project
      ;;
    guidance)
      [[ $# == 1 || ( $# == 2 && "$2" == /* ) ]] || usage
      check_acr
      adapters=(--agent "$1")
      if [[ "$1" == antigravity ]]; then adapters+=(--agent codex); fi
      if [[ ! -e agents.yaml ]]; then freshness=(--freshness none); fi
      acr install "${2:-github:gamussa/coding-policy}" "${adapters[@]}" "${freshness[@]+"${freshness[@]}"}" --non-interactive >&2 \
        || fail "Check the ACR source and agent, then retry installation."
      acr realize "${adapters[@]}" >&2 || fail "Resolve the ACR realization failure, then retry."
      ;;
    reviewer|web)
      if [[ "$scope" == web ]]; then
        flags+=(--web-only)
      else
        [[ "${1:-}" == github.com/*/* ]] || usage
        target=$1
        shift
      fi
      for arg in "$@"; do
        case "$arg" in
          --override) override=1 ;;
          --web) [[ "$scope" == reviewer ]] || usage ;;
          *) usage ;;
        esac
        flags+=("$arg")
      done
      if [[ "$scope" == reviewer ]]; then
        command -v gh >/dev/null || fail "Missing gh. Run 'brew install gh' on macOS or 'apt install gh' on Debian/Ubuntu."
        authorize_reviewer "$target"
        if (( override )); then
          [[ -f .github/workflows/review-codex.yml ]] || fail "No reviewer to refresh. Request enrollment first."
          secret=unchanged
        else
          secret=$(gh secret list --app actions --repo "$target" --json name | jq -ers '
            if length != 1 or (.[0] | type != "array") or
              (.[0] | any(.[]; (.name | type != "string") or .name == ""))
            then error("invalid secret metadata")
            elif .[0] | any(.[]; (.name | ascii_upcase) == "CODEX_AUTH_JSON")
            then "unchanged" else "missing" end') \
            || fail "Cannot verify repository secrets. Check Actions access and retry."
          if [[ "$secret" == unchanged ]]; then checks+=(--existing-secret); fi
        fi
      fi
      result=$(bash "$dir/preflight.sh" "${flags[@]+"${flags[@]}"}" "${checks[@]+"${checks[@]}"}") \
        || fail "Resolve preflight failures before retrying. $result"
      jq -er 'select(.ok == true) | .warnings | map(.reason) | join("\n")' <<<"$result" >&2 \
        || fail "Check preflight output."
      files=$(bash "$dir/scaffold.sh" "${flags[@]+"${flags[@]}"}" | jq -ec '.files | select(length > 0)') \
        || fail "Inspect the scaffold diagnostics and retry."
      if [[ "$secret" == missing ]]; then
        GH_DEBUG='' gh secret set CODEX_AUTH_JSON --repo "$target" < "${CODEX_AUTH_FILE:-$HOME/.codex/auth.json}" >/dev/null 2>&1 \
          || fail "Files created but secret upload failed. Resolve Actions access and provision the secret before shipping."
        secret=created
      fi
      ;;
    *) usage ;;
  esac
  jq -cn --arg scope "$scope" --arg secret "$secret" --argjson files "$files" \
    '{scope:$scope,secret:$secret,files:$files}'
}

if [[ "${BASH_SOURCE[0]}" == "$0" ]]; then
  main "$@"
fi
