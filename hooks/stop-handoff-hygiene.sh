#!/usr/bin/env bash
# Flag leftover local hygiene before the agent hands off (a Stop gate).
#
# A Claude Code `Stop` hook: at handoff it runs deterministic, universal
# git-hygiene checks and, when it finds clearly-actionable leftovers, blocks the
# stop once with an actionable reason so the agent can clean up. We hand-cleaned
# exactly this mess in real sessions — stray merged-and-remote-deleted local
# branches and an abandoned worktree. This mechanizes the pre-handoff cleanup
# rules/language-diagnostics.md endorses ("a Stop or pre-handoff hook running the
# gate mechanizes this") and complements the fleet-wide delete_branch_on_merge
# (that auto-cleans REMOTE branches; this covers the LOCAL branches/worktrees it
# never touches).
#
# Why nativeHooks (not the portable `hooks` tier): blocking a stop is an
# agent-specific contract with no portable consensus form — the `hooks` tier
# wraps the script in `tessl hook run`, which translates `additionalContext`
# (informational), not a stop-block. nativeHooks writes the entry raw to each
# agent's native config, so the agent reads the script's `{"decision":"block"}`
# directly. Claude Code and Codex share the same Stop contract (decision/reason/
# stop_hook_active), so the SAME script is dual-wired. The two entries differ in
# shape by necessity: Claude Code's config takes command + args[], Codex's takes
# a single command string (its config has no args field), so nativeHooks.codex
# uses `bash "<path>"` as one string. Verified by installing into scratch
# consumers and inspecting .claude/settings.json and .codex/config.toml.
#
# Blocking findings (gate the stop, once):
#   - Leftover local branches whose upstream is gone (merged then remote-deleted).
#   - Orphaned linked worktrees: clean AND either the branch's upstream is gone,
#     or the tree holds nothing the default branch does not already have. The
#     upstream test alone saw only worktrees whose branch had been pushed, so
#     every review, test and judge seat -- which pin a tip and report to a file,
#     and never push -- was invisible to it (#433). Detached worktrees are read
#     the same way, against their HEAD.
#   - Diagnostics findings in the CHANGED set only (uncommitted .sh/.py/.rs):
#     lint the .sh with shellcheck at warning severity and above (info/style
#     notes are report-only), the .py with pyright. Skipped when nothing
#     lintable changed, so a clean handoff costs nothing. An absent engine is
#     blocking (the gate can't clear findings without it) — install and re-check.
#     Inlined here rather than delegated to scripts/run-diagnostics.sh, which the
#     Tessl packer does not ship (only rules/, skills/, hooks/ surfaces publish).
#     Python uses the first executable interpreter in VIRTUAL_ENV, the repo's
#     .venv, then venv, and passes it as --pythonpath. Prefer that environment's
#     pyright when installed; otherwise use PATH. With no environment, retain
#     Pyright's own configuration/default interpreter resolution. Import errors
#     remain blocking; an environment correction never suppresses diagnostics.
#     STOP_HYGIENE_RUST=1, the operator's statement that the repository is trusted, puts the crate of
#     each changed .rs file's nearest Cargo.toml through `cargo fmt --check` and `cargo clippy --all-targets
#     --locked -- -D warnings`. Both can run repository-controlled code (cargo aliases, build scripts,
#     toolchain paths), so without the opt-in a changed .rs file is reported on stderr and left to CI.
#     Each cargo call runs in the crate's directory with RUSTUP_AUTO_INSTALL=0 under hooks/bounded-run.sh,
#     within RUST_CALL_BUDGET_SEC each and RUST_TOTAL_BUDGET_SEC together; a missed deadline is a note.
# Report-only (never blocks on its own): a dirty working tree — often intentional
#   work-in-progress, surfaced to the user but not trapped.
#
# Loop-safe: reads `stop_hook_active` from stdin and allows immediately when set,
# so it blocks at most once per handoff chain — never traps the agent in a loop.
# Fail-open: any inability to evaluate (no jq, not a git repo, parse failure)
# allows the stop. A hygiene nudge must never wedge a handoff.
#
# Contract:
#   stdin : Claude Code Stop JSON. Only `.stop_hook_active` is read.
#   stdout: on a block, one JSON object {"decision":"block","reason":"<text>"};
#           otherwise nothing.
#   exit  : always 0 (block is expressed in stdout JSON, never via exit code).
#           Best-effort failures warn to stderr and allow the stop; report-only
#           findings (dirty tree, shellcheck info/style notes) go to stderr too.
#   state : none written. Every check reads live git state; the orphaned-worktree check also reads
#           the Rex team records as hints, each worker verified against the live Rex server
#           (skills/rex-teamlead/state-schema.md Worktree Reader).
set -euo pipefail

warn() { printf 'stop-handoff-hygiene: %s\n' "$1" >&2; }

