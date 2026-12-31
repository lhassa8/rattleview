#!/bin/bash
# Proves the kit and the apps, and checks that broken copies of them get no proof. Runs in the
# container that scripts/prove.sh starts, where this repository is at $REPO.
#
#   kit.sh            everything
#   kit.sh APP...     only those examples
source "${REPO:?}/scripts/prove/steps.sh"
source "$REPO/scripts/prove/apps.sh"
SHARED=$OUT LOGS=$(mktemp -d)

# proved NAME FOLDER
proved() {
  if (into "$1" && prove_app "$2") > "$LOGS/$1" 2>&1; then echo "PROVED $1"; else echo "FAIL: $1 isn't proved:"; head -60 "$LOGS/$1"; return 1; fi
}

# refused APP NAME PATTERN SED: a copy of that example, edited so, has to fail with a message like that.
refused() {
  local from=$REPO/examples/$1/src; shift
  local at=$LOGS/$1.app log=$LOGS/broken_$1
  mkdir "$at"; cp -R "$from" "$at/src"
  sed -i "$3" "$at/src/lib.rt"
  ! cmp -s "$at/src/lib.rt" "$from/lib.rt" || { echo "FAIL: the edit for $1 changed nothing"; return 1; }
  if (into "broken_$1" && prove_app "$at") > "$log" 2>&1; then echo "FAIL: $1 is proved"; return 1; fi
  grep -q "$2" "$log" || { echo "FAIL: $1 is refused, but not for that:"; head -30 "$log"; return 1; }
  echo "REFUSED $1: $(grep -m1 "$2" "$log" | sed 's/^ *//' | cut -c1-150)"
}

prove_kit
echo "PROVED rattleview"
apps=("$@")
[ $# -gt 0 ] || for it in "$REPO"/examples/*/rk.toml; do it=${it%/rk.toml}; apps+=("${it##*/}"); done
# They need nothing of each other, so some run at once: as many as the memory is for.
jobs=() bad=0
start() { while [ "$(jobs -rp | wc -l)" -ge "${AT_ONCE:-3}" ]; do sleep 0.1; done; OUT=$SHARED "$@" & jobs+=($!); }
for it in "${apps[@]}"; do start proved "$it" "$REPO/examples/$it"; done
# What `rk new` starts an app with.
mkdir -p "$LOGS/fresh/src"; cp "$REPO/crates/rk/src/new.rt" "$LOGS/fresh/src/lib.rt"
[ $# -gt 0 ] || start proved a_new_app "$LOGS/fresh"
if [[ " ${apps[*]} " = *" counter "* ]]; then
  start refused counter no_limit 'within\|invariant_of' 's/self.count = if LIMIT - self.count < step { LIMIT } else { self.count + step };/self.count = self.count.saturating_add(step);/'
  start refused counter overflow 'overflow_sub' 's/if self.count < step { 0 } else { self.count - step }/self.count - step/'
  start refused counter endless 'smaller\|measure' 's/^        let step = if self.by_ten { 10 } else { 1 };/        let step = if self.by_ten { 10 } else { 1 }; while step > 0 {}/'
  start refused counter not_total '`Counter::update` lets it run forever or panic' '/fn update/{x;s/.*//;x;}; /#\[total\]/{N;/fn update/s/ *#\[total\]\n//;}'
  start refused counter unlimited_data 'invariant_of' 's/count.min(LIMIT)/count/'
fi
if [[ " ${apps[*]} " = *" spending "* ]]; then
  start refused spending stale_choice 'invariant_of' 's/^            self.chosen = None;$//'
  start refused spending wrong_row 'remove-entry-allowed' 's/if row < self.entries.len() {/if row <= self.entries.len() {/'
fi
if [[ " ${apps[*]} " = *" countdown "* ]]; then
  start refused countdown long_sleep 'overflow_sub' 's/self.left.saturating_sub(ms)/self.left - ms/'
fi
if [[ " ${apps[*]} " = *" vale "* ]]; then
  start refused vale full_barn 'invariant_of' 's/saturating_add(coins).min(MOST_COINS)/saturating_add(coins)/'
fi
if [[ " ${apps[*]} " = *" diary "* ]]; then
  start refused diary first_day 'overflow_sub' 's/self.shown().saturating_sub(1)/self.shown() - 1/'
fi
if [[ " ${apps[*]} " = *" todo "* ]]; then
  start refused todo wrong_place 'remove-task-allowed' 's/if from < self.tasks.len() {/if from <= self.tasks.len() {/; s/let to = to.min(self.tasks.len());/let to = to + 1;/'
fi
if [[ " ${apps[*]} " = *" water "* ]]; then
  start refused water no_goal 'invariant_of' 's/self.goal = value.max(1).min(HIGHEST_GOAL)/self.goal = value.min(HIGHEST_GOAL)/'
  start refused water big_glass 'result' 's/_ => 330,/_ => 3300,/'
fi
if [[ " ${apps[*]} " = *" sketch "* ]]; then
  start refused sketch far_pen 'overflow_add' 's/from.x.saturating_add(x)/from.x + x/'
fi
if [[ " ${apps[*]} " = *" weather "* ]]; then
  start refused weather any_heat 'overflow_sub' 's/let range = most.saturating_sub(least)/let range = most - least/'
fi
if [[ " ${apps[*]} " = *" books "* ]]; then
  start refused books no_such_column 'invariant_of' 's/self.column = saved.column.min(2);/self.column = saved.column;/'
fi
for it in "${jobs[@]}"; do wait "$it" || bad=1; done
rm -rf "$LOGS"
echo "most memory at once: $(($(cat /sys/fs/cgroup/memory.peak 2> /dev/null || echo 0) / 1048576)) MB"
exit $bad
