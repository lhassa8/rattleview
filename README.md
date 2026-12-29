# Rattlekit

Native Mac apps whose logic is written in [Rattle](https://github.com/anthropics/rattle). Every view is a real AppKit control.

**Private, and an experiment.** Apps written only in Rattle run natively on Apple silicon, with windows, menus, dialogs and self-checks. The Rattle compiler proves that no function of theirs can panic, overflow or run forever, and that the counter below stays within its limit. **That is about the source, not the Mac binary**, which rustc compiles. The two builds of each example are tested against each other, and agree on 100,000 random events. [DESIGN.md](DESIGN.md) says what else isn't proved.

```rattle
pub struct Counter {
    count: u32,
    by_ten: bool,
    ghost within: { count ≤ 1000 },
}
```

```bash
cargo install --path crates/rk    # or use target/release/rk
rk run examples/todo              # a to-do list, all of it in Rattle
rk check examples/todo            # it checks itself, through its own window
rk new ~/hello                    # an app of your own
rk bundle examples/todo           # examples/todo/target/To Do.app, not signed
rk ship examples/todo PROFILE     # signs and notarises it; not yet tried with Apple
scripts/gate.sh                   # every check on the Mac
scripts/prove.sh                  # the proofs, in Docker
scripts/agree.sh                  # Rattle's build against the Mac's, in Docker
```

You need macOS on Apple silicon and Rust 1.88 or later. To also check the eraser against Rattle's own programs, and the proof, give `scripts/gate.sh` a checkout of Rattle and a built `antt`:

```bash
git clone --depth 1 https://github.com/anthropics/rattle ~/src/rattle
(cd ~/src/rattle/antt && cargo build --release -p antt)     # fetches its own pinned nightly
scripts/gate.sh ~/src/rattle ~/src/rattle/antt/target/release/antt
```

The proofs need Rattle's own compiler, which runs only on x86-64 Linux. `scripts/prove/compiler.sh ~/src/rattle` builds it in Docker, once. That took 3 h 24 min on an 8-core M2, with Docker given 18 GB of memory and 16 GB of swap. Proving then takes a minute or two in 8 GB, after a first run of about 12 minutes for Rattle's standard library, which was only tried with 18 GB.
