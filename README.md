<h1 align="center">RattleView</h1>

<p align="center"><b>Build real Mac apps in Rattle.</b><br>
For everyone who saw <a href="https://github.com/anthropics/rattle">Rattle</a>, Anthropic's new language with proofs, and wants to make something with it that has a window.<br>
<sub>An independent project, not made or endorsed by Anthropic.</sub></p>

<p align="center">
  <a href="docs/media/rattleview.mp4"><img src="docs/media/rattleview.webp" width="880" alt="An app is written in RattleView and its window grows with each save; rk prove finds a bug in it, and proves it once that is fixed; then ten apps are used at random, and one draws a landscape"></a><br>
  <sub><b><a href="docs/media/rattleview.mp4">▶ Watch it with sound</a></b> (1 min). The windows, the code and the answers are real. The waiting is left out.</sub>
</p>

<p align="center">
  <a href="https://rattleview.com"><b>rattleview.com</b></a> ·
  <a href="#your-first-app"><b>Your first app</b></a> ·
  <a href="#try-what-is-new-about-rattle"><b>Try the proofs</b></a> ·
  <a href="docs/GUIDE.md"><b>Guide</b></a> ·
  <a href="docs/REFERENCE.md"><b>Reference</b></a> ·
  <a href="AGENTS.md"><b>For coding agents</b></a> ·
  <a href="docs/BETA.md"><b>What the beta can and can't do</b></a>
</p>

## Why this is here

Rattle came out on 17 December 2026. It reads like Rust, and its compiler can prove that a program never panics, never overflows, always ends, and keeps the promises that you write down. But it makes programs for x86-64 Linux, and it comes with no way to open a window.

RattleView adds that part, for people who want to try the language now:

- **You write the app in Rattle.** Its data, what happens on a click, and what the window shows are all `.rt` files.
- **You get a native Mac app.** The buttons, tables, text editors, menus, dialogs, drag and drop, dark mode and VoiceOver are the Mac's own. It runs on Apple silicon, with no Linux and no browser in it.
- **You can have all of it proved.** `rk prove` gives your app to Rattle's real compiler, and tells you in plain words which line it doesn't believe.
- **You see it grow.** `rk live` opens the app again half a second after you save a file, with its data still in it.
- **You can start today.** Making, running and testing an app needs only Rust, and takes minutes. The proofs need Docker and one more command.

**It's for you if** you're curious about Rattle and would rather learn it on an app than on a command-line program, if you know Rust and wonder what proofs add, or if you want a coding agent to write an app and something stricter than tests to check it.

**It isn't for you yet if** you need Windows or Linux, need sound, or are about to ship something that people depend on. Rattle is a research preview, and this is a beta.

## Your first app

You need a Mac with Apple silicon, macOS 14 or later (so far it has only been tried on 27), Xcode's command line tools, and [Rust](https://rustup.rs) 1.88 or later.

```bash
git clone https://github.com/lhassa8/rattleview && cd rattleview
cargo install --path crates/rk

rk new ~/hello                    # an app of your own, which works already
rk live ~/hello                   # open it, and again each time you save a change
rk check ~/hello                  # have it check itself, with real clicks and typing
```

The first build takes about 20 seconds on an M2, once Rust has downloaded what it needs, and later ones less. Now open `~/hello/src/lib.rt`, change a word, and save: the window has it. If something is missing, `rk doctor` says what, and how to get it.

From here, [the guide](docs/GUIDE.md) builds a small spending app step by step. It expects no Rattle from you.

## What an app looks like

This is [`examples/counter`](examples/counter/src/lib.rt), but for its imports, its checks and what it saves:

```rattle
#[derive(Drop)]
pub struct Counter {
    count: u32,
    by_ten: bool,
    ghost within: { count ≤ 1000 },
}

/// What `rk` runs.
pub type Main = Counter;

impl App for Counter {
    #[total]
    fn window() -> Window {
        Window { title: "Counter".to_string(), width: 320, height: 120 }
    }

    #[total]
    fn new() -> Counter {
        Counter { count: 0, by_ten: false }
    }

    #[total]
    fn update(&mut self, event: Event) {
        let step = if self.by_ten { 10 } else { 1 };
        match event {
            Event::Click { id: DOWN, .. } => {
                self.count = if self.count < step { 0 } else { self.count - step };
            }
            Event::Click { id: UP, .. } => {
                self.count = if LIMIT - self.count < step { LIMIT } else { self.count + step };
            }
            Event::Toggle { id: BY_TEN, on, .. } => self.by_ten = on,
            // Any text can be in the file, and still the limit holds.
            Event::Restored { text } => {
                if let Ok(count) = text.parse::<u32>() {
                    self.count = count.min(LIMIT);
                }
            }
            _ => {}
        }
    }

    #[total]
    fn view(&self) -> View {
        column(vec![
            text(format!("Count: {}", self.count)),
            row(vec![
                button(DOWN, "Less", self.count > 0),
                button(UP, "More", self.count < LIMIT),
                toggle(BY_TEN, "By ten", self.by_ten),
            ]),
        ])
    }
```

