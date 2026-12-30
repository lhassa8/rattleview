# The kit, and any app that uses it. After steps.sh, in its container.
folder[rattleview]=$REPO/crates/rattleview deps[rattleview]="core std"

# prove_library CRATE: every function's contract and every type's invariant, for all inputs.
prove_library() { compile "$1" && contracts "$1" && theorem "$1" && typing "$1"; }

# The logic, Rattle's library and the kit. One run at a time makes them, and none does while an app uses them.
prove_kit() {
  exec 8> "$OUT/kit.lock"
  flock 8
  logic
  library
  prove_library rattleview
  flock -s 8
}

# into NAME: from here on, OUT is this app's own folder, with links to all that the kit's steps made. So each
# app is the crate `myapp`, whatever it's called, and its proofs can say that.
into() {
  local shared=$OUT it
  OUT=$OUT/apps/$1
  mkdir -p "$OUT"
  exec 9> "$OUT/lock"
  flock 9
  for it in logic linux logic.done crate.hashes linux.hashes; do ln -sfn "$shared/$it" "$OUT/$it"; done
  for it in "${LIBRARY[@]}" rattleview; do ln -sf "$shared/$it".* "$OUT/"; done
  logic
}

# program_for NAME: proves the program NAME that uses the app, whose source is in $OUT/NAME.crate.
program_for() { folder[$1]=$OUT/$1.crate deps[$1]="core std rattleview myapp"; compile "$1" && program "$1"; }

# prove_app FOLDER: proves an app's crate, and then a program with a total `main` that calls the app's
# methods. A trait can't say that its methods end, so that `main` is what needs each app's to.
prove_app() {
  local it
  rm -rf "$OUT/myapp.crate" "$OUT/uses.crate"
  mkdir -p "$OUT/myapp.crate/proofs" "$OUT/uses.crate/src" "$OUT/uses.crate/proofs"
  # The default tactic, unless the app brings its own.
  cp "$REPO/scripts/prove/main.antt" "$OUT/myapp.crate/proofs/Lib.antt"
  cp "$REPO/scripts/prove/main.antt" "$OUT/uses.crate/proofs/Lib.antt"
  cp "$REPO/scripts/prove/main.rt" "$OUT/uses.crate/src/main.rt"
  for it in src proofs specs lemmas; do [ ! -d "$1/$it" ] || cp -R "$1/$it" "$OUT/myapp.crate/"; done
  folder[myapp]=$OUT/myapp.crate deps[myapp]="core std rattleview"
  prove_library myapp && program_for uses || return 1
  "$OUT/uses" || { echo "the proved program exits with $?"; return 1; }
}
