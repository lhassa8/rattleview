#!/bin/bash
# agree.sh [EVENTS [SEED]]: sends each example the same random events twice, once compiled and proved by Rattle
# (x86-64 Linux, in Docker) and once as `rk bundle` compiles it for this Mac, and compares all that the shell would
# then read. Needs the compiler that scripts/prove/compiler.sh builds. If they differ, what the apps print stays in
# target/agree (about 750 MB).
#
# It also makes sure that it can fail: a Mac copy of the to-do list with one small mistake has to be caught.
set -euo pipefail
cd "$(dirname "$0")/.."
events=${1:-100000} seed=${2:-20261229}
[[ $events =~ ^[1-9][0-9]*$ && $seed =~ ^[1-9][0-9]*$ ]] || { echo "usage: agree.sh [EVENTS [SEED]]" >&2; exit 2; }
apps=(counter todo notes)
made=$PWD/target/agree
docker volume inspect rattle-build > /dev/null 2>&1 || { echo "no compiler yet: see scripts/prove/compiler.sh" >&2; exit 1; }
container() {
  docker run --rm --init -v rattle-build:/work -v "$PWD:/repo:ro" -e REPO=/repo -e MADE=/repo/target/agree -e OUT=/work/prove \
    -e CHECKOUT=/work/rattle/rattle -e RATTLE=/work/rattle/rattle/build/rattle rattle-build "$@"
}

mkdir -p "$made/src"
rm -f "$made"/*.txt
for app in "${apps[@]}" broken; do
  sed "s/APP::Main/$app::Main/; s/SEED_HERE/$seed/; s/EVENTS_HERE/$events/" scripts/agree/main.rs > "$made/main_$app.new"
  cmp -s "$made/main_$app.new" "$made/main_$app.rs" || cp "$made/main_$app.new" "$made/main_$app.rs"
  rm "$made/main_$app.new"
done

# The Mac's side: the very packages that `rk bundle` makes, with this program in place of the shell.
mac() {
  rm -rf "$made/broken"; mkdir -p "$made/broken"
  cp -R examples/todo/src "$made/broken/src"
  sed 's/^name = .*/name = "Broken"/' examples/todo/rk.toml > "$made/broken/rk.toml"
  sed -i '' 's/self\.draft\.trim()\.to_string()/self.draft.trim_start().to_string()/' "$made/broken/src/lib.rt"
  ! cmp -s "$made/broken/src/lib.rt" examples/todo/src/lib.rt || { echo "the mistake wasn't made"; return 1; }
  cargo build -q --release -p rk || return 1
  export CARGO_TARGET_DIR=$PWD/target/apps
  local folder app
  for folder in examples/counter examples/todo examples/notes "$made/broken"; do target/release/rk bundle "$folder" || return 1; done
  {
    printf '[package]\nname = "agree"\nversion = "0.0.0"\nedition = "2024"\npublish = false\n\n[workspace]\nexclude = ["broken"]\n\n'
    # As `rk` has it.
    printf '[profile.release]\noverflow-checks = true\npanic = "abort"\n\n[dependencies]\nrattlekit = { path = "../../crates/rattlekit" }\n'
    printf 'counter = { package = "app-counter", path = "../../examples/counter/target/rk" }\n'
    printf 'todo = { package = "app-to-do", path = "../../examples/todo/target/rk" }\n'
    printf 'notes = { package = "app-notes", path = "../../examples/notes/target/rk" }\n'
    printf 'broken = { package = "app-broken", path = "broken/target/rk" }\n'
    for app in "${apps[@]}" broken; do printf '\n[[bin]]\nname = "agree_%s"\npath = "main_%s.rs"\n' "$app" "$app"; done
  } > "$made/Cargo.toml"
  cp Cargo.lock "$made/Cargo.lock"
  cargo build -q --release --manifest-path "$made/Cargo.toml" || return 1
}

# The two don't wait for each other.
container bash /repo/scripts/agree/rattle.sh "${apps[@]}" > "$made/rattle.log" 2>&1 & rattle=$!
mac > "$made/mac.log" 2>&1 & mac=$!
bad=0
wait "$mac" || { echo "FAIL  the Mac's build:"; tail -40 "$made/mac.log"; bad=1; }
wait "$rattle" || { echo "FAIL  Rattle's build:"; tail -40 "$made/rattle.log" | cut -c1-400; bad=1; }
[ $bad = 0 ] || exit 1

pids=()
for app in "${apps[@]}"; do container "/work/prove/agree_$app" > "$made/$app.rattle.txt" & pids+=($!); done
for app in "${apps[@]}" broken; do "target/apps/release/agree_$app" > "$made/$app.mac.txt" & pids+=($!); done
for pid in "${pids[@]}"; do wait "$pid" || { echo "FAIL  a program stopped early"; bad=1; }; done

# compare NAME A B: whether both are whole and the same, or else where they first differ.
compare() {
  local file at
  for file in "$2" "$3"; do
    [ "$(tail -1 "$file")" = "done $events " ] && [ "$(grep -c '^event ' "$file")" = "$events" ] || { echo "$1: $file isn't whole"; return 2; }
  done
  cmp -s "$2" "$3" && return 0
  at=$(cmp "$2" "$3" | sed 's/.* line //')
  echo "$1: line $at differs, after"
  for file in "$2" "$3"; do head -n "$at" "$file" | grep '^event ' | tail -1 | cut -c1-300; sed -n "${at}p" "$file" | cut -c1-600; done
  return 1
}
for app in "${apps[@]}"; do
  if compare "$app" "$made/$app.rattle.txt" "$made/$app.mac.txt"; then
    echo "AGREE  $app: $events events, $(($(wc -c < "$made/$app.mac.txt") / 1000000)) MB the same"
  else bad=1; fi
done
status=0; compare broken "$made/todo.rattle.txt" "$made/broken.mac.txt" > "$made/broken.log" || status=$?
if [ $status = 1 ]; then echo "CAUGHT a copy with a mistake, at event $(sed -n 's/^event \([0-9]*\).*/\1/p' "$made/broken.log" | head -1)"
else echo "FAIL  the copy with a mistake wasn't caught"; bad=1; fi
[ $bad = 1 ] || rm "$made"/*.txt
exit $bad
