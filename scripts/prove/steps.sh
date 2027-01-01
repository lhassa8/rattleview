#!/bin/bash
# The steps that prove crates, as in Rattle's bazel/proofs.bzl but without Bazel. Runs in the container
# that scripts/prove.sh starts. A step is skipped while its inputs and its command stay the same.
#
#   RATTLE    the compiler      CHECKOUT  Rattle's own folder `rattle/`, after its bootstrap
#   OUT       what the steps write
set -euo pipefail
shopt -s inherit_errexit
export LC_ALL=C
: "${RATTLE:?}" "${CHECKOUT:?}" "${OUT:?}"
LIBRARY=(core os access heap global alloc std)
THREADS=${THREADS:-8}
mkdir -p "$OUT"

declare -A folder deps depth unproved
folder() { echo "${folder[$1]}"; }
for it in "${LIBRARY[@]}"; do folder[$it]=$CHECKOUT/library/$it; done
deps[core]= deps[os]=core deps[access]="core os" deps[heap]="core access os" deps[global]=core
deps[alloc]="core global" deps[std]="core access alloc global heap os"
depth[core]=2 depth[os]=1 depth[access]=0 depth[heap]=4 depth[alloc]=6 depth[std]=9
unproved[core]="any-outline-unproved mem-unproved object-unproved slice-disjoint-unproved"
unproved[alloc]="alloc-unproved object-unproved vec-unproved"
unproved[std]="error-unproved object-unproved rc-object-counts-unproved string-unproved sync-arc-object-counts-unproved"

is_library() { [[ " ${LIBRARY[*]} " = *" $1 "* ]]; }
root() { ls "$(folder "$1")"/src/{lib.rt,main.rt,main.rs} 2> /dev/null | head -1; }

# below CRATE: every crate under it, each after its own dependencies.
below() {
  local -A seen
  visit() { local it; for it in ${deps[$1]:-}; do [ "${seen[$it]:-}" ] || { visit "$it"; seen[$it]=1; echo "$it"; }; done; }
  visit "$1"
}

# digest INPUT: what an input is, for a key. What a step wrote has a key already, which says all that it was made
# from, and is quicker to read than the hundreds of megabytes that some are.
digest() {
  local key=$1.key
  case $1 in *.contracts.*) key=${1%.*}.key ;; esac
  if [ -f "$key" ]; then echo "$1"; cat "$key"; else find -L "$1" -type f -print0 | sort -z | xargs -0 -r sha256sum; fi
}

# run OUTPUT INPUT... -- STEP ARGUMENT...
run() {
  local output=$1 inputs=() key start=$SECONDS; shift
  while [ "$1" != -- ]; do inputs+=("$1"); shift; done; shift
  key=$({ stat -c '%s %Y' "$RATTLE"; printf '%s\0' "$@"; for it in "${inputs[@]}"; do digest "$it"; done; } | sha256sum)
  if [ -e "$output" ] && [ "$(cat "$output.key" 2> /dev/null)" = "$key" ]; then return; fi
  # In a shell of its own: only asks whether all is done.
  if [ "${ONLY_ASK:-}" ]; then exit 1; fi
  rm -rf "$output" "$output.key" "$output.cache"
  if ! "$RATTLE" "$1" --output "$output" "${@:2}" > "$output.log" 2>&1; then
    cat "$output.log"; echo "FAILED ${output##*/} after $((SECONDS - start)) s"
    # Not `return`: where the caller is part of a condition, bash goes on after a command that failed, and no step
    # may follow this one. Whoever wants to go on calls this in a shell of its own.
    exit 1
  fi
  rm -rf "$output.cache"
  echo "$key" > "$output.key"
  echo "  ${output##*/}: $((SECONDS - start)) s"
}

LIBS_BASE="std native collections seplogic RattleIntegers RattleTrees RattleIeee RattleLanguage RattleTypeCheck RattleMemory
  RattleDenotation RattleMachine RattleGuarantees RattleLinuxInputs RattleAssembly RattleRoutines RattleCallTable RattleLinux
  RattleAssertions RattleTriples RattleOwnership RattleSpecs RattleLinuxSignatures RattleDescriptions RattleGenerated RattleSep
  RattleTypes RattleContracts RattleStatements RattleCoroutines RattleTyping RattleFutures RattleGlue reals RattleFloats
  RattleForeign RattleSwapping text RattleChecker RattleLinuxDescriptors RattleReordering RattleLinuxHost"
