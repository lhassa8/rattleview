# Rattlekit

Native Mac apps whose logic is written in [Rattle](https://github.com/anthropics/rattle). Every view is a real AppKit control.

**Private, and a beta.** [BETA.md](BETA.md) says what that means, what was checked, and what it can't do. Apps written only in Rattle run natively on Apple silicon, with windows, menus, dialogs, pictures, drag and drop, and self-checks. The Rattle compiler proves that no function of theirs can panic, overflow or run forever, and that the counter below stays within its limit. `rk prove` does the same for an app of yours. **That is about the source, not the Mac binary**, which rustc compiles. `rk compare` tests the two builds against each other, and each example's agree on 100,000 random events. **[Start with the guide](docs/GUIDE.md)**; [DESIGN.md](DESIGN.md) says what else isn't proved.

```rattle
pub struct Counter {
    count: u32,
    by_ten: bool,
    ghost within: { count ≤ 1000 },
}
```

```bash
cargo install --path crates/rk    # or use target/release/rk
rk doctor                         # what this Mac still needs
rk run examples/todo              # a to-do list, all of it in Rattle
rk check examples/todo            # it checks itself, through its own window
rk shake examples/todo            # and is used at random, which finds what the checks don't
rk new ~/hello                    # an app of your own
rk prove ~/hello                  # nothing in it can panic, overflow or run forever
rk compare ~/hello                # Rattle's build and the Mac's do the same
rk bundle examples/todo           # examples/todo/target/To Do.app, not signed
rk ship examples/todo PROFILE     # signs and notarises it, and makes a zip
scripts/gate.sh                   # every check on the Mac
scripts/prove.sh                  # the proofs of the kit and the examples, in Docker
scripts/agree.sh                  # rk compare for each example, in Docker
```

You need macOS 14 or later on Apple silicon, and Rust 1.88 or later. `rk doctor` says what is missing.

## Proofs

To also check the eraser against Rattle's own programs, and the proof, give `scripts/gate.sh` a checkout of Rattle and a built `antt`:

```bash
git init -q ~/src/rattle && cd ~/src/rattle      # the one commit that this is tested with
git fetch --depth 1 https://github.com/anthropics/rattle 3237c1496bb7566637d2bacf51c67d8c984d4e56
git checkout -q FETCH_HEAD && cd -
(cd ~/src/rattle/antt && cargo build --release -p antt)     # fetches its own pinned nightly
scripts/gate.sh ~/src/rattle ~/src/rattle/antt/target/release/antt
```

The proofs need Rattle's own compiler, which runs only on x86-64 Linux. `scripts/prove/compiler.sh ~/src/rattle` builds it in Docker, once. That took 3 h 24 min on an 8-core M2, with Docker given 18 GB of memory and 16 GB of swap. Proving an app then takes about half a minute in 8 GB, and a second or two if nothing changed, after a first run of about 12 minutes for Rattle's standard library, which was only tried with 18 GB.
