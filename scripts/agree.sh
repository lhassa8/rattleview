#!/bin/bash
# agree.sh [EVENTS [SEED]]: `rk compare` for every example, side by side. It also makes sure that this can fail:
# a Mac build of the to-do list with one small mistake has to be caught.
set -euo pipefail
cd "$(dirname "$0")/.."
events=${1:-100000} seed=${2:-1}
cargo build -q --release -p rk
rk=$PWD/target/release/rk
export CARGO_TARGET_DIR=$PWD/target/apps
logs=$(mktemp -d); trap 'rm -rf "$logs"' EXIT
names=() pids=()
for app in examples/*/rk.toml; do
  app=${app%/rk.toml}
  # Docker has the memory for about three proofs at once.
  while [ "$(jobs -rp | wc -l)" -ge 3 ]; do sleep 0.2; done
  "$rk" compare "$app" "$events" "$seed" > "$logs/${app##*/}" 2>&1 & names+=("${app##*/}") pids+=($!)
done
bad=0
for i in "${!pids[@]}"; do
  if wait "${pids[$i]}"; then grep '^SAME' "$logs/${names[$i]}"; else echo "FAIL  ${names[$i]}:"; head -40 "$logs/${names[$i]}" | cut -c1-600; bad=1; fi
done

# The mistake is made in what `rk` generated, which it makes again the next time.
made=examples/todo/target
sed -i '' 's/self\.draft\.trim()\.to_string()/self.draft.trim_start().to_string()/' "$made/rk/app/lib.rs"
grep -q 'self.draft.trim_start()' "$made/rk/app/lib.rs" || { echo "FAIL  the mistake wasn't made"; exit 1; }
cargo build -q --release --manifest-path "$made/compare/Cargo.toml"
"$CARGO_TARGET_DIR/release/compare-app-to-do" > "$logs/mac.txt" & mac=$!
docker run --rm --init --network none -v rattle-build:/work rattle-prove /work/prove/apps/app-to-do/compare > "$logs/rattle.txt"
wait $mac
if cmp -s "$logs/rattle.txt" "$logs/mac.txt"; then echo "FAIL  a mistake in the Mac's build wasn't caught"; bad=1
else
  line=$({ cmp "$logs/rattle.txt" "$logs/mac.txt" || true; } | sed 's/.* line //')
  echo "CAUGHT a mistake in the Mac's build, at event $(head -n "$line" "$logs/mac.txt" | grep -c '^event ')"
fi
exit $bad
