# Which crates the kit and the apps are, and how an app gets a program. After steps.sh, in its container.
folder[rattlekit]=$REPO/crates/rattlekit deps[rattlekit]="core std"

# prove_library CRATE: every function's contract and every type's invariant, for all inputs.
prove_library() { compile "$1"; contracts "$1"; theorem "$1"; typing "$1"; }

# prove_app CRATE FOLDER
prove_app() { folder[$1]=$2 deps[$1]="core std rattlekit"; prove_library "$1"; }

# program_for APP NAME: proves the program NAME that uses the app, whose source is in $OUT/NAME.crate.
program_for() { folder[$2]=$OUT/$2.crate deps[$2]="core std rattlekit $1"; compile "$2" && program "$2"; }
