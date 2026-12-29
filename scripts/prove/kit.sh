#!/bin/bash
# Proves the kit and the apps, and checks that broken copies of the counter get no proof. Runs in the
# container that scripts/prove.sh starts, where this repository is at $REPO.
#
#   kit.sh            everything
#   kit.sh APP...     only those examples
source "${REPO:?}/scripts/prove/steps.sh"
folder[rattlekit]=$REPO/crates/rattlekit deps[rattlekit]="core std"

# prove_library CRATE: every function's contract and every type's invariant, for all inputs.
prove_library() { compile "$1"; contracts "$1"; theorem "$1"; typing "$1"; }

# app CRATE FOLDER: proves an app's crate, and then a program with a total `main` that runs the app's
# methods. A trait can't say that its methods end, so that `main` is what needs each app's to.
app() {
  local crate=$1 main=main_$1
  folder[$crate]=$2 deps[$crate]="core std rattlekit"
  prove_library "$crate" || return 1
  folder[$main]=$OUT/$main.crate deps[$main]="core std rattlekit $crate"
  mkdir -p "$OUT/$main.crate/src" "$OUT/$main.crate/proofs"
  sed "s/APP/$crate/" "$REPO/scripts/prove/main.rt" > "$OUT/$main.crate/src/main.rt"
  cp "$REPO/scripts/prove/main.antt" "$OUT/$main.crate/proofs/Lib.antt"
  compile "$main" && program "$main" || return 1
  "$OUT/$main" || { echo "the proved program of $crate exits with $?"; return 1; }
  echo "PROVED $crate"
}

# refused NAME PATTERN SED: a copy of the counter, edited so, has to fail with a message like that.
refused() {
  local name=broken_$1 at=$OUT/broken_$1.crate log=$OUT/broken_$1.txt
  rm -rf "$at"; cp -R "$REPO/examples/counter" "$at"; rm -rf "$at/target"
  sed -i "$3" "$at/src/lib.rt"
  ! cmp -s "$at/src/lib.rt" "$REPO/examples/counter/src/lib.rt" || { echo "the edit for $1 changed nothing"; return 1; }
  if (app "$name" "$at") > "$log" 2>&1; then echo "FAIL: $1 is proved"; return 1; fi
  grep -q "$2" "$log" || { echo "FAIL: $1 is refused, but not for that:"; head -30 "$log"; return 1; }
  echo "REFUSED $1: $(grep -m1 "$2" "$log" | sed 's/^ *//' | cut -c1-150)"
}

logic
library
prove_library rattlekit
echo "PROVED rattlekit"
apps=("$@"); [ $# -gt 0 ] || apps=(counter todo notes)
for it in "${apps[@]}"; do app "$it" "$REPO/examples/$it"; done
if [[ " ${apps[*]} " = *" counter "* ]]; then
  refused no_limit 'within\|invariant_of' 's/self.count = if LIMIT - self.count < step { LIMIT } else { self.count + step };/self.count = self.count.saturating_add(step);/'
  refused overflow 'overflow_sub' 's/if self.count < step { 0 } else { self.count - step }/self.count - step/'
  refused endless 'smaller\|measure' 's/^        let step = if self.by_ten { 10 } else { 1 };/        let step = if self.by_ten { 10 } else { 1 }; while step > 0 {}/'
  refused not_total '`Counter::update` lets it run forever or panic' '/fn update/{x;s/.*//;x}; /#\[total\]/{N;/fn update/s/ *#\[total\]\n//}'
fi
