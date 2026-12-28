# Rattlekit

Native Mac apps whose logic is written in [Rattle](https://github.com/anthropics/rattle). Every view is a real AppKit control.

**Private, and an experiment.** Phase 0 is done: Rattle source runs natively on Apple silicon, behind a real Mac window. **The contracts in it aren't proved yet.** [DESIGN.md](DESIGN.md) says what is.

```rattle
pub struct Counter {
    count: u32,
    by_ten: bool,
    ghost within: { count ≤ 1000 },
}
```

```bash
cargo run -p counter              # a small app
CHECK=1 cargo run -p counter      # it checks itself, through its own window
cargo run --release -p gate       # a table of a million rows, each cell from Rattle
scripts/gate.sh                   # every check
```

You need macOS on Apple silicon and Rust 1.88 or later. To also check the eraser against Rattle's own programs, and the proof, give `scripts/gate.sh` a checkout of Rattle and a built `antt`:

```bash
git clone --depth 1 https://github.com/anthropics/rattle ~/src/rattle
(cd ~/src/rattle/antt && cargo build --release -p antt)     # fetches its own pinned nightly
scripts/gate.sh ~/src/rattle ~/src/rattle/antt/target/release/antt
```
