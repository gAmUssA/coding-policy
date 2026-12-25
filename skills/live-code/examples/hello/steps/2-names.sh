#!/usr/bin/env bash
set -euo pipefail
while read -r name; do
  echo "Hello, $name!"
done < work/names.txt
