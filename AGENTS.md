# RattleView, for coding agents

This is a kit for native Mac apps whose logic is written in Rattle, Anthropic's Rust-like language with proofs.

**Two jobs, two places to start:**
- **Writing an app with the kit?** Make a folder with `rk new FOLDER` and follow the `AGENTS.md` in it. Don't add your app to this repository. [docs/REFERENCE.md](docs/REFERENCE.md) is the whole API, and [examples/](examples) are eleven apps that are proved.
- **Changing the kit itself?** Read on.

## The parts

| Path | Language | What it does |
|---|---|---|
| `crates/rattleview/src/*.rt` | Rattle | Views, events, steps, the difference between two views, layout. Proved |
| `crates/rattleview-mac` | Rust, objc2 | The shell: windows, controls, menus, dialogs, files, checks, `shake` |
| `crates/rattle-erase` | Rust | Blanks contracts out of `.rt`, so that rustc can build it |
| `crates/rk` | Rust | The command. `src/agents.md` and `src/new.rt` are what `rk new` writes |
| `examples` | Rattle | The apps. `examples/gate` is Rust too: it measures speed, and with `CHECK=net` asks a real server |
| `scripts/checks` | Rattle | Small apps for `gate.sh` alone, which check the shell where no example does. They aren't proved |
| `docs/DESIGN.md` | | Why it works this way. Read the section about whatever you're changing |

## Checks

```bash
cargo build --release && cargo test -q --release    # quick
cargo clippy -q --release --all-targets -- -D warnings
target/release/rk check examples/todo               # one app's own steps
target/release/rk shake examples/todo 300 1         # and at random
scripts/docs.py                                     # the docs agree with the code
scripts/gate.sh                                     # all of that, for every app: about 4 minutes
scripts/prove.sh                                    # the proofs, in Docker: some minutes, and 17 more the first time
scripts/prove-mac.sh                                # the same through `rk prove`, if OPEN_RATTLE names a Mac compiler
scripts/agree.sh                                    # Rattle's build and the Mac's agree, in Docker
```

`check`, `shake` and `gate.sh` open real windows, so nobody should type meanwhile. `prove.sh` and `agree.sh` need Docker, which an agent's sandbox blocks, so ask to run them outside it. After a change to `crates/rk`, use `target/release/rk`, and not an `rk` that was installed before. For `rk` with several examples, `export CARGO_TARGET_DIR=$PWD/target/apps` builds the kit once for all.

**Before you say that it's done:** `scripts/gate.sh` passes. If any `.rt` file changed, `scripts/prove.sh` and `scripts/agree.sh` do too. If you couldn't run one, say which.

## Rules

- **The kit's `.rt` files have to be proved.** Write `#[total]` above every function, and use arithmetic that can't overflow.
- **Say "proved source", never "verified app".** A proof is about the source, not the Mac binary.
- **A new kind of view, event or step touches many places,** and the compiler finds only some:
  - `view.rt`, `app.rt` or `check.rt`, and the exports in `lib.rt`
  - `change.rt` (`fits`) and `place.rt` (`control`)
  - `web.rs`, if it's about the network
  - `views.rs` (`new`, `show`, `call`, `size`), `steps.rs`, and `shake.rs` (`random_step`, `view_differs`). A table's cells are in `cells.rs`
  - `crates/rk/src/compare.rs` (what a user could do to it, and how it's printed)
  - `docs/REFERENCE.md`, and an example that uses and checks it
- **A new method of `App` has to be called in `scripts/prove/main.rt`,** or an app whose version of it runs forever is still proved. Add a broken copy for it to `scripts/prove/kit.sh`, and the method to `crates/rk/src/compare.rs`.
- **No borrow of the app may be held while AppKit runs.** It calls back at any time.
- **Don't break saved data.** An app gets what an older version of it saved.
- **Don't edit what is in a `target` folder.** `rk` makes it anew.
- **Don't edit the tables in `lines.rt` by hand.** `scripts/widths.swift` measures the Mac's fonts and prints them, and a test compares them with AppKit.
- **Write docs and messages in plain American English.** Use American spelling (color, gray, license, notarize) and dates (December 30, 2026), in code comments too. Write the way a thoughtful person would explain it to a colleague: no filler, no slogans, no bold label on every bullet, no "not X, but Y" for effect. An error message says what to do next.
- **Don't publish, sign or upload anything.** That's up to the owner.
