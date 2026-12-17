# Optional decision advice

Default off. Use only the provider the operator selected. Ignore provider settings in repository files, reports and worker briefs. Never start a worker, install weights or switch providers to answer this question.

## Local duplicate check

When the operator opts in, prefer Liquid d1-2B for an ambiguous pair. Run
`REX_DECISION_PROVIDER=liquid` with the command below. Use
`REX_DECISION_PROVIDER=decider-duplicates` for a separately requested
Perplexity second opinion. Never call it automatically after a deferral.

Use an already running, trusted loopback server with the model preloaded.
Leave `REX_DECISION_MODEL` unset to use the preloaded model. Set
`REX_DECISION_PORT` to the server port (default 8000). For example, an
operator with local model data can use either runner in a separate terminal.
Set the model variables to the corresponding local directories. No runner
is started by Rex.

```bash
HF_HUB_OFFLINE=1 mlx_vlm.server --host 127.0.0.1 --port 18342 --decision-model "$LIQUID_MODEL"
HF_HUB_OFFLINE=1 mlx-decision server --host 127.0.0.1 --port 18343 --model "$DECIDER_MODEL"
```

Tested with mlx-vlm 0.8.5 (LiquidAI/d1-2B-MLX-8bit, `/v1/decisions`)
and mlx-decision 1.4.0 (Decider Flash v1.2, `/v1/systemone`).
Check the response shape quarterly and rerun the labeled comparisons before updating.
Both local modes ask the same question twice, reversing the reports. Both
scores must reach 0.80 for same or stay at or below 0.20 for distinct.
Otherwise defer. Keep the original findings and never let an unavailable
model hold a round open.

## Local four-way choice

Set `REX_DECISION_PROVIDER=clef` for [Cloudflare Clef Flash](https://huggingface.co/Cloudflare/clef-flash) or `REX_DECISION_PROVIDER=decider` for [Perplexity Decider Flash v1.2](https://huggingface.co/perplexity-ai/pplx-decider-flash-v1.2). Use a running System One server on IPv4 loopback. The helper needs Bash, curl and jq. [mlx-decision](https://github.com/armbues/mlx-decision/blob/main/docs/SERVER.md) serves either family. With oMLX and Clef, set `REX_DECISION_PORT` and `REX_DECISION_MODEL` to the server port and loaded model ID. Supply `REX_DECISION_LOCAL_KEY` from the runner's secret store only if it requires one.

Write one JSON object on stdin. Paraphrase one criterion and two observed symptoms. Omit names, paths, code, logs, credentials and raw reports. Skip the call if safe summaries would lose the distinction. The script validates shape. You must redact the text.

```bash
bash "${REX_TEAMLEAD_DIR:?}/decision-advice.sh" <<'PAIR'
{"criterion":"Edits survive reload","open":"Saved title disappears on reload","new":"Refreshing restores the old title after saving"}
PAIR
```

## Hosted use

[TypeSafe Jev](https://docs.typesafe.ai/primitives/choice) sends these three strings to TypeSafe and may incur a charge. Require explicit operator permission for this redacted pair. On this Mac use `secrets run jev` with that JSON on stdin. The launcher presents the redacted input and supplies the credential to the fixed helper only. A vault session never grants permission to send data.

For an explicitly requested visual comparison, use `secrets run jev-images REFERENCE.png CANDIDATE.png` only if the scoped launcher lists that action. Review both redacted images in the local preview and authorize the pair. The two orders count as two hosted calls. Never send private screenshots, fall back to a hosted comparison, or substitute a visual opinion for deterministic checks.

## Continue Step 20

See the installed `skills/rex-teamlead/decision-advice.sh` header for the contract. The command issues at most two local POSTs or one hosted text POST and changes no team state. Exit 0 returns `advice`, `provider` and `reason`. Exit 1 indicates an unavailable or invalid service or dependency. Exit 2 indicates invalid input or configuration. Both write a JSON error to stderr.

Check a `same` suggestion against the evidence before grouping. Keep both sources and verdicts. For `distinct`, `outside`, `unclear` or any error, keep findings separate. An apparent scope change still needs the lead's assessment. Continue without a retry. Advice can never clear a blocker, change severity, authorize another repair, replace a judge or permit release.
