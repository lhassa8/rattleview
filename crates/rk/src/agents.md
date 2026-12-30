# For coding agents

This folder is a native Mac app, written in Rattle with [RattleView](https://github.com/lhassa8/rattleview). Rattle is Rust with contracts that a compiler proves. If you know Rust, you know most of it.

**Read `rk reference` before you write code.** It prints the whole API. `rk guide` prints a longer walk through one app. `rk example` lists ten apps that are proved, and `rk example todo` prints the source of one: read the one that is closest to yours. Don't guess at names from other UI kits.

## The files

- `src/lib.rt` is the app. More files go beside it, as `mod name;` and `src/name.rt`.
- `rk.toml` has its name, identifier and version.
- `pictures/` holds its pictures, if it has any, and `icon.icns` its icon.
- `target/` is made by `rk`. Never edit what is in it.

There is no Cargo.toml, and there are no other crates: an app has the kit, and the parts of Rust's standard library that Rattle knows.

## The loop

1. Change `src/lib.rt`, and the steps in `checks` along with it.
2. `rk check` builds it, does the steps in its real window, and prints PASS or FAIL for each. Compile errors name the `.rt` line.
3. `rk shake . 300 1` uses it at random, and finds what the steps don't.
4. `rk prove` proves that nothing in it can panic, overflow or run forever. The first time takes about 3 minutes, and later ones half a minute, so give it that long. It needs Docker and Rattle's compiler: `rk doctor` says whether they are there. If they aren't, say that the app is checked but **not proved**. `rk setup` gets the compiler. It downloads about 100 MB, so ask before you run it.

Each ends by itself, with a nonzero status if something is wrong. `rk run` and `rk live` don't: they are the app, for a person to use. So don't start those two and wait for them. If the user has `rk live` open, they see each file that you save within a second. During `rk check` and `rk shake` nobody should type.

## If your commands run in a sandbox

Codex's does this unless told otherwise, and Claude Code's can.

- `rk check` and `rk shake` work in it, windows and all, except for dragging: `Step::Drop`, `DropWeb` and `MoveRow` fail there, and say so. An app whose checks have those has to be checked outside of it. File panels aren't shown there, but `Step::File` answers them. macOS may print lines with `Connection invalid` between theirs: those mean nothing. Go by PASS, FAIL and the exit status.
- `rk prove`, `rk compare`, `rk library` and `rk setup` have to reach Docker, which a sandbox forbids. Ask to run them outside of it. An answer such as "isn't allowed to reach Docker" doesn't mean that Docker is closed.
- The first build on a Mac downloads some Rust crates. If it says `Could not resolve host`, run `rk check` outside the sandbox once.

## The shape

- An app is a `struct` of plain data, and `impl App for` it. `pub type Main = MyApp;` tells `rk` which.
- **`update` is the only place that changes the app. `view` only looks.** The kit changes the controls to match.
- For a chart, a board or a game, use `drawing`: `rk reference` has its shapes. Give it words that say what it shows, and let the keys do what the mouse can.
- Everything a user does comes as an `Event` with the `id` that you gave the control. Use a `const` for each `id`, from 1 up, all different.
- For a list, give each item a number of its own that never changes, and put `.of(number)` on its row. Don't use its place in the list. 0 means none.
- Servers are asked through `fetches`, and answer as `Event::Fetched`. Read JSON with `Json::read`. Checks never use the network: give the answers with `Step::Fetched`, also a broken one and `Step::Unreachable`.
- An app can't read files or the clock by itself. Files come through `dialog` and `drops`, time through `timer` and `Event::Time`, and saved data through `save` and `Event::Restored`.

## When it gets large

- Put the data and what it does in files of their own, without views. Then the views, the saved text and the checks. `rk example todo` has three files.
- Try it with as much as a user could have: have `checks` build the text that the app saves, with a few thousand items, and open it with `Step::OpenWith`. A step that takes a second or more says SLOW. Give it a broken text too.
- `view` runs after each event. Don't sort or add up thousands of items in it: do that in `update` when they change, and keep the result.
- To save much, `Json` and `quoted` do, and so do lines of text with `split('\t')`.
- Prove early, and again after each large change. It's easier to mend one file than ten.

## What proves, and what doesn't

- Write `#[total]` above **every** function, also those in `impl App`.
- Keep `#![total(derives)]` at the top of `src/lib.rt`. Without it, `==` on your own types can't be proved.
- Put `Drop` in the `derive` of your own types, as in `#[derive(Clone, PartialEq, Drop)]`. Without it, a list of them can't be shortened, nor a field be replaced.
- Don't use `unwrap`, `expect`, `panic!`, or `list[i]` with an `i` that wasn't tested. Use `if let`, `unwrap_or`, `list.get(i)`.
- Don't use bare `+ - *` on numbers that could grow. Use `saturating_add`, `saturating_sub`, `checked_mul`, or test first.
- `n as u32` from a larger type has to fit, and the proof has to see that in the same function: write `n.min(1000) as u32`. That another function never gives more isn't known here, unless its `ensures` says so.
- Use `for`, not `while` or `loop`. For a count, add up in a `for`. `filter(..).count()` can't be proved to be small.
- No closures that change something, and no recursion.
- An invariant is a line in the struct: `ghost within: { count ≤ 1000 },`. After it, each function that changes the app has to keep it.
- In an app with an invariant, don't change `self` inside a `for`. Fill a local variable, and put it into `self` after the loop.
- What `rk prove` can't prove is mostly a real mistake. Read the line it names. Don't take an invariant away to make it pass without saying so.

## Before you say that it's done

- `rk check` passes, and `checks` has steps for what you added.
- `rk shake . 300 1` passes.
- `rk prove` says PROVED, or you said that you couldn't run it. If it adds that it counts on Rattle's own library, pass that on. `rk library` proves that too, once. It takes about 16 minutes and most of Docker's memory, so ask before you run it.
- Text from `Event::Restored` and `Event::Opened` can hold anything. Leave out what you can't read.
- Every control can be told apart by its text, or has `.called("...")` for VoiceOver.
