#!/bin/sh
while read -r name; do
  echo "Hello, $name!"
done < work/names.txt
