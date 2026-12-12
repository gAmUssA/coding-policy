---
alwaysApply: true
---

# Testing Standards

## Coverage

- Test every shipped module and its failure paths.
- Exercise each guard with inputs it must accept and reject.
- Reject zero-test runs.
- Never weaken assertions or skip failures.

## Isolation

- Use deterministic isolated fixtures.
- Check exceptions for instrument trees, platform limits, in-process mocks, seeded properties and deadline bounds.

## Binding detail

- Before writing tests, choosing stack tools or claiming an exemption, read `skills/release/references/rules/testing-standards.md`.