An app has three parts. **`new`** makes one, **`update`** changes it when something happens, and **`view`** says what the window shows. The kit changes the controls on screen to match. There are no callbacks and no AppKit in your code.

What isn't Rust here is Rattle:

- **`#[total]`** says that a function always ends and never panics. You write it, and `rk prove` holds you to it.
- **`ghost within: { count ≤ 1000 }`** is a promise about every `Counter` there will ever be. It costs nothing when the app runs.

## Try what is new about Rattle

The best way to see what the proofs do is to break something. Each of these is a small change to an example, and each was tried: the example is proved, and the changed one is refused.

| Change this | and `rk prove` says |
|---|---|
| **Trust a saved file.** In `counter`, make `count.min(LIMIT)` just `count` | the invariant of `Counter` may not hold any more after this |
| **Forget a selection.** In `spending`, take out `self.chosen = None;` in `delete` | the invariant of `Spending` may not hold any more after this |
| **Be off by one.** In `todo`, make `from < self.tasks.len()` a `<=` | `remove` could panic here |
| **Hang.** In `counter`, put `while step > 0 {}` after the first line of `update` | this loop has to end, and nothing says why it does |

No test had to think of the case, and no window had to open. The tea timer in the film has a bug like these too. It works, until one second after 0:00:

```console
$ rk prove docs/film/tea
docs/film/tea/src/lib.rt:56: this could go below what its type holds
    Event::Tick { .. } => self.left -= 1,
    needs: 1 ≤ self.left
```

**Then write a contract of your own.** `requires` is what a function may count on, and `ensures` is what it promises:

```rust
#[total]
fn up(count: u32, step: u32) -> u32
    requires { count ≤ 1000 }
    ensures { (count ≤ result) × (result ≤ 1000) }
{
    if LIMIT - count < step { LIMIT } else { count + step }
}
```

Put it in `counter`, call it with `self.count = up(self.count, step);`, and it's proved. Return 0 in place of `LIMIT`, which no type would mind, and it isn't:

```console
counter/src/lib.rt:27: Rattle can't prove `returns`
    if LIMIT - count < step { 0 } else { count + step }
    needs: ⟦(count ≤ result) × (result ≤ 1000)⟧ where count = count, result = if-count-step.value
```

### What the proofs need

`rk prove` and `rk compare` run Rattle's own compiler, in Docker. With Docker open, one command gets it:

```bash
rk setup                          # once: about 100 MB, and half a minute
rk prove ~/hello
```

The first proof takes about 3 minutes, and after that an app takes 10 to 40 seconds. These count on Rattle's own library doing what it promises. `rk library` proves that too, once, in about 16 minutes: run it when you go for lunch.

Anthropic gives the compiler as source only. `rk setup` downloads one that somebody else built. Two people built it on their own and got the same file, byte for byte. The kit takes no other, and runs it only in Docker, with the network off. If you'd rather trust nobody's build, [PROOFS.md](docs/PROOFS.md) says how to make your own, which takes some hours.

Without that, everything else here works, and your app is *checked*, but not proved.

## The commands

| | |
|---|---|
| `rk new FOLDER` | makes a small app that works, with instructions for coding agents |
| `rk run` | builds and opens it. Errors name the line in your `.rt` file |
| `rk live` | the same, and again each time that you save a file. The app goes on where it was |
| `rk check` | has the app check itself: real clicks and typing in its real window |
| `rk shake` | uses it at random, and compares every control with what the app says |
| `rk setup` | gets Rattle's compiler, once, for the next three |
| `rk prove` | proves that nothing in it can panic, overflow or run forever, and its invariants |
| `rk library` | proves Rattle's own library, once, which proofs count on |
| `rk compare` | sends 100,000 random events to Rattle's build and the Mac's. Both have to show the same |
| `rk bundle`, `rk ship` | makes a `.app`; signs and notarises it |
| `rk guide`, `rk reference` | prints the docs that belong to this version |
| `rk example` | lists the examples, and prints the source of one |

All but `rk prove`, `rk library` and `rk compare` work right away. Those need Docker and `rk setup`, and `rk compare` needs `rk library` too.

## With a coding agent

Rattle is new, so no model has seen much of it. The kit makes up for that:

- **`rk new` writes an `AGENTS.md`,** which Codex and others read when they start. It also writes a `CLAUDE.md` that brings the same text into Claude Code. It has the rules, the commands, and what Rattle can and can't prove.
- **[The reference](docs/REFERENCE.md) is the whole API on one page.** A test fails if it leaves anything out.
- **Every command but `rk run` and `rk live` ends by itself,** prints plain text, and has a nonzero status if something is wrong. So an agent can write, check, shake and prove without anyone looking on.
- **`rk prove` answers in plain words,** with a file, a line and mostly what to do.
- **You can watch.** Leave `rk live` open, and your window follows each file that the agent saves.

Try it. In one terminal:

```bash
rk new ~/tea && rk live ~/tea
```

In another, start your agent in that folder:

```bash
cd ~/tea && git init && claude    # or: codex
```

