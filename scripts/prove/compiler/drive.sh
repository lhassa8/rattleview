#!/bin/bash
# The stages of rattle/bootstrap.sh, unchanged in content, but a finished stage is kept across restarts,
# and stage 1 is run by a native arm64 antt rather than the emulated one.
set -euo pipefail
cd /work/rattle/rattle
source bootstrap/steps.sh
export ANTT_CACHE_DIR=$PWD/build/stage1/antt-cache RUN_UNDER=/ctl/slot.sh
say() { echo "$(date -u +%FT%TZ) $*"; }
finished() { [ -e "build/$1.done" ]; }
finish() { say "$1 done"; touch "build/$1.done"; }
mkdir -p build/stage1
if ! finished 0; then
  say "Stage 0"
  build_antt
  (unset RUSTC_WRAPPER RUSTFLAGS; env -C ../antt CARGO_TARGET_DIR=/work/antt-arm cargo build --release --package antt)
  install /work/antt-arm/release/antt build/cargo/release/antt
  file build/cargo/release/antt || true
  generate_sources
  bootstrap/mounts/generate.sh
  finish 0
fi
if ! finished 1; then say "Stage 1"; compile_with_antt build/stage1/bootstrap; finish 1; fi
if ! finished 2; then
  say "Stage 2"; rm -rf build/stage2; mkdir build/stage2
  compile_with_prover build/stage1/bootstrap build/stage2
  build_image
  link build/stage1/bootstrap build/stage2 rattle --image $image
  finish 2
fi
if ! finished 3; then
  say "Stage 3"; rm -rf build/stage3; mkdir build/stage3
  optimize build/stage2/rattle build/stage3
  link build/stage2/rattle build/stage3 rattle --image $image
  finish 3
fi
for stage in 4 5; do
  finished $stage && continue
  say "Stage $stage"; rm -rf build/stage$stage; mkdir build/stage$stage
  optimize build/stage$((stage - 1))/rattle build/stage$stage -O3 --profile compiler/cli/rattle/profile.txt
  link build/stage$((stage - 1))/rattle build/stage$stage rattle --image $image
  finish $stage
done
diff --recursive --brief build/stage4 build/stage5
install build/stage5/rattle build/rattle
say "ALL DONE: stages 4 and 5 are equal"
sha256sum build/rattle
