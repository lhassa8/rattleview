#!/bin/bash
# setup.sh: gets what `rk prove` needs, once: Rattle's compiler, ready-made, and the part of its source that proofs
# read. They go into the Docker volume `rattle-build`. It is about 100 MB to download.
#
# Anthropic gives the compiler only as source. The one here is somebody else's build of it. Two people have built it
# on their own and got the same file, byte for byte, and this takes no other. It only ever runs in Docker, without a
# network. To build it yourself instead, which takes hours: scripts/prove/compiler.sh.
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd) volume=${RATTLE_VOLUME:-rattle-build}
docker build -q -t rattle-prove "$here/image" > /dev/null
inside() { docker run --rm -i --init -v "$volume:/work" "$@"; }

if inside --network none rattle-prove test -x /work/rattle/rattle/build/rattle; then echo "Rattle's compiler is there already"; exit; fi
echo "Getting Rattle's source and its compiler"
inside rattle-prove bash -s <<'IN'
set -euo pipefail
commit=3237c1496bb7566637d2bacf51c67d8c984d4e56
compiler=f33002fbf311d44a0c1d4df229dbcbed5bdb06e401a992fb12f615fdc35747e0
name=rattle-3237c1496-x86_64-linux
rm -rf /work/rattle.new && git init -q /work/rattle.new && cd /work/rattle.new
git remote add origin https://github.com/anthropics/rattle
git sparse-checkout set antt/lib antt/port antt/third_party rattle/antt rattle/bazel rattle/bootstrap rattle/library rattle/logic rattle/third_party x86-model
git fetch -q --depth 1 --filter=blob:none origin $commit
git -c advice.detachedHead=false checkout -q FETCH_HEAD
curl -fsSL --retry 3 "https://github.com/CS21B043/rattle-bench/releases/download/rattle-3237c1496/$name.tar.zst" | zstd -dc | tar -xf - -C /tmp
echo "$compiler  /tmp/$name/rattle" | sha256sum --check --quiet || { echo "that isn't the compiler that this is tested with, so it isn't used" >&2; exit 1; }
cd rattle && mkdir build
install -m 755 "/tmp/$name/rattle" build/rattle
source bootstrap/steps.sh
write_call_table build/call-table/src
broken=$(find -L antt/lib antt/port logic library build/call-table -type l)
[ -z "$broken" ] || { echo "files of Rattle's are missing:"; echo "$broken"; exit 1; } >&2
mv /work/rattle.new /work/rattle
IN
echo "Trying it, without a network"
inside --network none rattle-prove bash -c 'cd /work/rattle/rattle && build/rattle interface --crate-name core --library-crates core --output /tmp/core.rti --codegen-output /tmp/core.rtc library/core/src/lib.rt' ||
  { echo "the compiler doesn't run here. It needs AVX2, so turn on Rosetta in Docker's settings, under General" >&2; exit 1; }
echo "Rattle's compiler is ready"
