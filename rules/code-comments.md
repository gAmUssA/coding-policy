---
alwaysApply: true
---

# Code Comments

## Scope

- Apply to code comments an agent adds or edits
- Comment cleanup leaves executable code, identifiers, formatting, and logic unchanged
- Tool directives and comments a configured linter requires count as code

## Preserve

- Explanatory comments add reasons, constraints, or non-obvious behavior absent from code
- Preserve business intent and architecture decisions
- Preserve security constraints and performance trade-offs
- Preserve concurrency behavior, protocol details, and API contracts
- Preserve workarounds, edge cases, and assumptions
- Preserve licensing and legal notices

## Remove

- Remove decorative separators and ALL CAPS banners
- Remove restatements of code or declarations
- Remove step-by-step narration
- Remove empty labels such as "Main logic"
- Remove signature-echo documentation
- Remove decorative emoji
- Remove end-of-block markers
- Remove line-by-line narration

## Wording

- Use one line per note, two at most when the second carries a new fact
- Omit fix history, version history, and reasoning chains
- Each TODO names a specific task, optionally with its tracking issue

## Length Exception

- Narrow exception for contract documentation and legal notices.
- Preconditions (all required):
  1. The comment is a docstring, script header, legal notice, or comment another rule requires
  2. Its text is limited to that contract or notice
- Every other comment follows the two-line limit
