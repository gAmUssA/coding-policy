---
# cp-7ojb
title: Research Jev dispatch and the Foreman fallback in both factories
status: completed
type: task
priority: normal
created_at: 2026-12-16T04:20:35Z
updated_at: 2026-12-16T04:23:12Z
---

Compare how Baruch and Andrei use System One / Jev for decisions. Use cp-l3yf as background. This is research only.

- [x] Trace dispatch.py routing and not_sure fallback in [software-factory](https://github.com/jbaruch/software-factory/blob/HEAD/skills/factory/dispatch.py).
- [x] Check the Dec 15 [decision record](https://github.com/andrebrov/finsi-factory/blob/HEAD/docs/DECISIONS.md), conductor and measurement evidence in finsi-factory.
- [x] Separate verified evidence from reported claims and recommend one bounded Rex experiment.

## Correction from the operator

Count Team Lead / Foreman once. Credit Baruch for routing model, pool and specialist role with Jev, with Foreman handling not_sure. Andrei's equivalent is the Rex team conductor. The supplied account says its omission of Jev was deliberate. The earlier verdict was that Baruch uses Jev more and Andrei measures it better. The 487-line count and zero jev, typesafe or systemone matches are secondhand, pending verification.

## Summary of Changes

Count Team Lead / Foreman once, for Baruch. His [dispatcher](https://github.com/jbaruch/software-factory/blob/e351d941a2c82e6e833eb36356a84ce660768dcc/skills/factory/dispatch.py#L309-L332) gives Jev the worker's existing role and eligible routes. Jev selects the [provider, model, effort and pool](https://github.com/jbaruch/software-factory/blob/e351d941a2c82e6e833eb36356a84ce660768dcc/skills/factory/dispatch.py#L41). On `not_sure` the [Foreman records the choice and rationale](https://github.com/jbaruch/software-factory/blob/e351d941a2c82e6e833eb36356a84ce660768dcc/skills/factory/SKILL.md#L42-L46). Public work waits for an eligible route.

Andrei keeps [scheduling, landing and release deterministic](https://github.com/andrebrov/finsi-factory/blob/fbb64ca10c1b4c568d95c83be75519cb0b293843/docs/DECISIONS.md#L14-L17). His [487-line team tool](https://github.com/andrebrov/finsi-factory/blob/fbb64ca10c1b4c568d95c83be75519cb0b293843/factory/bin/rex-team) and [156-line conductor](https://github.com/andrebrov/finsi-factory/blob/fbb64ca10c1b4c568d95c83be75519cb0b293843/conductor/factory_conductor.py) are separate. Neither calls Jev. Searching unpacked source with `rg -ain --hidden --no-ignore 'jev|typesafe|systemone'` found zero matching lines in 29 files [on Dec 15](https://github.com/andrebrov/finsi-factory/tree/5c204b625ca537a063b4754b9ccfe72245a4c128), then nine across four of 34 files [on Dec 16 UTC](https://github.com/andrebrov/finsi-factory/tree/fbb64ca10c1b4c568d95c83be75519cb0b293843). See the [advisory policy](https://github.com/andrebrov/finsi-factory/blob/fbb64ca10c1b4c568d95c83be75519cb0b293843/RULES.md#L73).

Baruch integrates Jev directly in dispatch. Andrei publishes results for a different task. [Drover](https://github.com/andrebrov/drover/blob/5e0c307ee07304f653516153302b9bc392bd3533/README.md#L200-L215) reports 25/28 correct seat states and 7/7 correct alerts at confidence ≥0.8. The originals are unavailable and the published fixtures were scrubbed. No model was rerun. The sources cannot establish relative call volume or comparative accuracy.

Proposed Rex pilot only. Replay labeled blocker pairs offline with an explicit unsure option. Track false duplicate alerts, abstentions and latency separately. Preserve both findings and the repair cap. Give the model no power to dismiss findings, close sessions or ship.
