#!/bin/bash
# library.sh: proves Rattle's own library, once. `rk library` starts this in its container. A step that is done stays
# done, so it can be stopped and started again.
source "${REPO:?}/scripts/prove/steps.sh"
source "$REPO/scripts/prove/apps.sh"
if is_library_busy; then echo "It is being proved already"; exit 1; fi
prove_kit
echo "PROVED Rattle's library and the kit"
