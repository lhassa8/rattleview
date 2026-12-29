#!/bin/bash
# RUN_UNDER hook: at most $(cat /work/slots) `object` steps at once, so memory holds.
[ "${2:-}" = object ] || exec "$@"
while :; do
  n=$(cat /work/slots 2>/dev/null || echo 4)
  for ((i = 0; i < n; i++)); do
    exec 9> "/work/slot.$i"
    if flock -n 9; then "$@" 9>&-; exit; fi
  done
  sleep 0.5
done
