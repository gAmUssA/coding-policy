---
alwaysApply: false
applyTo: "skills/**, scripts/**, hooks/** — when authoring deterministic scripts that skills or hooks invoke"
description: Deterministic operations → script, reasoning → LLM, the regex trap, script structure conventions, scripts as black boxes
---

# Script Delegation

## The Core Principle

- Everything deterministic → script. Everything requiring reasoning → skill/LLM
- If the logic can be expressed as a pure function with known inputs and outputs, it's a script
- If it requires judgment, synthesis, or context-dependent decisions, it stays in the skill

## What Belongs Where

- Script: database queries, math, file parsing, JSON normalization, fixed-logic API polling, data transformation — any operation where the same input always produces the same output
- LLM: synthesis across multiple sources, language generation, branching decisions that require situational context, anything where the "right answer" depends on understanding intent

## The Regex Trap

- Resist the over-eager urge to declare things deterministic on a regex hunch
- If the input has too many edge cases for a reasonable regex, it's reasoning — not scripting
- Parsing natural language dates, extracting meaning from unstructured text, classifying ambiguous input — these are **not** scripting tasks
- A script should only handle patterns that are fully enumerable

## Scripts Are Real Files

- Scripts are executable files that live in the plugin (e.g., `skills/release/watch-pr-reviews.sh`) — not code blocks in SKILL.md for the agent to copy-paste
- The skill references the script and runs it; the script does the work
- Code blocks in SKILL.md are for showing the agent what command to run, not for embedding logic the agent should reproduce character-by-character

## Script Requirements

- Scripts follow the baseline in `rules/file-hygiene.md` (exit codes, stderr, idempotency, entry-point guard) plus:
- **JSON-producing**: output structured data on stdout, not prose
- **Self-error-handling**: exit non-zero on failure, write an actionable diagnostic to stderr (`rules/error-handling.md` Shell Error Handling)
- **Single-purpose**: one script does one thing — compose scripts, don't build monoliths
- **Tested**: a `tests/test_<name>.sh` harness beside it, discovered by `scripts/run-tests.sh`
- Narrow exception for `hooks/bounded-run.sh` transparent deadline-wrapper stdout.
- Preconditions (all required):
  1. The script only runs another command under a deadline and passes that command's stdout and stderr through unmodified
  2. Its own diagnostics go to stderr only
  3. Its exit codes are documented in its header and tested: the command's own, 124 at the deadline, 125 on a usage error
- Every other script keeps the JSON-producing requirement
- Narrow exception for `skills/rex-teamlead/board-view.sh` plain-text board stdout.
- Preconditions (all required):
  1. The script only renders the `markdown` field of `rex-team.sh board`
  2. Its own diagnostics go to stderr only
  3. Its header documents its arguments and exit codes
  4. `skills/rex-teamlead/tests/test_board_view.sh` tests it
  5. It writes nothing
- Every other script keeps the JSON-producing requirement

## Black Box

- Skill prose names the script's contract — required inputs, output shape, exit codes, side effects, verbatim-posted text the script emits
- Skill prose does not restate the script's internal logic — thresholds, predicates, formulas, allowlists, poll intervals, budgets
- The script header is the source of truth; the skill points at it (`see <script-path> — named constants at the top of the file`)
- One reference per concept across a skill's files — reference from the file closest to where the agent reads the contract, never fan the same reference across `SKILL.md` and `references/*.md`
