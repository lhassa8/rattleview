#!/bin/bash
# compiler.sh RATTLE_CHECKOUT: builds the Rattle compiler in Docker, into the volume `rattle-build`.
#
# It took 3 h 24 min on an 8-core M2 whose Docker had 18 GB of memory and 16 GB of swap, and about 25 GB of disk.
# Docker has to run x86-64 programs with Rosetta, which has AVX2. A finished stage is kept, so run it again
# after a failure. The log is `docker logs rattle-build`.
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd) checkout=$(cd "$1" && pwd)
# The one that the kit is tested with.
wanted=3237c1496bb7566637d2bacf51c67d8c984d4e56
[ "$(git -C "$checkout" rev-parse HEAD)" = $wanted ] || { echo "$1 has to be at $wanted: docs/PROOFS.md says how to get it" >&2; exit 1; }
docker build -q -t rattle-build "$here/compiler"
docker run --rm --platform linux/amd64 debian:trixie-slim grep -qwm1 avx2 /proc/cpuinfo || { echo "no AVX2 under Docker's x86-64" >&2; exit 1; }
if docker run --rm -v rattle-build:/work rattle-build test -x /work/rattle/rattle/build/rattle; then echo "the volume rattle-build has a compiler already"; exit; fi
docker run --rm -v rattle-build:/work -v "$checkout:/src:ro" -u root rattle-build bash -c 'chown b /work; [ -d /work/rattle ] ||
  setpriv --reuid=b --regid=b --clear-groups env HOME=/home/b bash -c "git config --global --add safe.directory \"*\"; git clone -q file:///src /work/rattle"'
docker rm rattle-build > /dev/null 2>&1 || true
docker run --init --name rattle-build -v rattle-build:/work -v "$here/compiler:/ctl:ro" rattle-build /ctl/drive.sh
