# The kit, and any app that uses it. After steps.sh, in its container.
folder[rattleview]=$REPO/crates/rattleview deps[rattleview]="core std"

# prove_library CRATE: every function's contract and every type's invariant, for all inputs.
prove_library() { compile "$1" && contracts "$1" && theorem "$1" && typing "$1"; }

# What an app's own proof reads: the logic, what Rattle's library promises, and the kit, which is proved here.
# One run at a time makes them, and none does while an app uses them.
prepare_kit() {
  exec 8> "$OUT/kit.lock"
  flock 8
  logic
  library_contracts
  prove_library rattleview
  flock -s 8
}

# That, and Rattle's library. It needs nearly all of the memory, so nothing else starts meanwhile.
prove_kit() {
  prepare_kit
  if ! is_library_proved; then
    exec 7> "$OUT/library.lock"
    flock 7
    library_theorems
    exec 7>&-
  fi
}
is_library_busy() { [ -e "$OUT/library.lock" ] && ! flock -ns "$OUT/library.lock" true; }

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
# With EARLY set, it stops before the verdict, which needs all of Rattle's library proved.
prove_app() {
  local it
  # Rattle takes a foreign function's contract on trust. Only a verdict says so, and an early proof has none.
  # A line that is only a `//` comment doesn't count, unless a `*/` or a `"` in it could end what it is in.
  if it=$(grep -rnE --include='*.rt' --include='*.rs' '(^|[^[:alnum:]_])extern([^[:alnum:]_]|$)' "$1/src" | grep -vE '^[^:]*:[0-9]+:[[:space:]]*//([^"*]|\*+[^"*/])*\**$'); then
    echo "error: \`extern\` brings in foreign code, and an app can't have any:"; echo "$it"; return 1
  fi
  rm -rf "$OUT/myapp.crate" "$OUT/uses.crate"
  mkdir -p "$OUT/myapp.crate/proofs" "$OUT/uses.crate/src" "$OUT/uses.crate/proofs"
  # The default tactic, unless the app brings its own.
  cp "$REPO/scripts/prove/main.antt" "$OUT/myapp.crate/proofs/Lib.antt"
  cp "$REPO/scripts/prove/main.antt" "$OUT/uses.crate/proofs/Lib.antt"
  cp "$REPO/scripts/prove/main.rt" "$OUT/uses.crate/src/main.rt"
  for it in src proofs specs lemmas; do [ ! -d "$1/$it" ] || cp -R "$1/$it" "$OUT/myapp.crate/"; done
  folder[myapp]=$OUT/myapp.crate deps[myapp]="core std rattleview"
  prove_library myapp && program_for uses || return 1
  [ -z "${EARLY:-}" ] || return 0
  "$OUT/uses" || { echo "the proved program exits with $?"; return 1; }
}
