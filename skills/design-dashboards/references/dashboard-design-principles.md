# Dashboard design principles

## Choose the first question

| Reader's task | Put in the overview | Keep one step away |
| --- | --- | --- |
| Strategic review | Progress toward a goal, its direction and the largest gap | What changed since the last review |
| Analysis | A baseline, the selected population and a breakdown of the difference | Filters, distributions and the underlying records |
| Operations | Current exceptions, severity, data age, owner and next action | Affected systems, recent changes and the response procedure |

When readers have different jobs, give each a clear starting point. A quarterly trend can wait while someone decides whether to respond to a live incident.

## Make each number interpretable

- Put the unit, population and time interval beside the value. For rates, make the denominator available.
- Show the comparison that determines what happens next. A target answers “Are we meeting the commitment?” A previous period answers “What changed?” Label forecasts and targets separately.
- Compare like intervals. For a partial day, compare the same elapsed hours or mark the interval incomplete.
- Round only after computing the difference. Keep enough precision to distinguish values on opposite sides of a threshold.
- Give an isolated number prime space only when it already answers the question. Move supporting records into detail.

## Choose the simplest readable comparison

| Question | First choice | Check |
| --- | --- | --- |
| What was the exact value? | Text for one value or a table for many | Align numeric columns and label units. |
| Which category leads? | Sorted horizontal bars or aligned dots | Start bars at zero. Use dots for a narrow range far from zero. |
| When did it change? | Line over time or a compact sparkline beside a value | Space observations by time. Leave gaps for missing samples. |
| How far from the goal? | Actual value with a target marker and signed gap | Make the direction of improvement clear. |
| How do groups differ? | Small multiples with shared scales | Use a common baseline for the quantity being compared. |
| How variable is it? | Histogram or a percentile summary | Show the sample size and comparable bins. |
| Are two measures related? | Scatterplot with named axes | Make outliers identifiable. |

Prefer aligned positions or lengths for close comparisons. A dial, wedge, floating segment in a stack or perspective effect makes a small difference hard to judge. Use a map when location affects the decision.

## Keep the comparison together

- Put the primary question first in reading order. Keep the values needed to answer it visible together, including on narrow screens. Let secondary detail scroll.
- Group related measures with spacing and alignment. Give repeated patterns the same meaning. Remove redundant cards, borders, legends and decorative controls.
- Use a quiet background. Reserve strong contrast for the exception or selection. Pair color with text or a distinct shape. Check that the decision survives without color.
- Show active filters and their scope. Keep essential context visible without hovering. Make detail reachable by keyboard and restore focus, filters and selection on return.

## Make live states trustworthy

- Show the last successful observation and the expected update interval. A successful page refresh can still return stale data.
- Distinguish a measured zero from no samples, a failed query and stale readings. Never turn missing evidence into a healthy state.
- Keep the selected row stable as new events arrive. Signal pending updates without moving the target under the reader.
- Show who owns an alert and what to do next. Keep suppressed alerts distinct from resolved ones. Where muting exists, expose its reason, actor and expiry in the history.

## Walk through an example

A release engineer asks whether to continue a rollout. In this example the team pauses below 99% successful checkouts over five minutes. The feed normally updates every minute.

> **Pause rollout** · 96.2% successful checkouts (962 of 1,000) · 2.8 percentage points below the 99% floor
>
> Last five minutes ending 14:05 UTC · Updated 14:05 UTC · Owner Payments · Inspect failures by build

At 14:15 UTC the latest observation still ends at 14:05. The view should now say **Data stale · last sample 10 minutes ago**. Keep the last known result labeled with its interval. Show how to check the feed. The reader cannot infer current recovery from the old sample.

Ask a representative reader to decide what to do in both cases. Check whether they can explain the evidence and return from the failure breakdown without losing the selected build.

## Source

Adapted from Stoyan Stoitsev’s [Dashboard Design Principles](https://github.com/dastoyan/skills/blob/b7e24143cbcdadf09e0888892e934e7efbbf3806/design-dashboards/references/dashboard-design-principles.md). See the [MIT notice](../NOTICE.md).
