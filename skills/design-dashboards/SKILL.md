---
name: design-dashboards
description: >
  Use when designing, building or reviewing a data dashboard, KPI overview
  or monitoring screen. Covers chart selection, metric comparisons and
  operational alerts. Skip unrelated UI work and backend-only changes.
---

# Design Dashboards

Process steps in order. Do not skip ahead.

## Step 1 — Identify the decision

- Identify who uses the view and how often.
- Name the decision the first screen should support.
- Check the available data for units, time windows, targets and refresh cadence.
- Flag missing definitions that could change the decision.
- Never invent thresholds or owners.

Proceed immediately to Step 2.

## Step 2 — Apply the design principles

Resolve `skills/design-dashboards/` to the directory containing this SKILL.md. Read the local reference before assessing the view.

```text
skills/design-dashboards/references/dashboard-design-principles.md
```

- For a review, identify the most consequential misreading a user could make.
- For each finding, name the affected element and the smallest useful correction.
- Keep reviews read-only unless the user requests changes.
- For a design, sketch the primary comparison and the path from an exception to its cause.
- For implementation, use the project's existing components and visual conventions.
- Limit the work to the requested deliverable.

Proceed immediately to Step 3.

## Step 3 — Test the decision

- Walk through one realistic question using the available evidence.
- For a live view, check how the answer changes when data stops arriving.
- For implemented UI, exercise the running view at its supported sizes.
- For a static review, distinguish visible issues from behavior that needs a running view.
- Report what the reader can conclude and any remaining uncertainty.
- If no issues surface in a review, say so.

Finish here.
