<h1 align="center">Rattlekit</h1>

<p align="center"><b>Build native Mac apps. Prove their logic.</b><br>
You write plain data and functions in <a href="https://github.com/anthropics/rattle">Rattle</a>, Anthropic's language with proofs.<br>
Rattlekit gives you real AppKit windows, and one command that takes an app from its first line to a finished <code>.app</code>.</p>

<p align="center">
  <a href="docs/media/rattlekit.mp4"><img src="docs/media/rattlekit.webp" width="880" alt="An app is written in Rattlekit and its window grows with the code; rk prove finds a bug in it, and proves it once that is fixed; then seven apps are used at random"></a><br>
  <sub><b><a href="docs/media/rattlekit.mp4">▶ Watch it with sound</a></b> (1 min). The windows, the code and the answers are real. The waiting is left out.</sub>
</p>

<p align="center">
  <a href="docs/GUIDE.md"><b>Guide</b></a> ·
  <a href="docs/REFERENCE.md"><b>Reference</b></a> ·
  <a href="AGENTS.md"><b>For coding agents</b></a> ·
  <a href="docs/PROOFS.md"><b>Proofs</b></a> ·
  <a href="docs/BETA.md"><b>What the beta can and can't do</b></a>
</p>

## Why

Here is a line from the tea timer in the film. It works, until one second after 0:00. `rk prove` doesn't need to wait for that:

```console
$ rk prove tea
tea/src/lib.rt:56: this could go below what its type holds
    Event::Tick { .. } => self.left -= 1,
    needs: 1 ≤ self.left
```

Write `self.left.saturating_sub(1)` instead, and it answers:

```console
$ rk prove tea
PROVED: nothing in tea can panic, overflow or run forever, and its types' invariants always hold.
```

That is for every event, in any order, and not only for those that a test thought of.

- **Native.** Buttons, tables, outlines, editors, menus, dialogs, files, drag and drop, dark mode and VoiceOver are the Mac's own.
- **Checked where proofs don't reach.** `rk check` and `rk shake` use the app in its real window, and compare what shows with what the app says.
- **Made for people and for coding agents.** Every new app comes with instructions for Claude Code and Codex, and every answer is plain text that names the file and the line.

## Start

You need a Mac with Apple silicon, macOS 14 or later, Xcode's command line tools, and [Rust](https://rustup.rs) 1.88 or later.

```bash
git clone https://github.com/lhassa8/rattle-kit && cd rattle-kit
cargo install --path crates/rk

rk new ~/hello                    # an app of your own, which works already
rk run ~/hello                    # open it
rk check ~/hello                  # have it check itself
```

If something is missing, `rk doctor` says what, and how to get it.

## What an app looks like

This is [`examples/counter`](examples/counter/src/lib.rt), but for its checks and what it saves:

```rattle
pub struct Counter {
    count: u32,
    by_ten: bool,
    ghost within: { count ≤ 1000 },
}
```

- **`new`** makes one, **`update`** changes it when something happens, and **`view`** says what the window shows. The kit changes the controls on screen to match.
- **The `ghost` line is a promise:** the count never passes 1,000. It costs nothing when the app runs. `rk prove` proves that no event can break it, whatever the user does and whatever the saved file holds.
- **It has no callbacks and no AppKit in it.** The shell around it does all that.

## The commands

| | |
|---|---|
| `rk new FOLDER` | makes a small app that works, with instructions for coding agents |
| `rk run` | builds and opens it. Errors name the line in your `.rt` file |
| `rk check` | has the app check itself: real clicks and typing in its real window |
| `rk shake` | uses it at random, and compares every control with what the app says |
| `rk prove` | proves that nothing in it can panic, overflow or run forever, and its invariants |
| `rk compare` | sends 100,000 random events to Rattle's build and the Mac's. Both have to show the same |
| `rk bundle`, `rk ship` | makes a `.app`; signs and notarises it |
| `rk guide`, `rk reference` | prints the docs that belong to this version |

All but `rk prove` and `rk compare` work right away. Those two need Docker and Rattle's own compiler, which takes [some hours to build, once](docs/PROOFS.md).

## With a coding agent

Rattle is new, so no model has seen much of it. The kit makes up for that:

- **`rk new` writes an `AGENTS.md` and a `CLAUDE.md`,** so Claude Code, Codex and others know the rules and the commands from the first message.
- **[The reference](docs/REFERENCE.md) is the whole API on one page.** A test fails if it leaves anything out.
- **Every command but `rk run` ends by itself,** prints plain text, and has a nonzero status if something is wrong. So an agent can write, check, shake and prove without anyone looking on.
- **`rk prove` answers in plain words,** with a file, a line and mostly what to do.

Try it: run `rk new ~/tea`, start your agent in that folder, and ask for *a tea timer with three kinds of tea, checked and proved*.

## Examples

<img src="docs/media/examples.jpg" width="880" alt="Six example apps: to-do, diary, spending, counter, notes and countdown">

| | Shows how to use |
|---|---|
| [`counter`](examples/counter) | the smallest invariant |
| [`todo`](examples/todo) | rows that can be dragged, files, menus, questions |
| [`spending`](examples/spending) | a table, and fields that refuse what isn't a number. [The guide](docs/GUIDE.md) builds this one |
| [`notes`](examples/notes) | an outline, a text editor, several windows |
| [`countdown`](examples/countdown) | time that stays right when the Mac sleeps |
| [`diary`](examples/diary) | the date, and pictures that the user chooses or drops |
| [`vale`](examples/vale) | pictures that can be clicked, a timer, a game's rules as invariants |

All seven are proved.

## How it works

```
 your app.rt ──┬── contracts blanked out ── rustc ──► the Mac app ◄── the shell: AppKit, files, time
               └── Rattle's compiler ───────────────► the proof
```

Rattle's compiler only makes x86-64 Linux programs. So the kit takes the contracts out and has rustc build the rest for the Mac, while the real compiler proves the same source.

**What "proved" means here:** it is about your source, and not about the Mac binary, rustc, the shell or AppKit. `rk compare` tests that the two builds agree. A proof doesn't say that the app does what you meant, either. And Rattle itself is a research preview with known holes. [DESIGN.md](docs/DESIGN.md) lists what is proved, what is only tested, and what is trusted.

## Where things are

| | |
|---|---|
| [`crates/rattlekit`](crates/rattlekit) | views, events, layout: in Rattle, and proved |
| [`crates/rattlekit-mac`](crates/rattlekit-mac) | the shell around AppKit, in Rust |
| [`crates/rattle-erase`](crates/rattle-erase) | takes the contracts out |
| [`crates/rk`](crates/rk) | the command |
| [`docs`](docs) | the guide, the reference, proofs, design, the beta's state, and [how the film was made](docs/film) |

This is a beta, and private for now. It has no licence yet, so it isn't for passing on. [CHANGELOG.md](CHANGELOG.md) says what is new.
