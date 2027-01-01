#!/bin/bash
# Every check that passes or fails on this Mac.
#
#   scripts/gate.sh [RATTLE_CHECKOUT [ANTT_BINARY]]
#
# Given a checkout of github.com/anthropics/rattle, it also compares the
# eraser with Rattle's own programs, and given antt, checks the model's proofs.
# It opens windows for a few seconds, so leave the Mac alone meanwhile.
set -uo pipefail
cd "$(dirname "$0")/.."
logs=$(mktemp -d)
trap 'rm -rf "$logs"' EXIT
cargo build -q --release --all-targets || exit 1

# These don't touch each other, so they run side by side.
names=() pids=()
start() { local name=$1; shift; "$@" > "$logs/$name" 2>&1 & names+=("$name") pids+=($!); }
start tests cargo test -q --release
start docs scripts/docs.py
start clippy cargo clippy -q --release --all-targets -- -D warnings
[ "${2:-}" ] && start model scripts/prove-model.sh "$2" "$1/antt"
[ "${1:-}" ] && start corpus scripts/corpus.py "$1/rattle"
failed=0
finish() { if [ "$2" = 0 ]; then echo "PASS  $1"; else echo "FAIL  $1"; failed=1; fi; }
for i in "${!pids[@]}"; do
  wait "${pids[$i]}"; status=$?
  finish "${names[$i]}" $status
  [ $status = 0 ] || tail -30 "$logs/${names[$i]}"
  grep -hE '^(programs|files erased)' "$logs/${names[$i]}" | sed 's/^/      /'
done

# The apps check themselves, one window at a time: the caret is in one of them.
# They share a target folder, so that the kit is built once for all.
export CARGO_TARGET_DIR=$PWD/target/apps
rk=target/release/rk
fresh=$logs/fresh
"$rk" new "$fresh" > /dev/null || failed=1
# Those in `scripts/checks` are only here for what no example does.
for app in $(dirname examples/*/rk.toml scripts/checks/*/rk.toml) "$fresh"; do
  name=rk-$(basename "$app")
  "$rk" check "$app" > "$logs/$name" 2>&1; status=$?
  finish "$name" $status
  grep -c ' PASS ' "$logs/$name" | sed 's/$/ steps passed/; s/^/      /'
  [ $status = 0 ] || grep -v ' PASS ' "$logs/$name" | tail -30 | cut -c1-200
done

# And are used at random, with another seed each day.
for app in $(dirname examples/*/rk.toml scripts/checks/*/rk.toml); do
  name=shake-$(basename "$app") seed=$(date +%Y%m%d)
  "$rk" shake "$app" 250 "$seed" > "$logs/$name" 2>&1; status=$?
  finish "$name" $status
  [ $status = 0 ] || { echo "      seed $seed"; tail -30 "$logs/$name" | cut -c1-400; }
done

# The bundle is optimized, which is another build.
bundle() {
  "$rk" bundle examples/todo && plutil -lint "examples/todo/target/To Do.app/Contents/Info.plist" &&
    CHECK=1 "examples/todo/target/To Do.app/Contents/MacOS/To Do" &&
    # This one brings a picture, which it has to find in itself.
    "$rk" bundle examples/diary && cmp examples/diary/{pictures,target/Diary.app/Contents/Resources/pictures}/empty.png &&
    CHECK=1 examples/diary/target/Diary.app/Contents/MacOS/Diary
}
bundle > "$logs/bundle" 2>&1; status=$?
finish bundle $status
[ $status = 0 ] || grep -v ' PASS ' "$logs/bundle" | tail -30 | cut -c1-200

# What the shell does with a real server: one in the same process, which misbehaves.
CHECK=net target/release/gate > "$logs/net" 2>&1; status=$?
finish net $status
grep -c ' PASS ' "$logs/net" | sed 's/$/ checks passed/; s/^/      /'
[ $status = 0 ] || grep -v ' PASS ' "$logs/net" | tail -30 | cut -c1-300

# Last, once the machine is quiet: this one is timed.
CHECK=1 target/release/gate > "$logs/gate" 2>&1; status=$?
finish speed $status
sed 's/^/      /' "$logs/gate" | cut -c1-170
[ "${1:-}" ] || echo "SKIP  corpus (no Rattle checkout given)"
[ "${2:-}" ] || echo "SKIP  model (no antt given)"
exit $failed
