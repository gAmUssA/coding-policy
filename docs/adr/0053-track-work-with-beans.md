# 0053 — Track this repository's work with beans

## Status

superseded by 0068

## Date

2026-12-08

## Context

The backlog lived only in GitHub issues. `rules/work-tracking.md` and bean board tools apply only to a repository with `.beans.yml`. Moving the backlog off GitHub would lose issue discussion and the links from pull requests; copying issue text into beans would drift.

## Decision

- The repository carries `.beans.yml` and `.beans/`, with the `cp-` prefix.
- GitHub issues stay the place for detail and discussion. A bean for an issue links it and is tagged `gh-<number>`.
- Beans carry task status, and work with no issue gets a bean.
- The `beans` CLI (https://github.com/hmans/beans) owns the file format and `.beans.yml`; the repository writes them only through it.
- `rules/work-tracking.md` gains an exception for backlog beans, and `rules/stateful-artifacts.md` one for files a third-party tool owns.
- `.tesslignore` keeps both paths out of the published plugin.

## Consequences

- Easier: ready and blocked work is queryable offline, and bean boards can show this repository.
- Harder: status lives in two places.
- `rules/work-tracking.md` now governs work here: a bean per task, committed with its code.
- Closing an issue also completes or scraps its bean; nothing syncs them automatically.
- Number 0052 belongs to the session-start status change in flight.