Then ask for *a tea timer with three kinds of tea, checked and proved*.

**About permissions:** `rk check` and `rk shake` work in Codex's sandbox. `rk prove` doesn't, since it has to reach Docker, so the agent will ask you to let it run outside. The compiler itself still runs in Docker with the network off. While `rk check` or `rk shake` has its window open, don't type.

**To change the kit itself,** start the agent in this repository. Its own [AGENTS.md](AGENTS.md) says how, and Claude Code gets the same through [CLAUDE.md](CLAUDE.md).

## Examples

Ten apps to run, take apart and copy from, of about 90 to 510 lines each. All are proved. `rk run examples/todo` opens one.

<img src="docs/media/examples.jpg" width="880" alt="Six example apps: to-do, diary, spending, counter, notes and countdown">

<img src="docs/media/drawing.jpg" width="880" alt="Two more: Sketch, with a drawing of a snake in the sun, and Water, with a glass that fills up and a chart of the week">

| | Shows how to use |
|---|---|
| [`counter`](examples/counter) | the smallest invariant |
| [`todo`](examples/todo) | rows that can be dragged, files, menus, questions |
| [`spending`](examples/spending) | a table, and fields that refuse what isn't a number. [The guide](docs/GUIDE.md) builds this one |
| [`notes`](examples/notes) | an outline, a text editor, several windows |
| [`countdown`](examples/countdown) | time that stays right when the Mac sleeps |
| [`diary`](examples/diary) | the date, and pictures that the user chooses or drops |
| [`vale`](examples/vale) | pictures that can be clicked, a timer, a game's rules as invariants |
| [`sketch`](examples/sketch) | drawing by mouse and by keys, a slider, a pop-up menu |
| [`water`](examples/water) | an app that lives in the menu bar, tabs, a chart |
| [`weather`](examples/weather) | asking a server, reading its JSON, and all that can go wrong |

## What you can build with it

| There is | There isn't yet |
|---|---|
| text, buttons, checkboxes, sliders, pop-up menus, tabs, fields, text editors | sound, video |
| tables of a million rows, outlines, lists whose rows can be dragged | dragging things out of an app |
| your own drawing with the mouse and the keys: charts, boards, games | updates |
| pictures, SF Symbols, pictures that can be clicked | the App Store, Intel Macs |
| several windows, menus with shortcuts, questions, opening and saving files | |
| apps that live in the menu bar | |
| asking servers over HTTPS, and a proved reader for JSON | |
| files and pictures dropped on a window | |
| timers, the date and the time of day | |
| saved data, with the last ten days kept | |
| a signed and notarised `.app`, with your own Apple Developer account | |

## How it works

```
 your app.rt ──┬── contracts blanked out ── rustc ──► the Mac app ◄── the shell: AppKit, files, time
               └── Rattle's compiler ───────────────► the proof
```

Rattle's compiler doesn't make Mac programs. So the kit takes the contracts out and has rustc build the rest for the Mac, while the real compiler proves the same source.

**What "proved" means here:** it is about your source, and not about the Mac binary, rustc, the shell or AppKit. `rk compare` tests that the two builds agree. A proof doesn't say that the app does what you meant, either: only what you wrote down. And Rattle itself is a research preview with known holes. [DESIGN.md](docs/DESIGN.md) lists what is proved, what is only tested, and what is trusted.

## Questions

**Do I have to know Rattle?** No. If you know some Rust, you can read every example. Most proofs are found for you, and when one isn't, the answer names the line and mostly what to do.

**Do I have to write proofs?** Not for the basics. None of the ten examples has a proof written by hand. You write `#[total]` and, if you like, promises.

**Is it still Rattle if rustc builds it?** The source is, and Rattle's own compiler has to accept it for a proof. The Mac program is rustc's. `rk compare` is there because those are two builds: it sends both the same 100,000 random events, and they have to show the same.

**Which Rattle is this for?** Commit `3237c14`, Anthropic's first and so far only release.

**Is this from Anthropic?** No. RattleView is independent, and not made or endorsed by Anthropic.

## Where things are

| | |
|---|---|
| [`crates/rattleview`](crates/rattleview) | views, events, layout: in Rattle, and proved |
| [`crates/rattleview-mac`](crates/rattleview-mac) | the shell around AppKit, in Rust |
| [`crates/rattle-erase`](crates/rattle-erase) | takes the contracts out |
| [`crates/rk`](crates/rk) | the command |
| [`docs`](docs) | the guide, the reference, proofs, design, the beta's state, and [how the film was made](docs/film) |

## Tell us what broke

You are early, and so is this. What helps most is an app that you tried to make and couldn't, or an answer from `rk prove` that left you stuck. Send what `rk doctor` prints with it, and the app if you can.

This is a beta. [CHANGELOG.md](CHANGELOG.md) says what is new, and [BETA.md](docs/BETA.md) what was checked.

## Licence

[Apache 2.0](LICENSE), the same as Rattle: use it, change it, and sell what you make with it. The film and its music aren't part of that. They're the author's, with all rights reserved, as [NOTICE](NOTICE) says.
