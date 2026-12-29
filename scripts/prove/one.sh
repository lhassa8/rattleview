#!/bin/bash
# one.sh NAME: proves the app in /app, whose folder in $OUT/apps is NAME. If /made has a main.rs, it also proves and
# builds that as the program `compare`, for `rk compare`. `rk prove` starts this in its container and reads what it prints.
source "${REPO:?}/scripts/prove/steps.sh"
source "$REPO/scripts/prove/apps.sh"
prove_kit
into "${1:?}"
prove_app /app
if [ -e /made/main.rs ]; then
  mkdir -p "$OUT/compare.crate/src"
  cp /made/main.rs "$OUT/compare.crate/src/main.rs"
  program_for compare
fi
echo PROVED