# Membership test without associative arrays (macOS ships bash 3.2).
in_list() { # <needle> <haystack...>
  local needle="$1" x; shift
  for x in "$@"; do [[ "$x" == "$needle" ]] && return 0; done
  return 1
}

# Cleanup belongs to the lead; worker diagnostics still gate their own files.
is_rex_worker() {
  [[ -n "${REX_TEAM_TASK:-}" ]]
}

# The one task-record schema_version this reader accepts (skills/rex-teamlead/state-schema.md Worktree Reader);
# an older or newer record is no usable state and is never migrated here.
LIVE_RECORD_SCHEMA=15
# Seconds each `rex` call may take before the hook reads Rex as unreadable (STOP_HYGIENE_REX_BUDGET_SEC overrides, for tests).
REX_CALL_BUDGET_SEC="${STOP_HYGIENE_REX_BUDGET_SEC:-5}"
HOOK_DIR="${STOP_HYGIENE_HOOK_DIR:-${BASH_SOURCE[0]%/*}}"
[[ "$HOOK_DIR" != "${BASH_SOURCE[0]}" ]] || HOOK_DIR="."
if ! HOOK_DIR="$(cd "$HOOK_DIR" && pwd)"; then
  warn "cannot resolve the hook's own directory — the stop is allowed; reinstall the plugin if this repeats"
  exit 0
fi
# Seconds each cargo call may take, and all of them together; the kill grace adds a few seconds, so the
# hook's host (60 s) is not reached in the normal case
# (STOP_HYGIENE_RUST_BUDGET_SEC and STOP_HYGIENE_RUST_TOTAL_SEC override, for tests).
RUST_CALL_BUDGET_SEC="${STOP_HYGIENE_RUST_BUDGET_SEC:-15}"
RUST_TOTAL_BUDGET_SEC="${STOP_HYGIENE_RUST_TOTAL_SEC:-25}"

# bounded_rex <rex args...>: rex under a deadline; 124 is the deadline, any other status is rex's own.
bounded_rex() {
  bash "${HOOK_DIR}/bounded-run.sh" "$REX_CALL_BUDGET_SEC" rex "$@" </dev/null 2>/dev/null
}

# One Rex answer per run: the session list, and the block list of each session asked about.
rex_ls_json=""; rex_ls_done=0
rex_block_sessions=(); rex_block_answers=()

