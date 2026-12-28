#!/bin/bash
# Phase 0's gate: every check that passes or fails on this Mac.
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

# The windows go one at a time, once the machine is quiet: they are timed.
for app in counter gate; do
  CHECK=1 target/release/$app > "$logs/$app" 2>&1; status=$?
  finish "$app" $status
  sed 's/^/      /' "$logs/$app" | cut -c1-170
done
[ "${1:-}" ] || echo "SKIP  corpus (no Rattle checkout given)"
[ "${2:-}" ] || echo "SKIP  model (no antt given)"
exit $failed
