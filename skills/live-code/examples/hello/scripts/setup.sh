#!/usr/bin/env bash
# Create the presenter's working copy and its sample data in work/.
set -euo pipefail
mkdir -p work
cp steps/1-hello.sh work/greet.sh
printf 'Ada\nGrace\n' > work/names.txt