logic_folder() {
  case $1 in
    std) echo antt/lib ;; native) echo antt/lib/native ;; text) echo antt/lib/native-text ;; reals) echo antt/lib/reals ;;
    collections | seplogic) echo "antt/port/$1" ;; RattleCallTable) echo build/call-table ;;
    *) sed -En "s|.*\"//(logic/[^\"]*)\": *\"$1\".*|\1|p" "$CHECKOUT/bazel/BUILD.bazel" | head -1 ;;
  esac
}

# The logic, once without the platform's proofs, for crates, and once with them, for verdicts.
logic() {
  local name at words=()
  cd "$CHECKOUT"
  [ -d build/call-table/src ] || { echo "no build/call-table: run the bootstrap first" >&2; return 1; }
  if [ ! -e "$OUT/linux.hashes" ]; then
    for name in $LIBS_BASE; do
      at=$(logic_folder "$name")
      [ -d "$at/src" ] || { echo "no folder for $name" >&2; return 1; }
      bash bazel/hash_library.sh "$name" "$at/src" $(find -L "$at/src" -name '*.antt' -printf '%P\n' | sort)
    done > "$OUT/linux.hashes.new"
    grep -v '^RattleLinuxHost ' "$OUT/linux.hashes.new" > "$OUT/crate.hashes"
    mv "$OUT/linux.hashes.new" "$OUT/linux.hashes"
  fi
  LOGIC=(--logic-hashes "$OUT/crate.hashes")
  for name in $LIBS_BASE; do
    [ "$name" = RattleLinuxHost ] || LOGIC+=(--logic "$name=$CHECKOUT/$(logic_folder "$name")/src")
  done
  LINUX=(--logic-hashes "$OUT/linux.hashes" "${LOGIC[@]:2}" --logic "RattleLinuxHost=$CHECKOUT/$(logic_folder RattleLinuxHost)/src")
  if [ ! -e "$OUT/logic.done" ]; then
    rm -rf "$OUT/logic" "$OUT/linux"; mkdir "$OUT/logic"
    "$RATTLE" logic --crate-name logic --output "$OUT/logic" --threads "$THREADS" "${LOGIC[@]}"
    cp -R "$OUT/logic" "$OUT/linux"
    "$RATTLE" logic --crate-name logic --output "$OUT/linux" --threads "$THREADS" "${LINUX[@]}"
    touch "$OUT/logic.done"; echo "  logic: $SECONDS s"
  fi
}

own_words() { echo "--crate-name $1"; if is_library "$1"; then echo "--library-crates $1"; fi; }

# compile CRATE: its interface and its bodies.
compile() {
  local crate=$1 it words=() inputs=()
  for it in ${deps[$crate]:-}; do words+=(--interface "$OUT/$it.rti" --codegen-interface "$OUT/$it.rtc"); inputs+=("$OUT/$it.rti" "$OUT/$it.rtc"); done
  run "$OUT/$crate.rti" "$(folder "$crate")/src" "${inputs[@]}" -- interface $(own_words "$crate") --codegen-output "$OUT/$crate.rtc" "${words[@]}" "$(root "$crate")"
  run "$OUT/$crate.rtb" "$(folder "$crate")/src" "${inputs[@]}" -- bodies $(own_words "$crate") --export-output "$OUT/$crate.rtg" "${words[@]}" "$(root "$crate")"
}

# files OPTION FOLDER: the options for the files of specs/ and lemmas/, or of proofs/.
files() {
  local option=$1 at=$2 kind=$3 file
  if [ "$kind" = specs ]; then
    [ ! -d "$at/specs" ] || find "$at/specs" -name '*.antt' -printf "$option\n%P=%p\n" 
    [ ! -d "$at/lemmas" ] || find "$at/lemmas" -name '*.antt' -printf "$option\nLemmas/%P=%p\n"
    [ ! -e "$at/proofs/Impls.antt" ] || printf '%s\n%s\n' "$option" "../proofs/Impls.antt=$at/proofs/Impls.antt"
    [ ! -d "$at/proofs/Impls" ] || find "$at/proofs/Impls" -name '*.antt' -printf "$option\n../proofs/Impls/%P=%p\n"
  else
    [ ! -d "$at/proofs" ] || find "$at/proofs" -name '*.antt' -printf "$option\n%P=%p\n"
  fi
}

