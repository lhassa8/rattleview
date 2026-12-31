#!/bin/bash
# prove-mac.sh [MORE_APPS...]: tests `rk prove` with Open Rattle's Mac compiler, without Docker. It proves every example,
# a new app and any other app folders given, and checks that the broken copies in prove/kit.sh are refused for the
# right reason. OPEN_RATTLE has to name a checkout with a compiler in it: docs/PROOFS.md says how to build one.
set -uo pipefail
cd "$(dirname "$0")/.."
: "${OPEN_RATTLE:?has to name a checkout of Open Rattle with its Mac compiler built}"
cargo build -q --release || exit 1
rk=$PWD/target/release/rk logs=$(mktemp -d)
trap 'rm -rf "$logs"' EXIT

# proved NAME FOLDER
proved() {
  if "$rk" prove "$2" > "$logs/$1" 2>&1 && grep -q '^PROVED' "$logs/$1"; then echo "PROVED $1"; else echo "FAIL: $1 isn't proved:"; head -40 "$logs/$1"; return 1; fi
}

# refused APP NAME PATTERN SED: as in prove/kit.sh.
refused() {
  local from=examples/$1 at=$logs/$2.app
  mkdir "$at"; cp -R "$from/rk.toml" "$from/src" "$at"
  sed -i '' "$4" "$at/src/lib.rt"
  ! cmp -s "$at/src/lib.rt" "$from/src/lib.rt" || { echo "FAIL: the edit for $2 changed nothing"; return 1; }
  if "$rk" prove "$at" > "$logs/$2" 2>&1; then echo "FAIL: $2 is proved"; return 1; fi
  grep -q "$3" "$at/target/prove.log" 2> /dev/null || { echo "FAIL: $2 is refused, but not for that:"; head -30 "$logs/$2"; return 1; }
  echo "REFUSED $2: $(grep -m1 'lib.rt:[0-9]' "$logs/$2" | sed 's/.*lib.rt/lib.rt/' | cut -c1-120)"
}

jobs=() bad=0
start() { while [ "$(jobs -rp | wc -l)" -ge "${AT_ONCE:-3}" ]; do sleep 0.1; done; "$@" & jobs+=($!); }
# The first one prepares what all of them need.
proved counter examples/counter || exit 1
for it in examples/*/rk.toml; do it=$(dirname "$it"); [ "$it" = examples/counter ] || start proved "$(basename "$it")" "$it"; done
"$rk" new "$logs/new app" > /dev/null; start proved a_new_app "$logs/new app"
for it in "$@"; do start proved "$(basename "$it")" "$it"; done
broken=$(grep '^ *start refused ' scripts/prove/kit.sh)
[ "$(wc -l <<< "$broken")" -ge 15 ] || { echo "FAIL: prove/kit.sh has too few broken copies"; bad=1; }
eval "$broken"
for it in "${jobs[@]}"; do wait "$it" || bad=1; done
exit $bad
