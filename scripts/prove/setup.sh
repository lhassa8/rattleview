#!/bin/bash
# setup.sh [--download]: gets what `rk prove` needs, once: Rattle's compiler, ready-made, and the part of its source
# that proofs read. They go into the Docker volume `rattle-build`. It is about 100 MB to download.
#
# Anthropic gives the compiler only as source. The one here is somebody else's build of it. Two people have built it
# on their own and got the same file, byte for byte, and this takes no other. It only ever runs in Docker, without a
# network. To build it yourself instead, which takes hours: scripts/prove/compiler.sh.
#
# It asks before it downloads that build. Without a terminal to ask in, it needs --download. Status 3 means that the
# user hasn't agreed to it.
set -euo pipefail
case "$*" in "" | --download) ;; *) echo "usage: setup.sh [--download]" >&2; exit 2;; esac
here=$(cd "$(dirname "$0")" && pwd) volume=${RATTLE_VOLUME:-rattle-build}
docker build -q -t rattle-prove "$here/image" > /dev/null
inside() { docker run --rm -i --init -v "$volume:/work" "$@"; }

if inside --network none rattle-prove test -x /work/rattle/rattle/build/rattle < /dev/null; then echo "Rattle's compiler is there already"; exit; fi
if [ "${1:-}" != --download ]; then
  cat <<'WHAT'
Anthropic publishes Rattle's compiler as source only, so there is no official build to install.

This can download an unofficial one, about 100 MB, which someone outside this project built:
  https://github.com/CS21B043/rattle-bench
A second person built the same file independently. It's used only if its SHA-256 matches the one we tested, and it
runs only in Docker, with the network off.

You can also build the compiler yourself, which takes a few hours. "Building it yourself" in docs/PROOFS.md says how:
  https://github.com/lhassa8/rattleview/blob/main/docs/PROOFS.md#building-it-yourself

WHAT
  [ -t 0 ] || exit 3
  read -r -p "Download the unofficial build? [y/N] " answer || { echo; exit 3; }
  case "$answer" in [yY] | [yY][eE][sS]) ;; *) exit 3;; esac
fi
echo "Getting Rattle's source and an unofficial build of its compiler"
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
