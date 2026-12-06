# Rex Seats a Designer and an Architect

## Status

accepted

## Date

2026-12-05

## Context

A Rex round has a developer, a reviewer, a tester and a judge. A UI change gets no review for accessibility or platform conventions, and a change to a shared contract gets no review for structure, ADRs, documentation or security. The operator wants a designer (web, and Apple platforms by the Human Interface Guidelines) and an architect (integration, ADRs, documentation, security), the architect on the strongest model available.

Options considered: seat both as writers that edit docs and ADRs; seat them as read-only advisers; add them only as post-development reviewers.

## Decision

- The designer (`design`, `design-<n>`) and the architect (`architect`, `architect-<n>`) are read-only roles: `spawn` refuses either without `--read-only`.
- Each runs twice at most per candidate: a spec consult at the base before the developer's brief, whose report carries no verdict, and a review of the candidate whose `verdict: approve` or `changes-requested` runs through the existing `verdict` command and Step 15.
- `spawn` refuses an architect without `--model` or with `--effort` below `ARCHITECT_EFFORT_FLOOR` (`high`). No model list is hardcoded; SKILL.md names `claude-fable-5-2` as the default pick and the operator may name another.
- The designer seats only for a task that changes a UI, the architect for a shared contract, a dependency, a boundary or a security surface.
- No record shape changes, so `schema_version` stays 12.

## Consequences

- A UI or contract change gets an independent specialist verdict at the same gate as the reviewer, and the developer receives the design and structure before it builds.
- The architect's model is the lead's choice, so a weak pick passes the floor; the floor proves the pair was named, never that the model is strong.
- Findings reach the developer only through the lead's fix loop; neither role writes an ADR or a doc.
- A role is never reused for a later candidate, so a loop with both advisers seats up to four more tabs per round.
