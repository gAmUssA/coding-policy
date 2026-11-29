# Rex Round Tiers

## Status

accepted

## Date

2026-11-29

## Context

ADR 0019 slice 7. The Herdr lead plans each seat on a model and effort tier: judgment rounds run on a pinned top model at high effort or above, no override lowers it, and a tier is proven from the launch argv, never a banner. Herdr also measures each worker's remaining usage window by driving the agent's `/usage` screen and ranks seats by headroom.

Options considered:

- **Port tiers and the usage battery.** The measurement reads agent screens, which ADR 0016 retired for Rex; Rex has no other source of remaining usage.
- **Pin what a script can prove.** A judge's effort floor, and the launch argv in the spawn answer.
- **Leave tiers to the lead's `--model` and `--effort` flags.** Nothing stops a judge from launching at low effort.

## Decision

- A `judge` or `judge-<n>` role spawns only with an `--effort` at or above `high` on its agent's own scale (`EFFORT_LEVELS` in `rexlead/team.py`); the spawn refuses a missing, lower or unknown level with exit 2 before anything starts.
- Every spawn, a reconnect included, returns `launch`, the agent's argv with the model and effort flags it was started with; an omitted flag is the agent's own default, so `launch` names the flags given, never the resolved defaults. A reconnect to a worker started at another model or effort, or a judge below the floor, answers `tier_mismatch`.
- Rex does not measure usage windows and does not rank seats by headroom: an unmeasured window is unknown, and no model name establishes free capacity.

## Consequences

- Easier: a judge cannot be seated cheaply by mistake, and the lead and the PR body can cite what the agent was started with.
- Harder: model ids are not pinned, because top-model ids change with each release; the operator names the judge's `--model`.
- Later work must honor: a usage source for Rex would be a new ADR superseding the last decision; a new agent kind adds its `EFFORT_LEVELS`.
