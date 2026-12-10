---
# cp-rw9a
title: 'rex-teamlead: a round title in the tab names'
status: completed
type: feature
priority: normal
created_at: 2026-12-10T13:03:26Z
updated_at: 2026-12-10T13:15:16Z
---

`up --title` stores a round title on the task record and prefixes worker tab labels with it.

- [x] Schema 14 `title` field, migration, and validation
- [x] `up --title` stores, updates, and echoes the title
- [x] Tab labels carry the title; `board` tasks include it
- [x] Hook schema, docs, ADR 0059, changelog
- [x] Gates green

## Summary of Changes

`up --title` stores a title of 1 to 80 characters on the task record at schema_version 14. A record below 14 migrates to `title: null`. Worker tabs are `<title> · <role> · <agent>[ · <suffix>]` when a title is set. `board` tasks include `title`. ADR 0059 records the decision.
