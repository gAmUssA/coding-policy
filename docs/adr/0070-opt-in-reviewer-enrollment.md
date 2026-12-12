# Opt-in reviewer enrollment

## Status

accepted

## Date

2026-12-12

## Context

A request for local rules used to install a hosted reviewer and upload a personal subscription credential. The web check needs neither. A matching Git remote identifies the repository but a collaborator can also clone it. Replacing a working secret every time templates change increases exposure.

## Decision

Separate ACR guidance, web checks and Codex reviewer enrollment. Only explicit reviewer enrollment may seed a missing repository secret. Require the intended target to match origin and GitHub's canonical repository. Limit automatic enrollment to the signed-in user's namespace and organizations they administer. Fail closed when authority or secret presence is unknown. Template refresh leaves credentials alone.

## Consequences

Guidance works without GitHub reviewer setup. A web-only consumer can add the static check independently. Same-repository workflow writers remain trusted with the reviewer credential. External collaborators need an authorized owner to enroll, and rotation is a separate operator action. Existing scaffold callers retain combined `--web` behavior.
