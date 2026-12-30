#!/bin/bash
# one.sh NAME: proves the app in /app, whose folder in $OUT/apps is NAME. If /made has a main.rs, it also proves and
# builds that as the program `compare`, for `rk compare`. `rk prove` starts this in its container and reads what it
# prints. As long as Rattle's library isn't proved, the app's proof counts on it, and there is no program.
source "${REPO:?}/scripts/prove/steps.sh"
source "$REPO/scripts/prove/apps.sh"
if is_library_busy; then echo "LIBRARY BUSY"; exit 1; fi
prepare_kit
EARLY=yes
if is_library_proved; then EARLY=; elif [ -e /made/main.rs ]; then echo "LIBRARY NEEDED"; exit 1; fi
into "${1:?}"
prove_app /app
if [ -e /made/main.rs ]; then
  mkdir -p "$OUT/compare.crate/src"
  cp /made/main.rs "$OUT/compare.crate/src/main.rs"
  program_for compare
fi
echo "PROVED${EARLY:+ EARLY}"
