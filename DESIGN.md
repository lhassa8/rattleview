# Rattlekit: design

Native Mac apps whose logic is written in [Rattle](https://github.com/anthropics/rattle), Anthropic's Rust-like language with contracts proved in AnTT. Mac only. It doesn't depend on Ferrokit, but uses what Ferrokit taught.

Written 2026-12-28 against Rattle commit `3237c14`, a research preview that says it is unmaintained and has known holes.

## The problem

| Fact | Where it comes from |
|---|---|
| Rattle only makes x86-64 Linux code. | Its README, "Limitations" |
| Building its compiler takes 4 to 6 hours on 12 cores with 32 GiB. This Mac (M2) has 8 cores and 24 GiB. There are no prebuilt releases. | Its README; the GitHub releases page is empty |
| A Rattle program that foreign code calls can't have a verdict: it needs `proved = False`. AppKit is all callbacks. | `compiler/backend/abi/ffi/README.md` |
| Rattle's syntax is Rust's, plus contracts and ghost code that never run. | Its guide |
| AnTT, the proof checker, is Rust, and **builds and runs on Apple silicon**. | Tried here: 3.6 minutes to build, and it checks its 3,601 library declarations in 0.7 s. Its authors vouch only for x86-64 Linux. |

## The decision

**Erase and compile.** `rattle-erase` blanks the contracts and ghost code out of `.rt` files, and rustc compiles the rest to arm64. The same source can go to the real Rattle compiler, which proves it.

```
 app.rt ──┬── rattle-erase ── rustc ──────► arm64, in the .app
          └── rattle (x86-64 Linux) ──────► proofs (phase 2)
```

**AppKit stays outside.** An app is data and four functions, and the shell calls them:

```rattle
pub trait App: Drop {
    #[total] fn new() -> Self;
    #[total] fn update(&mut self, event: Event);
    #[total] fn view(&self) -> View;
    #[total] fn cell(&self, table: u32, row: usize, column: usize) -> String;
}
```

- **None has a `requires`,** so the shell can't call one wrongly. What an app relies on is an invariant of its own type (`ghost within: { count ≤ 1000 }`).
- **All are `#[total]`.** Once proved, app logic can't panic or hang the window, other than by running out of stack or memory.

| Part | In | What it does |
|---|---|---|
| `crates/rattle-erase` | Rust | `.rt` to Rust, keeping each line and column, so rustc's errors point into the `.rt` file |
| `crates/rattlekit` | **Rattle** | Views, events, and the difference between two views |
| `crates/rattlekit/model` | **AnTT** | The proof about that difference |
| `crates/rattlekit-mac` | Rust | The shell: windows, controls, tables, and self-checks |
| `examples/` | **Rattle**, with a short `main.rs` | `counter`, and `gate`, which measures |

### Considered and not chosen

- **Run Rattle's own binaries in a Linux VM** beside a Mac window. It keeps the verdict on machine code, but every app would ship a Linux VM and x86 emulation.
- **Write an arm64 backend.** Rattle's reference front end, which runs in AnTT, could give us MIR on the Mac. That would drop rustc's reading of the source from what is trusted. It is much more work, and could replace the eraser later without changing an app.
- **Relink its x86-64 objects for Rosetta.** It rests on Apple keeping Rosetta, and on calls that Linux and macOS don't share.

## What is proved, and what isn't

| Claim | Status |
|---|---|
| Making the computed changes to the old view gives the new one, for any two lists of the same length (`changes_give_new`) | **Proved** in AnTT, with no axioms and no holes. It is about the algorithm. |
| The Rattle code of `difference` is that algorithm | Not proved. 200,000 random pairs of views agree. Needs the Rattle compiler. |
| Contracts, `#[total]` and invariants in the `.rt` files | **Not proved.** They are claims so far. No `.rt` file here has been through the Rattle compiler, which may ask for changes. |
| The arm64 program does what the Rattle source means | Trusted, and tested on Rattle's own programs |
| The shell, objc2, AppKit | Trusted. Ordinary Rust. |

Even when phase 2 is done, a verdict is about the source as Rattle's compiler reads it, and **not about the arm64 binary**. We say "proved source", never "verified app".

### Where the Mac build can differ

The eraser leaves what it doesn't know for rustc to refuse. These are the ways left for a program to build and yet differ:

- **`n as u8`** cuts a number that doesn't fit. Rattle asks for a proof that it does.
- **Arithmetic** that would overflow panics here, in every build. Rattle asks for a proof.
- **The standard library** is Rust's, not Rattle's. Its hash maps have another order, for one.
- **A crate in an edition before 2024** drops some temporaries later. We build all as 2024.
- **A panic** aborts in both, with another exit status.

## What Ferrokit taught

- **Real controls, updated in place.** The list of nodes maps one to one to controls, so a change touches only its own.
- **AppKit calls back at any time,** also while a view changes. So no borrow of the app is held while AppKit runs, and an event that arrives meanwhile waits its turn.
- **AppKit may ask for a row that has gone.** `cell` answers for any row.
- **A table pulls its text.** Rows aren't copied, and one fixed row height keeps AppKit from measuring a million.
- **Apps check themselves,** through real controls, with nobody there.
- **Differently from Ferrokit:** no signals or closures in the app. Closures that capture `&mut` are hard to prove things about, and plain data isn't. And a panic ends the process, as in Rattle, since an app whose invariant broke shouldn't go on.

## Working on an app

1. Write `src/lib.rt`. `build.rs` calls `rattle_erase::build()`, and `main.rs` includes the result and calls `rattlekit_mac::run`.
2. `cargo run`. Errors have the `.rt` file's lines.
3. `CHECK=1 cargo run` runs the app's checks through its real window.
4. From phase 2: `rk prove`. Until then, a green build means *built and tested*, not proved.

## Phases

Each ends with a check that passes or fails.

### Phase 0: is it possible, and fast enough? Done, 2026-12-28

`scripts/gate.sh RATTLE_CHECKOUT ANTT` runs all of this. Times are an M2's main-thread work per frame, p99.

| Check | Budget | Result |
|---|---|---|
| Rattle's own programs that build here print what Rattle's tests expect | none wrong | **86 the same, 0 wrong.** 24 of the 110 don't build, and say so. |
| Rattle's `.rt` files that erase without an error | all | 1,616 of 1,616 |
| The model's proof, and a broken algorithm is refused | accepted, refused | Both |
| A window with a million rows opens | 500 ms | about 230 ms |
| Scrolling the table by a page | 8.3 ms | 6.5 to 7.4 ms |
| Reloading a million rows | 8.3 ms | 5.8 ms |
| What the toolkit adds to changing 200 labels at once | 1 ms | 0 to 0.2 ms |

**Known miss:** changing 200 labels at once takes 13 to 15 ms, which fits a 60 Hz frame and not a 120 Hz one. The first budget was 8.3 ms for all of it. AppKit alone takes as long for the same labels, so the budget is now on our share, and the gate prints the miss each time. A screen like that should be a table or, later, a canvas.

The programs that don't build here use Linux calls, inline assembly, or library parts that only Rattle has.

### Phase 1: enough to write a real app

Views that come and go without losing the focus (today any change of structure makes every view again), our own layout, menus, dialogs, outlines, a text editor, and an `rk` command with `new`, `run`, `check` and `bundle`.

**Check:** a to-do app written only in Rattle. Its self-checks pass, and typing in a field survives a row being added above it.

### Phase 2: the proofs

Get a working `rattle` compiler, then prove `rattlekit` and `counter`. This Mac is under the documented 32 GiB, so either try it here overnight in Docker with swap, or use a larger Linux machine.

**Check:** a verdict that `Counter` keeps its limit and that its functions are total; and with the limit check removed from `update`, no verdict.

### Phase 3: the two builds agree

Run the same events through the Rattle binary and the Mac build, and compare the views.

**Check:** 100,000 random events for each example, with no difference.

### Phase 4: shipping

Signing, notarising, and updates. Needs the owner.

**Check:** a notarised example opens on a Mac that has never seen it.

## Undecided

- **A licence.** None is given yet. Rattle is Apache-2.0. No code of Rattle's or Ferrokit's is copied here.
- **The name.** "Rattle" is Anthropic's, so ask before anything public carries it.