# rex_block_live <session> <block>: 0 live, 1 gone, 2 unknown. Gone only on a well-formed answer that omits it.
rex_block_live() {
  local session="$1" block="$2" out verdict i answer=""
  command -v rex >/dev/null 2>&1 || return 2
  if (( rex_ls_done == 0 )); then
    rex_ls_json="$(bounded_rex ls --json)" || return 2
    rex_ls_done=1
  fi
  verdict="$(jq -r --arg s "$session" '
    if (.sessions | type) == "array" and all(.sessions[]; type == "object" and (.session_id | type) == "string")
    then (if any(.sessions[]; .session_id == $s) then "yes" else "no" end) else "bad" end' <<< "$rex_ls_json" 2>/dev/null)" || return 2
  [[ "$verdict" != "no" ]] || return 1
  [[ "$verdict" == "yes" ]] || return 2
  for (( i = 0; i < ${#rex_block_sessions[@]}; i++ )); do
    [[ "${rex_block_sessions[$i]}" == "$session" ]] && answer="${rex_block_answers[$i]}"
  done
  if [[ -z "$answer" ]]; then
    out="$(bounded_rex "do" -s "$session" -e 'return rex.session.list_blocks{}')" || return 2
    rex_block_sessions+=("$session"); rex_block_answers+=("$out"); answer="$out"
  fi
  verdict="$(jq -r --arg b "$block" '
    if (.blocks | type) == "array" and all(.blocks[]; type == "object" and (.block_id | type) == "string")
    then (if any(.blocks[]; .block_id == $b) then "yes" else "no" end) else "bad" end' <<< "$answer" 2>/dev/null)" || return 2
  [[ "$verdict" != "no" ]] || return 1
  [[ "$verdict" == "yes" ]] || return 2
  return 0
}

# Prints "<resolved worktree>\t<task>\t<role>" per worker whose block Rex still shows; never writes.
# Returns 1, after a warning, when the directory, a record or Rex cannot be trusted.
collect_live_worktrees() {
  local home="${REX_TEAM_HOME:-${HOME:-}/.rex-team}" files f rc=0 out path resolved task role session block
  [[ -d "$home" ]] || return 0
  files="$(find -H "$home" -maxdepth 1 -name '*.json' 2>/dev/null)" || rc=$?
  if (( rc != 0 )); then
    warn "could not list the Rex team records in ${home} — restore access to that directory and stop again; until then live worker worktrees are unknown, so none is offered for removal"
    return 1
  fi
  while IFS= read -r f; do
    [[ -n "$f" ]] || continue
    if [[ -L "$f" || ! -f "$f" ]]; then
      warn "the Rex team record ${f} is a symlink or not a regular file — replace it with the real record or remove it, then stop again; until then live worker worktrees are unknown, so none is offered for removal"
      return 1
    fi
    rc=0
    out="$(jq -n -r --stream --argjson want "$LIVE_RECORD_SCHEMA" '
      def absolute: type == "string" and startswith("/");
      def named: type == "string" and length > 0;
      # Each value yields one leaf event at its path, or one closing event at its path plus its last child.
      def refuse_repeat_or_nonfinite:
        reduce .[] as $e ({};
          (if ($e | length) == 2 then $e[0]
           elif ($e[0] | length) > 0 then $e[0][:-1]
           else null end) as $at
          | if $at == null then .
            elif ($e | length) == 2 and ($e[1] | type) == "number" and (($e[1] | isnan) or ($e[1] | isinfinite)) then error("NaN or Infinity")
            elif has($at | tojson) then error("a repeated key")
            else .[$at | tojson] = true end);
      [inputs] as $events | ($events | refuse_repeat_or_nonfinite) as $_ | fromstream($events[]) |
      if .schema_version != $want then error("unsupported schema_version")
      elif (.session | named | not) or (.workers | type) != "object" then error("session or workers is malformed")
      elif ([.workers[] | select((.worktree | absolute | not) or (.block | named | not))] | length) > 0 then error("a worker worktree or block is malformed")
      else (.task // "?") as $task | .session as $s | .workers | to_entries[] | "\(.value.worktree)\t\($task)\t\(.key)\t\($s)\t\(.value.block)" end' "$f" 2>/dev/null)" || rc=$?
    if (( rc != 0 )); then
      warn "could not use the Rex team record ${f} (unreadable, malformed, or not schema_version ${LIVE_RECORD_SCHEMA}) — inspect its permissions and JSON, run \`team status --task <task>\` to migrate an older record, or update coding-policy for a newer one; until then live worker worktrees are unknown, so none is offered for removal"
      return 1
    fi
    while IFS=$'\t' read -r path task role session block; do
      [[ -n "$path" ]] || continue
      rc=0
      rex_block_live "$session" "$block" || rc=$?
      if (( rc == 2 )); then
        warn "could not confirm with Rex that ${block} is live (task ${task}, role ${role}) — check the server with \`rex whoami\` and stop again; until then live worker worktrees are unknown, so none is offered for removal"
        return 1
      fi
      (( rc == 0 )) || continue
      if [[ -d "$path" ]]; then
        resolved="$(cd "$path" && pwd -P)" || {
          warn "could not enter the recorded worktree ${path} (task ${task}, role ${role}) — restore access to it and stop again; until then live worker worktrees are unknown, so none is offered for removal"
          return 1
        }
        path="$resolved"
      fi
      printf '%s\t%s\t%s\n' "$path" "$task" "$role"
    done <<< "$out"
  done <<< "$files"
  return 0
}

main() {
  local input active inside
  local -a gone_branches=() wt_paths=() wt_branches=() wt_locked=() leftover=() orphaned=() spent_detached=() held=() changed=() live_wts=() live_owners=()
  local -a blocking=() reports=()

  # jq is required to read stop_hook_active and to emit the block JSON safely.
  # Without it we cannot evaluate loop-safety, so fail open (allow the stop).
  if ! command -v jq >/dev/null 2>&1; then
    warn "jq not found — install jq to enable the handoff-hygiene gate; allowing stop"
    return 0
  fi

  # Read the Stop payload and honor the loop guard: if this stop is already the
  # result of our prior block, allow it — never block twice (no loop).
  input="$(cat)" || input=""
  active="$(printf '%s' "$input" | jq -r '.stop_hook_active // false' 2>/dev/null)" || active="parse-error"
  [[ "$active" == "true" ]] && return 0
  [[ "$active" == "parse-error" ]] && { warn "could not parse Stop payload — allowing stop"; return 0; }

  command -v git >/dev/null 2>&1 || { warn "git not found — allowing stop"; return 0; }

  # Outside a work tree there is nothing to check. `--is-inside-work-tree` prints
  # true/false and exits 0 inside any repo; exit 128 is the expected "not a git
  # repository" non-result (silent allow). Any other exit is a real failure and
  # is surfaced before failing open (rules/error-handling.md). A bare repo /
  # gitdir ("false") also allows silently.
  rc=0
  inside="$(git rev-parse --is-inside-work-tree 2>/dev/null)" || rc=$?
  if (( rc != 0 )); then
    (( rc == 128 )) || warn "git rev-parse --is-inside-work-tree failed (exit ${rc}) — allowing stop"
    return 0
  fi
  [[ "$inside" == "true" ]] || return 0

  # Workers cannot clean up worktrees, but must pass their own diagnostics.
  if ! is_rex_worker; then
    collect_gone_branches
    collect_worktrees

    # Partition gone branches: those checked out in a linked worktree are
    # reported as orphaned worktrees (remove the worktree); the rest as
    # leftover branches.
    local b p i
    for b in ${gone_branches[@]+"${gone_branches[@]}"}; do
      in_list "$b" ${wt_branches[@]+"${wt_branches[@]}"} || leftover+=("$b")
    done
    local base=""
    base="$(default_branch_ref)" || base=""
    if [[ -z "$base" ]]; then
      warn "could not resolve origin's default branch — reporting only worktrees whose upstream is gone"
    fi
    # A worktree a live Rex worker holds is never removable, whatever git says of it.
    local live_out live_known=1
    if (( ${#wt_paths[@]} == 0 )); then
      live_out=""
    elif live_out="$(collect_live_worktrees)"; then
      local lp lt lr
      while IFS=$'\t' read -r lp lt lr; do
        [[ -z "$lp" ]] || { live_wts+=("$lp"); live_owners+=("task ${lt}, role ${lr}"); }
      done <<< "$live_out"
    else
      live_known=0
    fi
    # Only clean, merged worktrees are removable; a gone upstream proves neither.
    local spent
    for (( i = 0; i < ${#wt_paths[@]}; i++ )); do
      b="${wt_branches[$i]}"; p="${wt_paths[$i]}"
      if [[ "${wt_locked[$i]}" == "1" ]]; then
        held+=("${p}$([[ -n "$b" ]] && printf ' (branch %s)' "$b" || printf ' (detached)') — locked")
        continue
      fi
      local k
      for (( k = 0; k < ${#live_wts[@]}; k++ )); do
        [[ "${live_wts[$k]}" == "$p" ]] || continue
        warn "${p} is held by a live Rex worker (${live_owners[$k]}) — not offered for removal; \`team down --task <task>\` releases it"
        continue 2
      done
      spent=0; SPENT_REASON="unreadable"
      if [[ -n "$base" ]] && worktree_is_spent "$p" "$b" "$base"; then spent=1; fi
      local named
      named="${p}$([[ -n "$b" ]] && printf ' (branch %s)' "$b" || printf ' (detached)')"
      if (( spent )) && (( live_known == 0 )); then
        held+=("${named} — merged, but the Rex team records are unreadable, so removal is not offered")
      elif (( spent )) && [[ -n "$b" ]]; then
        orphaned+=("${p} (branch ${b}, nothing ${base#refs/remotes/} lacks)")
      elif (( spent )); then
        spent_detached+=("${p} (detached, nothing ${base#refs/remotes/} lacks)")
      elif [[ -z "$base" ]]; then
        # No default branch to judge containment against. What IS observable
        # still reaches the operator: a detached tree is detached whatever the
        # base, and `status` needs none.
        local why="containment unknown — no default branch resolved"
        [[ -n "$b" ]] || why="detached, ${why}"
        if [[ -d "$p" ]]; then
          local st strc=0
          st="$(git -C "$p" status --porcelain --untracked-files=all 2>/dev/null)" || strc=$?
          if (( strc != 0 )); then
            warn "\`git status\` failed in ${p} (exit ${strc}) — its cleanliness is unknown; inspect that checkout by hand"
            why="unreadable, ${why}"
          elif [[ -n "$st" ]]; then
            why="dirty, ${why}"
          fi
        else
          warn "worktree ${p} is listed but its directory is missing — inspect it by hand"
          why="missing, ${why}"
        fi
        held+=("${named} — ${why}")
      else
        # Every protected state reaches the operator, whatever its upstream:
        # a never-pushed dirty or unmerged tree has no upstream to be gone.
        held+=("${named} — ${SPENT_REASON}")
      fi
    done

    build_branch_findings
  fi

  run_changed_diagnostics
  check_dirty_tree

  if (( ${#blocking[@]} > 0 )); then
    emit_block
  elif (( ${#reports[@]} > 0 )); then
    # Report-only: surface to the user (stderr) but do not block the handoff.
    local r
    for r in "${reports[@]}"; do warn "$r"; done
  fi
  return 0
}

# Populate gone_branches with local branches whose upstream is [gone]. Capture
# for-each-ref's output and exit status so a failure is surfaced, not silently
# read as "no leftovers" (rules/error-handling.md).
collect_gone_branches() {
  local out rc=0 name track
  out="$(git for-each-ref --format='%(refname:short)%09%(upstream:track)' refs/heads)" || rc=$?
  if (( rc != 0 )); then
    warn "git for-each-ref failed (exit ${rc}) — skipping the leftover-branch check"
    return 0
  fi
  while IFS=$'\t' read -r name track; do
    [[ "$track" == "[gone]" ]] && gone_branches+=("$name")
  done <<< "$out"
  return 0
}

# Populate wt_paths/wt_branches for LINKED worktrees only (the first porcelain
# record is the main worktree and is skipped). A detached worktree is recorded
# with an EMPTY branch rather than dropped: it can be as merged and as removable
# as any other, and a branch-name predicate could never see it (#433).
collect_worktrees() {
  local out rc=0 line key val cur_path="" cur_branch="" cur_locked=0 first=1
  out="$(git worktree list --porcelain)" || rc=$?
  if (( rc != 0 )); then
    warn "git worktree list failed (exit ${rc}) — skipping the orphaned-worktree check"
    return 0
  fi
  flush() {
    if (( first )); then first=0
    elif [[ -n "$cur_path" ]]; then
      wt_paths+=("$cur_path"); wt_branches+=("$cur_branch"); wt_locked+=("$cur_locked")
    fi
    cur_path=""; cur_branch=""; cur_locked=0
  }
  while IFS= read -r line; do
    if [[ -z "$line" ]]; then flush; continue; fi
    key="${line%% *}"; val="${line#* }"
    case "$key" in
      worktree) cur_path="$val" ;;
      branch)   cur_branch="${val#refs/heads/}" ;;
      locked)   cur_locked=1 ;;
    esac
  done <<< "$out"
  [[ -n "$cur_path" ]] && flush   # flush a trailing record with no blank line
  return 0
}

# Echo the default branch's FULLY QUALIFIED ref (`refs/remotes/origin/main`),
# or return 1 when none can be confirmed. Named explicitly rather than read off
# the current checkout: this hook can run from a linked worktree, whose HEAD is
# not the default branch. Fully qualified so a local branch or tag named
# `origin/main` cannot shadow it.
default_branch_ref() {
  local out rc=0 cand
  # `--quiet` makes exit 1 the expected "no such symbolic ref"; any other exit
  # is git failing, and reading it as an absent ref would hide the fault behind
  # the main/master fallback (rules/error-handling.md).
  out="$(git symbolic-ref --quiet refs/remotes/origin/HEAD 2>/dev/null)" || rc=$?
  if (( rc == 0 )) && [[ "$out" == refs/remotes/origin/* ]]; then
    printf '%s' "$out"
    return 0
  fi
  if (( rc != 0 && rc != 1 )); then
    warn "git symbolic-ref refs/remotes/origin/HEAD failed (exit ${rc}) — falling back to origin/main or origin/master; run \`git remote set-head origin --auto\` if the fallback is wrong"
  fi
  for cand in main master; do
    rc=0
    git show-ref --verify --quiet "refs/remotes/origin/${cand}" || rc=$?
    case "$rc" in
      0) printf 'refs/remotes/origin/%s' "$cand"; return 0 ;;
      1) ;;  # the expected "no such ref"; try the next candidate
      *) warn "\`git show-ref --verify refs/remotes/origin/${cand}\` failed (exit ${rc}) — cannot confirm the default branch; no worktree is reported removable this run"
         return 1 ;;
    esac
  done
  return 1
}

# Does <path> hold nothing the default branch does not already have?
#
# 0 = clean and fully contained, 1 = no (dirty, ahead, or unreadable). FAIL
# CLOSED: a check that cannot run returns 1, so a tree this never inspected is
# never reported removable. Reading an unreadable tree as clean is how the
# first hand-rolled version of this passed trees it had never looked at (#433).
#: Why the last `worktree_is_spent` said no, for the operator-facing report:
#: `dirty`, `unmerged` or `unreadable`. Empty when it said yes.
SPENT_REASON=""

worktree_is_spent() { # <path> <branch|""> <default-ref>
  local path="$1" branch="$2" base="$3" status rc=0 ahead head
  SPENT_REASON="unreadable"
  if [[ ! -d "$path" ]]; then
    warn "worktree ${path} is listed but its directory is missing — not reporting it as removable; run \`git worktree prune\` after confirming it by hand"
    SPENT_REASON="missing"
    return 1
  fi
  status="$(git -C "$path" status --porcelain --untracked-files=all 2>/dev/null)" || rc=$?
  if (( rc != 0 )); then
    warn "\`git status\` failed in ${path} (exit ${rc}) — not reporting it as removable; inspect that checkout by hand"
    return 1
  fi
  if [[ -n "$status" ]]; then SPENT_REASON="dirty"; return 1; fi
  if [[ -n "$branch" ]]; then
    rc=0
    # `refs/heads/` in full: a tag named like the branch would otherwise win
    # the short-name resolution and judge the wrong commit (a tag on the
    # default branch reads as zero commits ahead and lists an unmerged
    # checkout for removal).
    ahead="$(git -C "$path" rev-list --count "${base}..refs/heads/${branch}" 2>/dev/null)" || rc=$?
    if (( rc != 0 )) || [[ ! "$ahead" =~ ^[0-9]+$ ]]; then
      warn "\`git rev-list --count ${base}..refs/heads/${branch}\` failed in ${path} (exit ${rc}) — not reporting it as removable; inspect its history by hand"
      return 1
    fi
    if [[ "$ahead" != "0" ]]; then SPENT_REASON="unmerged"; return 1; fi
    SPENT_REASON=""
    return 0
  fi
  rc=0
  head="$(git -C "$path" rev-parse --verify HEAD 2>/dev/null)" || rc=$?
  if (( rc != 0 )) || [[ -z "$head" ]]; then
    warn "\`git rev-parse HEAD\` failed in ${path} (exit ${rc}) — not reporting it as removable; inspect that checkout by hand"
    return 1
  fi
  # merge-base exits 1 for the expected "not an ancestor"; anything else is a
  # tool failure and must not read as a plain negative.
  rc=0
  git -C "$path" merge-base --is-ancestor "$head" "$base" 2>/dev/null || rc=$?
  case "$rc" in
    0) SPENT_REASON=""; return 0 ;;
    1) SPENT_REASON="unmerged"; return 1 ;;
    *) warn "\`git merge-base --is-ancestor\` failed in ${path} (exit ${rc}) — not reporting it as removable; inspect its history by hand"
       return 1 ;;
  esac
}

# Turn leftover branches and orphaned worktrees into blocking-finding sections.
build_branch_findings() {
  local current b p section rc=0
  # symbolic-ref exits 1 for the expected detached-HEAD non-result (no current
  # branch); any other exit is a real failure and is surfaced.
  current="$(git symbolic-ref --quiet --short HEAD 2>/dev/null)" || rc=$?
  (( rc == 0 )) || current=""
  (( rc == 0 || rc == 1 )) || warn "git symbolic-ref HEAD failed (exit ${rc})"
  if (( ${#leftover[@]} > 0 )); then
    section="Leftover local branches (merged, upstream deleted) — delete them:"
    for b in "${leftover[@]}"; do
      if [[ "$b" == "$current" ]]; then
        section+=$'\n'"  - ${b} (currently checked out — switch away first): git switch <other> && git branch -d ${b}"
      else
        section+=$'\n'"  - ${b}: git branch -d ${b}"
      fi
    done
    blocking+=("$section")
  fi
  if (( ${#orphaned[@]} > 0 )); then
    section="Orphaned worktrees (clean, holding nothing the default branch lacks) — remove them:"
    for p in "${orphaned[@]}"; do
      section+=$'\n'"  - ${p}: git worktree remove <path> && git branch -d <branch>"
    done
    blocking+=("$section")
  fi
  # Report-only, never an instruction to remove: a detached, locked, dirty or
  # unmerged worktree is the operator's call under Writers and Checkouts.
  for p in ${spent_detached[@]+"${spent_detached[@]}"}; do
    reports+=("Detached worktree holding nothing new: ${p} — report it to the operator; the lead never removes a detached worktree.")
  done
  for p in ${held[@]+"${held[@]}"}; do
    reports+=("Worktree left for the operator: ${p} — the lead never removes a dirty, unmerged, locked or detached worktree.")
  done
  return 0
}

# Diagnostics on the CHANGED set only: uncommitted .sh/.py/.rs files. Skips silently
# when nothing lintable changed. shellcheck the .sh at warning severity and
# above (info/style notes are report-only), pyright the .py, cargo fmt and clippy the .rs crates; findings block. A
# required engine being absent is also blocking (rules/language-
# diagnostics.md Install, Don't Skip — the gate cannot clear findings without it).
run_changed_diagnostics() {
  local repo_root
  if ! repo_root="$(git rev-parse --show-toplevel)"; then
    warn "cannot locate the worktree root — restore repository access and re-run the diagnostics gate"
    return 0
  fi
  if ! cd "$repo_root"; then
    warn "cannot enter ${repo_root} — restore worktree access and re-run the diagnostics gate"
    return 0
  fi
  collect_changed_lintable
  (( ${#changed[@]} > 0 )) || return 0

  local f out
  local -a sh_files=() py_files=() rs_files=()
  for f in "${changed[@]}"; do
    case "$f" in
      *.sh) sh_files+=("$f") ;;
      *.py) py_files+=("$f") ;;
      *.rs) rs_files+=("$f") ;;
    esac
  done

  if (( ${#sh_files[@]} > 0 )); then
    if command -v shellcheck >/dev/null 2>&1; then
      # gcc format is one finding per line, `path:line:col: level: text`, with
      # info and style both rendered as `note` (shellcheck 0.11 verified; the
      # filter also accepts a literal `info`/`style` token in case a release
      # ever prints them). One run, split by level, so a
      # warning in the set never hides the notes beside it. Blocking on notes
      # alone (SC2012 "use find instead of ls" in a dotfiles script) was the
      # gate crying wolf; they are surfaced report-only instead.
      local sc_rc=0 sc_block sc_note
      out="$(shellcheck -f gcc "${sh_files[@]}" 2>&1)" || sc_rc=$?
      if (( sc_rc > 1 )); then
        blocking+=("shellcheck failed (exit ${sc_rc}) on the changed shell files — resolve the tool failure before handoff:"$'\n'"${out}")
      elif (( sc_rc == 1 )); then
        # grep exits 1 for the expected "no line at this level"; anything else
        # is the filter failing, and the raw output then blocks unfiltered so
        # no finding is discarded (rules/error-handling.md).
        local grc=0
        sc_block="$(printf '%s\n' "$out" | grep -E '^.*:[0-9]+:[0-9]+: (error|warning): ')" || grc=$?
        if (( grc > 1 )); then
          warn "could not filter shellcheck output by level (grep exit ${grc}) — blocking on the unfiltered findings"
          blocking+=("shellcheck findings in changed shell files (unfiltered; level split failed) — fix before handoff:"$'\n'"${out}")
        else
          if [[ -n "$sc_block" ]]; then
            blocking+=("shellcheck findings (warning or error) in changed shell files — fix before handoff:"$'\n'"${sc_block}")
          fi
          grc=0
          sc_note="$(printf '%s\n' "$out" | grep -E '^.*:[0-9]+:[0-9]+: (note|info|style): ')" || grc=$?
          if (( grc > 1 )); then
            warn "could not filter shellcheck notes (grep exit ${grc}) — raw shellcheck output follows:"$'\n'"${out}"
          elif [[ -n "$sc_note" ]]; then
            # Straight to stderr, whatever else blocks: the notes are the
            # author's to clear before the CI gate, never part of the block.
            warn "shellcheck info/style notes in changed shell files (not blocking):"$'\n'"${sc_note}"
          fi
        fi
      fi
    else
      blocking+=("shellcheck is not installed but changed .sh files need checking — install shellcheck to clear the pre-handoff diagnostics gate (rules/language-diagnostics.md).")
    fi
  fi

  if (( ${#py_files[@]} > 0 )); then
    local py_interp="" pyright_bin="" env_dir candidate
    local -a py_args=()
    for env_dir in "${VIRTUAL_ENV:-}" "$repo_root/.venv" "$repo_root/venv"; do
      [[ -n "$env_dir" ]] || continue
      for candidate in "$env_dir/bin/python" "$env_dir/Scripts/python.exe"; do
        if [[ -f "$candidate" && -x "$candidate" ]]; then
          py_interp="$candidate"
          break
        fi
      done
      [[ -z "$py_interp" ]] || break
    done
    if [[ -n "$py_interp" ]]; then
      py_args=(--pythonpath "$py_interp")
      for candidate in "${py_interp%/*}/pyright" "${py_interp%/*}/pyright.exe"; do
        if [[ -f "$candidate" && -x "$candidate" ]]; then pyright_bin="$candidate"; break; fi
      done
    fi
    if [[ -z "$pyright_bin" ]]; then
      pyright_bin="$(command -v pyright)" || pyright_bin=""
    fi
    if [[ -n "$pyright_bin" ]]; then
      if ! out="$("$pyright_bin" ${py_args[@]+"${py_args[@]}"} "${py_files[@]}" 2>&1)"; then
        blocking+=("pyright findings in changed Python files — check the project environment and fix before handoff (engine: ${pyright_bin}; interpreter: ${py_interp:-Pyright default/config}):"$'\n'"${out}")
      fi
    else
      blocking+=("pyright is not installed but changed .py files need checking — install pyright to clear the pre-handoff diagnostics gate (rules/language-diagnostics.md).")
    fi
  fi

  if (( ${#rs_files[@]} > 0 )); then
    run_rust_diagnostics "${rs_files[@]}"
  fi
  return 0
}

# Walks up from <file> to the nearest Cargo.toml inside the repository; prints its path.
nearest_manifest() { # <file>
  local dir="${1%/*}"
  [[ "$dir" != "$1" ]] || dir="."
  while :; do
    if [[ -f "${dir}/Cargo.toml" ]]; then printf '%s\n' "${dir}/Cargo.toml"; return 0; fi
    [[ "$dir" != "." ]] || return 1
    if [[ "$dir" == */* ]]; then dir="${dir%/*}"; else dir="."; fi
  done
}

# cargo_bounded <budget> <crate dir> <args...>: cargo in the crate's directory (its rust-toolchain.toml and
# config apply), under the deadline, stdout and stderr together; 124 is the deadline.
cargo_bounded() {
  local budget="$1" dir="$2"; shift 2
  (cd "$dir" && RUSTUP_AUTO_INSTALL=0 bash "${HOOK_DIR}/bounded-run.sh" "$budget" cargo "$@" 2>&1 </dev/null)
}

# run_rust_diagnostics <.rs files...>: fmt and clippy per crate that holds a changed file, inside one total budget.
run_rust_diagnostics() {
  local f manifest dir out rc left started=$SECONDS step
  local -a manifests=()
  if [[ "${STOP_HYGIENE_RUST:-}" != 1 ]]; then
    warn "$# changed .rs file(s) were not checked (${*}): cargo fmt and clippy can run the repository's own code, so run the diagnostics gate by hand, or set STOP_HYGIENE_RUST=1 for a trusted repository"
    return 0
  fi
  for f in "$@"; do
    if manifest="$(nearest_manifest "$f")"; then
      in_list "$manifest" ${manifests[@]+"${manifests[@]}"} || manifests+=("$manifest")
    else
      warn "no Cargo.toml above ${f} — add the crate manifest or run rustfmt and clippy by hand; the Rust checks skipped it"
    fi
  done
  (( ${#manifests[@]} > 0 )) || return 0
  if ! command -v cargo >/dev/null 2>&1; then
    blocking+=("cargo is not installed but changed .rs files need checking — install Rust (https://rustup.rs) to clear the pre-handoff diagnostics gate (rules/language-diagnostics.md).")
    return 0
  fi
  for manifest in "${manifests[@]}"; do
    dir="${manifest%/*}"
    [[ "$dir" != "$manifest" ]] || dir="."
    for step in fmt clippy; do
      left=$(( RUST_TOTAL_BUDGET_SEC - (SECONDS - started) ))
      if (( left < 1 )); then
        warn "the ${RUST_TOTAL_BUDGET_SEC}s Rust budget is spent — cargo ${step} on ${manifest} did not run; run it by hand before handoff"
        continue
      fi
      (( left <= RUST_CALL_BUDGET_SEC )) || left="$RUST_CALL_BUDGET_SEC"
      rc=0
      if [[ "$step" == fmt ]]; then
        out="$(cargo_bounded "$left" "$dir" fmt --check --manifest-path Cargo.toml -- --color never)" || rc=$?
      else
        out="$(cargo_bounded "$left" "$dir" clippy --all-targets --locked --quiet --color never --manifest-path Cargo.toml -- -D warnings)" || rc=$?
      fi
      if (( rc == 124 )); then
        warn "cargo ${step} on ${manifest} passed its ${left}s deadline — run it by hand before handoff"
      elif (( rc != 0 )); then
        blocking+=("cargo ${step} findings for ${manifest} — fix before handoff:"$'\n'"${out}")
      fi
    done
  done
  return 0
}

# Populate `changed` with uncommitted .sh/.py/.rs files: tracked changes vs HEAD (or
# the index in an unborn repo) plus untracked files, NUL-safe.
collect_changed_lintable() {
  # NUL-safe capture via a temp file so the producer's exit status stays
  # observable (a process substitution would hide it); warn on failure and fall
  # open to whatever was collected (rules/error-handling.md).
  local f tmp rc=0
  tmp="$(mktemp)" || { warn "mktemp failed — skipping changed-set diagnostics"; return 0; }

  rc=0
  if git rev-parse --verify -q HEAD >/dev/null 2>&1; then
    git diff --name-only -z --diff-filter=ACMR HEAD -- '*.sh' '*.py' '*.rs' > "$tmp" || rc=$?
  else
    git diff --name-only -z --diff-filter=ACMR --cached -- '*.sh' '*.py' '*.rs' > "$tmp" || rc=$?
  fi
  (( rc == 0 )) || warn "git diff failed (exit ${rc}) — changed-set diagnostics may be incomplete"
  while IFS= read -r -d '' f; do changed+=("$f"); done < "$tmp"

  rc=0
  git ls-files -z --others --exclude-standard -- '*.sh' '*.py' '*.rs' > "$tmp" || rc=$?
  (( rc == 0 )) || warn "git ls-files failed (exit ${rc}) — untracked changes may be missed"
  while IFS= read -r -d '' f; do changed+=("$f"); done < "$tmp"

  rm -f "$tmp" || warn "could not remove temp file ${tmp}"
  return 0
}

# A dirty working tree is report-only — often intentional WIP, never blocks alone.
check_dirty_tree() {
  local status rc=0
  status="$(git status --porcelain --untracked-files=all)" || rc=$?
  if (( rc != 0 )); then
    warn "git status failed (exit ${rc}) — skipping the dirty-tree report"
    return 0
  fi
  [[ -n "$status" ]] && reports+=("Working tree has uncommitted changes — commit, stash, or discard before handoff.")
  return 0
}

# Emit Claude Code's native Stop block decision with the assembled reason.
emit_block() {
  local reason section
  reason="Pre-handoff hygiene — resolve these local leftovers before finishing:"
  for section in "${blocking[@]}"; do reason+=$'\n\n'"${section}"; done
  if (( ${#reports[@]} > 0 )); then
    local r
    for r in "${reports[@]}"; do reason+=$'\n\n'"${r}"; done
  fi
  jq -n --arg r "$reason" '{decision: "block", reason: $r}' ||
    warn "could not emit the block decision as JSON — allowing stop"
  return 0
}

if [[ "${BASH_SOURCE[0]}" == "$0" ]]; then
  main "$@"
fi
