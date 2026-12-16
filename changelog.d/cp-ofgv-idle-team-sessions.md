---
bump: minor
---
### Changed

- **The Rex lead reports earlier team sessions that look idle or empty, and workers are told not to rename the shared session** (#180). Finished rounds leave their `team-<task>` sessions behind, and Rex's startup guidance asks every agent to name its session, so a worker could relabel the whole team's session. Step 2 now runs the read-only `earlier-sessions.sh`, which matches recorded and live sessions by full id and selects only those it can show have no workers, no open obligations and nothing but idle shells; unavailable evidence excludes a session and is named as an incomplete check. Closing stays opt-in per session id. The rename instruction is in the generated Delivery section, covered by a test through `assign` for the developer, reviewer and tester.
