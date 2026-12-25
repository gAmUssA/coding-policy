#!/usr/bin/env bash
set -euo pipefail

main() {
  echo "Hello, workshop!"
}

if [[ "${BASH_SOURCE[0]}" == "$0" ]]; then
  main
fi