# prepare CRATE: sets `common`, what its proving steps share, and `read`, the files that they read.
prepare() {
  local crate=$1 it wanted
  common=(--threads "$THREADS" "${LOGIC[@]}" --checked-logic "$OUT/logic" --untracked)
  [ -z "${depth[$crate]:-}" ] || common+=(--max-type-depth "${depth[$crate]}")
  read=()
  # Its constants may need its dependencies' layouts.
  for it in ${deps[$crate]:-}; do common+=(--interface "$OUT/$it.rti" --codegen-interface "$OUT/$it.rtc"); read+=("$OUT/$it.rti" "$OUT/$it.rtc"); done
  wanted=" ${deps[$crate]:-} "
  for it in $(below "$crate"); do
    if is_library "$it" || [[ $wanted = *" $it "* ]]; then common+=(--contracts "$OUT/$it.contracts"); read+=("$OUT/$it.contracts" "$OUT/$it.contracts.below"); fi
  done
}

contracts() {
  local crate=$1 common read specs libraries
  prepare "$crate"
  mapfile -t specs < <(files --antt "$(folder "$crate")" specs)
  libraries=$(for it in $(below "$crate") "$crate"; do if is_library "$it"; then echo "$it"; fi; done | paste -sd,)
  run "$OUT/$crate.contracts" "$(folder "$crate")" "${read[@]}" -- contracts --crate-name "$crate" --library-crates "$libraries" "${common[@]}" "${specs[@]}" "$(root "$crate")"
}

theorem() {
  local crate=$1 common read proofs words=() it
  prepare "$crate"
  mapfile -t proofs < <(files --antt "$(folder "$crate")" proofs)
  for it in ${unproved[$crate]:-}; do words+=(--unproved-module "$it"); done
  if is_library "$crate"; then words+=(--sliced); fi
  run "$OUT/$crate.theorem" "$(folder "$crate")" "${read[@]}" "$OUT/$crate.contracts" -- theorem $(own_words "$crate") "${common[@]}" --contracts "$OUT/$crate.contracts" "${words[@]}" "${proofs[@]}" "$(root "$crate")"
}

# trial CRATE [OPTION...]: only reports what is unproved.
trial() {
  local crate=$1 common read proofs
  prepare "$crate"
  mapfile -t proofs < <(files --antt "$(folder "$crate")" proofs)
  "$RATTLE" theorem $(own_words "$crate") --output "$OUT/$crate.trial" --trial "${common[@]}" --contracts "$OUT/$crate.contracts" "${@:2}" "${proofs[@]}" "$(root "$crate")"
}

typing() {
  local crate=$1 it words=() read=()
  for it in $(below "$crate") "$crate"; do [ "$it" = "$crate" ] || { words+=(--contracts "$OUT/$it.contracts"); read+=("$OUT/$it.contracts" "$OUT/$it.contracts.layouts"); }; done
  if is_library "$crate"; then words+=(--sliced); fi
  run "$OUT/$crate.typing" "${read[@]}" "$OUT/$crate.theorem" -- typing $(own_words "$crate") --threads "$THREADS" "${LOGIC[@]}" --checked-logic "$OUT/logic" "${words[@]}" "$OUT/$crate.theorem"
}

# program CRATE: the theorem of a crate with `main`, and its verdict, which writes the executable.
program() {
  local crate=$1 common read proofs specs it theorems=() bodies=()
  prepare "$crate"
  mapfile -t proofs < <(files --antt "$(folder "$crate")" proofs)
  mapfile -t specs < <(files --spec "$(folder "$crate")" specs)
  run "$OUT/$crate.theorem" "$(folder "$crate")" "${read[@]}" -- theorem --crate-name "$crate" "${common[@]}" "${proofs[@]}" "${specs[@]}" "$(root "$crate")"
  if [ "${EARLY:-}" ]; then return 0; fi
  for it in $(below "$crate"); do
    if is_library "$it"; then theorems+=("$OUT/$it.theorem"); else theorems+=("$OUT/$it.typing"); fi
    bodies+=(--bodies "$OUT/$it.rtb")
  done
  run "$OUT/$crate" "${theorems[@]}" "$OUT/$crate.theorem" -- verdict --crate-name "$crate" --threads "$THREADS" "${LINUX[@]}" --checked-logic "$OUT/linux" "${bodies[@]}" --bodies "$OUT/$crate.rtb" "${theorems[@]}" "$OUT/$crate.theorem"
  chmod +x "$OUT/$crate"
}

# What the standard library promises, which is all that proofs of other crates read. This takes minutes.
library_contracts() {
  local crate
  for crate in "${LIBRARY[@]}"; do compile "$crate"; done
  for crate in "${LIBRARY[@]}"; do contracts "$crate"; done
}

# That it keeps those promises, which a verdict needs. This takes longer, and most of the memory.
library_theorems() {
  local crate
  for crate in "${LIBRARY[@]}"; do theorem "$crate"; typing "$crate"; done
}

is_library_proved() { (ONLY_ASK=yes; library_theorems) > /dev/null 2>&1; }
