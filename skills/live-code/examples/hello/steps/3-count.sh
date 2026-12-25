#!/bin/sh
echo run >> work/runs.txt
runs=$(grep -c . work/runs.txt)
people=$(grep -c . work/names.txt)
echo "Run $runs: greeted $people people"
