#!/usr/bin/env bash
# Return the demo to its starting state. Everything it writes is in work/.
set -euo pipefail

main() {
  rm -rf work
}

if [[ "${BASH_SOURCE[0]}" == "$0" ]]; then
  main
fi
