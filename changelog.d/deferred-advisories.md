---
bump: patch
---
### Changed

- **`rules/code-comments.md` states two points its reviews had left open** (issue #199, from #171). A comment a configured linter requires counts as code, and a note runs one line, or two at most when the second carries a new fact.
- **The Rust crate no longer narrates the Python it replaced.** The "ported from `team.py`" clauses in `rexlead`'s crate, module and test headers are gone; the remaining `team.py` provenance comments are tracked in bean `cp-3crg`. `.gitattributes` says `merge=ours` needs a configured merge driver.
