# Rattlekit

Native Mac apps whose logic is written in [Rattle](https://github.com/anthropics/rattle). Every view is a real AppKit control.

**Private, and an experiment.** Apps written only in Rattle run natively on Apple silicon, with windows, menus, dialogs and self-checks. **The contracts in them aren't proved yet.** [DESIGN.md](DESIGN.md) says what is.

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
scripts/gate.sh                   # every check
```

You need macOS on Apple silicon and Rust 1.88 or later. To also check the eraser against Rattle's own programs, and the proof, give `scripts/gate.sh` a checkout of Rattle and a built `antt`:

```bash
git clone --depth 1 https://github.com/anthropics/rattle ~/src/rattle
(cd ~/src/rattle/antt && cargo build --release -p antt)     # fetches its own pinned nightly
scripts/gate.sh ~/src/rattle ~/src/rattle/antt/target/release/antt
```
