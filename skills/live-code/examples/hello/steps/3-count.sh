#!/usr/bin/env bash
set -euo pipefail
if ! people=$(grep -c . work/names.txt); then
  echo "No names in work/names.txt. Run bash scripts/setup.sh first." >&2
  exit 1
fi
echo run >> work/runs.txt
runs=$(grep -c . work/runs.txt)
echo "Run $runs: greeted $people people"
