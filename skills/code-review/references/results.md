# Selecting findings

Verify the evidence first. Consolidate repeated occurrences of one cause and apply permitted root-level preferences. Preserve independent bugs on the same line. Keep an internal list of refutations for the current review only.

## Selection input

Pass one JSON object to `select` on stdin. Supply the `plan` result from the same request and the verified `findings` array. For a large inventory you may omit `groups`, `untracked` and `guidance`. Omit the top-level `head` and `patches` for local selection. Supply them only when preparing an authorized GitHub draft. Use a private scratch file outside the repository only if necessary and permitted. Remove it after use. Never build JSON through shell interpolation.

```json
{
  "plan": {
    "level": "medium", "max_findings": 10, "has_diff": true,
    "include_nits": false, "include_pre_existing": false,
    "comment_requested": false, "scope": {"kind": "worktree"}
  },
  "findings": [
    {
      "file": "src/cart.py", "line": 27, "side": "RIGHT",
      "category": "correctness", "severity": "important", "verdict": "CONFIRMED",
      "summary": "The checkout drops the last item.",
      "trigger": "A one-item cart reaches the payment step empty.",
      "fix": "Include the final index in the loop."
    }
  ],
  "partial": false
}
```

- Use a repository-relative file, a positive line number and the side of the reviewed code. Use `LEFT` for a deleted line and `RIGHT` for an addition or context line.
- Category is `correctness`, `security`, `review-md`, `conventions`, `efficiency`, `altitude`, `reuse` or `simplification`.
- `important` covers defects introduced, worsened or re-exposed by the change, severe performance regressions and mandatory correctness rules. A rare reachable trigger still matters.
- `pre_existing` is an independent older defect. `nit` is an optional cleanup. For a direct path use only `important` or `nit`.
- Keep `CONFIRMED` and evidence-backed `PLAUSIBLE` findings. For the latter, describe the remaining verification in `fix`. Drop `REFUTED` findings.
- Mark `partial` on interruptions or material coverage gaps. Do not turn a partial result into a clean review.

## Selection output

`findings` is the ordered, visible list. Carry material `warnings` into the response. `--max-findings` accepts a positive count, `all` or `default`. The plan reports the effective cap. `--include-nits` and `--include-pre-existing` expand the ordinary view. Security and review-rule findings remain visible even when this exceeds the cap.

Use the severity in words and give the location and evidence in two or three sentences. In a policy or Rex review honor the governing report format, including `blocking` or `advisory`, evidence and rule citations. Do not equate an effort label with a merge verdict. Only shown findings are eligible for any subsequent action. Never list or count hidden findings as skipped.

For a completed, clean review, a short “Code review found no issues” is sufficient with the scope and any required status. State when this was a solo verification pass. `github_review` is an optional draft payload described in `skills/code-review/references/posting.md`. Its presence never authorizes submission.
