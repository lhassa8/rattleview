# RattleView, for coding agents

A kit for native Mac apps whose logic is written in Rattle, Anthropic's Rust-like language with proofs.

**Two jobs, two places to start:**
- **Writing an app with the kit?** Make a folder with `rk new FOLDER` and follow the `AGENTS.md` in it. Don't add your app to this repository. [docs/REFERENCE.md](docs/REFERENCE.md) is the whole API, and [examples/](examples) are ten apps that are proved.
- **Changing the kit itself?** Read on.

## The parts

| Path | Language | What it does |
|---|---|---|
| `crates/rattleview/src/*.rt` | Rattle | Views, events, steps, the difference between two views, layout. Proved |
| `crates/rattleview-mac` | Rust, objc2 | The shell: windows, controls, menus, dialogs, files, checks, `shake` |
| `crates/rattle-erase` | Rust | Blanks contracts out of `.rt`, so that rustc can build it |
| `crates/rk` | Rust | The command. `src/agents.md` and `src/new.rt` are what `rk new` writes |
| `examples` | Rattle | The apps. `examples/gate` is Rust too, and measures speed |
| `docs/DESIGN.md` | | Why it is as it is. Read the part about what you change |

## Checks

```bash
cargo build --release && cargo test -q --release    # quick
cargo clippy -q --release --all-targets -- -D warnings
target/release/rk check examples/todo               # one app's own steps
target/release/rk shake examples/todo 300 1         # and at random
scripts/docs.py                                     # the docs agree with the code
scripts/gate.sh                                     # all of that, for every app: about 4 minutes
scripts/prove.sh                                    # the proofs, in Docker: some minutes, and 17 more the first time
scripts/agree.sh                                    # Rattle's build and the Mac's agree, in Docker
```

`check`, `shake` and `gate.sh` open real windows, so nobody should type meanwhile. `prove.sh` and `agree.sh` have to reach Docker, which an agent's sandbox forbids: ask to run them outside of it. After a change to `crates/rk`, use `target/release/rk`, and not an `rk` that was installed before. For `rk` with several examples, `export CARGO_TARGET_DIR=$PWD/target/apps` builds the kit once for all.

**Before you say that it's done:** `scripts/gate.sh` passes. If any `.rt` file changed, `scripts/prove.sh` and `scripts/agree.sh` do too. If you couldn't run one, say which.

## Rules

- **The kit's `.rt` files have to be proved.** Write `#[total]` above every function, and use arithmetic that can't overflow.
- **Say "proved source", never "verified app".** A proof is about the source, not the Mac binary.
- **A new kind of view, event or step touches many places,** and the compiler finds only some:
  - `view.rt`, `app.rt` or `check.rt`, and the exports in `lib.rt`
  - `change.rt` (`fits`) and `place.rt` (`control`)
  - `web.rs`, if it's about the network
  - `views.rs` (`new`, `show`, `call`, `size`), `steps.rs`, and `shake.rs` (`random_step`, `view_differs`)
  - `crates/rk/src/compare.rs` (what a user could do to it, and how it's printed)
  - `docs/REFERENCE.md`, and an example that uses and checks it
- **No borrow of the app may be held while AppKit runs.** It calls back at any time.
- **Don't break saved data.** An app gets what an older version of it saved.
- **Don't edit what is in a `target` folder.** `rk` makes it anew.
- **Write docs and messages in plain, short sentences.** A message says what to do next.
- **Don't publish, sign or upload anything,** or make the repository public. That is the owner's to decide.
