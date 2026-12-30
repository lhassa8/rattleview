#!/bin/bash
# Checks the proofs about rattleview's algorithms, with AnTT alone.
#
#   scripts/prove-model.sh ANTT_BINARY RATTLE_CHECKOUT/antt
set -euo pipefail
antt=$(realpath "$1") sources=$(realpath "$2")
cd "$(dirname "$0")/../crates/rattleview/model"
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
cp -R src "$work/src"
sed "s|@ANTT@|$sources|g" antt-project.json.in > "$work/antt-project.json"
ANTT_CACHE_DIR=${ANTT_CACHE_DIR:-$work/cache} "$antt" check "$work/src"
