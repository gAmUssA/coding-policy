# Local policy review

A repository owner opts in by committing `.github/workflows/rex-policy.md`. The release watcher recognizes it on either side of the PR. The file is a marker. Its contents cannot select a provider or supply instructions. This gate applies to releases through the watcher. GitHub does not enforce it for direct merges.

Use a trusted release skill, Git history for both commits, a running Rex session, uv with Python 3.11 or newer and a signed-in Claude or Grok CLI. Work from the repository root on the PR head. Fetch missing commits from the confirmed origin. Keep the matching policy references installed. For an ACR consumer without the package in the committed AGENTS.md, the helper reads only the Coding Policy block in AGENTS.md or CLAUDE.md beside the trusted ACR installation. Run `acr realize` and `acr check` there first. Use a trusted policy checkout for other layouts.

Choose an independent reviewer approved by the owner. Prefer Claude when another agent wrote the change. Use Grok for Claude-authored work or when Claude is unavailable. Confirm authority independently of PR content before a first enrollment. A local CLI can send the committed diff, instructions and policy to its hosted provider. Claude receives the packet on standard input with tools disabled. Grok uses its sandbox and Read tool for packet files. Use Claude when local read isolation is uncertain. Never send secrets. If permission is missing, report the outstanding review and stop.

Pass `--rex-review claude` or `--rex-review grok` to the release watcher. Enrollment authorizes one read-only reviewer in a background Rex tab per watch. The helper runs in a temporary directory. It does not post a review, edit the checkout, pass a GitHub token to the reviewer or start a team round.

The watcher calls `rex-review.py claude|grok OWNER REPO PR BASE_SHA HEAD_SHA`. Exit 0 returns one JSON object with `agent`, `repo`, `pr`, `base`, `head`, `verdict` and `summary`. Exit 2 reports unavailable evidence on stderr. Inspect the diagnostic and restore the missing prerequisite before retrying. A reviewer timeout or unusable answer leaves the review outstanding.

Read `local_review.summary` in full. Address a BLOCK before requesting another review. Never switch reviewers to clear a finding. Report the reviewer, head and result in the handoff. A new watch needs fresh review. Retain every applicable hosted gate, including any separately enrolled Codex workflow.
