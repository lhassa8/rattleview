#!/bin/bash
# prove.sh [APP...]: proves the kit and the examples with the real Rattle compiler, in Docker, and checks that
# broken copies of them are refused. Needs `rk setup` first, or your own compiler. The first run
# also proves Rattle's standard library, which takes about 17 minutes in 8 GB; a step is redone only if it changed.
set -euo pipefail
repo=$(cd "$(dirname "$0")/.." && pwd) volume=${RATTLE_VOLUME:-rattle-build}
docker volume inspect "$volume" > /dev/null 2>&1 && docker image inspect rattle-prove > /dev/null 2>&1 || { echo "no compiler yet: run scripts/prove/setup.sh" >&2; exit 1; }
exec docker run --rm --init --network none -v "$volume:/work" -v "$repo:/repo:ro" -e REPO=/repo -e OUT=/work/prove \
  -e CHECKOUT=/work/rattle/rattle -e RATTLE=/work/rattle/rattle/build/rattle rattle-prove bash /repo/scripts/prove/kit.sh "$@"
