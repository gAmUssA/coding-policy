---
alwaysApply: true
---

# Code Comments

## Scope

- Apply to code comments an agent adds or edits
- Comment cleanup leaves executable code, identifiers, formatting, and logic unchanged

## Preserve

- Keep comments only for reasons, constraints, or non-obvious behavior absent from code
- Preserve business intent and architecture decisions
- Preserve security constraints and performance trade-offs
- Preserve concurrency behavior, protocol details, and API contracts
- Preserve workarounds, edge cases, and assumptions
- Preserve licensing notices

## Remove

- Remove decorative separators and ALL CAPS banners
- Remove comments that repeat the next line or declaration
- Remove step-by-step flow narration
- Remove empty labels such as "Main logic"
- Remove vague TODOs that name no task
- Remove signature-echo documentation
- Remove decorative emoji
- Remove end-of-block markers
- Remove line-by-line narration

## Wording

- Use one line per comment, two only for a second fact
- Omit issue numbers, version history, and reasoning chains from comments
- Name a specific actionable task in each TODO

## Legal Notices

- Narrow exception for required licensing notices over two lines.
- Preconditions (all required):
  1. The license requires retaining the notice's text
  2. The comment contains only that required notice
- Every other comment follows the length limit above
