#!/bin/bash
# rattle.sh APP...: proves and builds scripts/agree/main.rs for each app with Rattle. Runs in the container
# that scripts/agree.sh starts. $MADE has the app's copy of it, as main_APP.rs.
source "${REPO:?}/scripts/prove/steps.sh"
source "$REPO/scripts/prove/apps.sh"
logic
library
prove_library rattlekit
for app in "$@"; do
  mkdir -p "$OUT/agree_$app.crate/src"
  cmp -s "${MADE:?}/main_$app.rs" "$OUT/agree_$app.crate/src/main.rs" || cp "$MADE/main_$app.rs" "$OUT/agree_$app.crate/src/main.rs"
  prove_app "$app" "$REPO/examples/$app"
  program_for "$app" "agree_$app"
done
