#!/bin/bash
# prove.sh [APP...]: proves the kit and the examples with the real Rattle compiler, in Docker, and checks that
# broken copies of the counter are refused. Needs the compiler that scripts/prove/compiler.sh builds. The first run
# also proves Rattle's standard library, which takes about 12 minutes and 12 GB; a step is redone only if it changed.
set -euo pipefail
repo=$(cd "$(dirname "$0")/.." && pwd)
docker volume inspect rattle-build > /dev/null 2>&1 || { echo "no compiler yet: see scripts/prove/compiler.sh" >&2; exit 1; }
exec docker run --rm --init -v rattle-build:/work -v "$repo:/repo:ro" -e REPO=/repo -e OUT=/work/prove \
  -e CHECKOUT=/work/rattle/rattle -e RATTLE=/work/rattle/rattle/build/rattle rattle-build bash /repo/scripts/prove/kit.sh "$@"
