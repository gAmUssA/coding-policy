# Separate first project setup from guidance refresh

## Status

accepted

## Date

2026-12-16

## Context

Installing policy guidance may be a local operation. A first project onboarding also needs durable issue tracking and a record of design decisions. Doing both on every update would create unrequested files.

## Decision

Run the project scope on first project onboarding. Keep the guidance, reviewer and web scopes independent. Propose a build record only from detected files. The agent verifies project-specific decisions against the code and asks when evidence is missing.

## Consequences

An upgrade preserves tracking and historical decisions. New projects need Beans for project setup. The operator retains authority to accept a proposed record.
