#!/usr/bin/env bash
set -euo pipefail

main() {
  while read -r name; do
    echo "Hello, $name!"
  done < work/names.txt
}

if [[ "${BASH_SOURCE[0]}" == "$0" ]]; then
  main
fi
