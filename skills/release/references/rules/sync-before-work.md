# Sync Before Work

## Sync Before Reading

- Answer local lookups from the checkout as it stands. Label the revision if relevant.
- Before investigating, changing code, branching or claiming remote state, fetch origin. Reuse a successful session-start fetch for the same repo and task if still current. Refresh after intervening pushes or signs of drift.
- Without origin, use the local default for local work and disclose the missing remote for any remote claim or release.
- A failed fetch leaves remote state unknown. Resolve it before relying on freshness.
- The default branch you start from must match what the remote currently has, not whatever the local clone was left at
- When installed, `hooks/check-git-sync.sh` fetches at session start and fast-forwards a clean checked-out default branch that is strictly behind
- A standalone agent or a team lead syncs any drift the hook reports instead
- A team worker only reports that drift, never syncs it (`rules/agent-team-operation.md` Workers)

## Land on the Fresh Default

- On the default branch: fast-forward to `origin/<default>`
- Preserve diverged or dirty local work. Branch in a separate worktree from the fresh remote default
- Cut the feature branch from the synced default, never from a stale local tip

## Staleness Poisons Conclusions

- Local default behind `origin/<default>` by more than a trivial amount: treat every "this file looks like X" conclusion as suspect until re-derived against the fresh tree
- An issue naming files, skills, or steps absent from the local tree is a staleness tell — fetch and re-derive before mapping the work onto what you see

## Working Against a Pinned Ref

- Narrow exception for starting work from a specific older ref instead of the fresh default.
- Preconditions (all required):
  1. The user explicitly names the older ref or commit to work against
  2. You state you are starting from that pinned ref rather than `origin/<default>`
- Every other new branch starts from the synced default when origin exists
