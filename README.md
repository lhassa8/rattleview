<h1 align="center">RattleView</h1>

<p align="center"><b>Build real Mac apps in Rattle.</b><br>
A UI kit for <a href="https://github.com/anthropics/rattle">Rattle</a>, Anthropic's new language with built-in proofs.<br>
<sub>An independent project, not made or endorsed by Anthropic.</sub></p>

<p align="center">
  <a href="docs/media/rattleview.mp4"><img src="docs/media/rattleview.webp" width="880" alt="An app is written in RattleView and its window grows with each save; rk prove finds a bug in it, and proves it once that is fixed; then ten apps are used at random, and one draws a landscape"></a><br>
  <sub><b><a href="docs/media/rattleview.mp4">▶ Watch it with sound</a></b> (1 min). Real windows, real code, real output. We only cut the waiting.</sub>
</p>

<p align="center">
  <a href="https://rattleview.com"><b>rattleview.com</b></a> ·
  <a href="#your-first-app"><b>Your first app</b></a> ·
  <a href="#try-what-is-new-about-rattle"><b>Try the proofs</b></a> ·
  <a href="docs/GUIDE.md"><b>Guide</b></a> ·
  <a href="docs/REFERENCE.md"><b>Reference</b></a> ·
  <a href="AGENTS.md"><b>For coding agents</b></a> ·
  <a href="docs/BETA.md"><b>Beta status</b></a>
</p>

## Why we built this

Rattle came out on December 17, 2026. It reads like Rust, and its compiler can prove that a program never panics, never overflows, always finishes, and keeps any promises you write down. The catch is that it only targets x86-64 Linux, and it has no way to open a window.

RattleView fills that gap for people who want to try the language now. You write the whole app in Rattle: its data, what happens on a click, and what the window shows. What you get is a native Mac app for Apple silicon, with the Mac's own buttons, tables, menus, dialogs, drag and drop, dark mode and VoiceOver support. There's no browser or Linux VM inside.

When you want proof, `rk prove` hands your source to Rattle's real compiler and tells you, in plain English, which line it can't accept. While you work, `rk live` reopens the app half a second after every save with its data intact.

Building, running and testing an app takes only Rust and a few minutes. Proofs also need Docker and one extra command.

RattleView is a good fit if you're curious about Rattle and would rather learn it on a real app than a command-line exercise, or if you want a coding agent to write an app and something stricter than tests to check its work. It's too early if you need Windows, Linux or sound, or if you're about to ship something people depend on. Rattle is a research preview, and this is a beta.

## Your first app

You need a Mac with Apple silicon, macOS 14 or later (we've only tested on 27 so far), Xcode's command line tools, and [Rust](https://rustup.rs) 1.88 or later.

```bash
git clone https://github.com/lhassa8/rattleview && cd rattleview
cargo install --path crates/rk

rk new ~/hello                    # a small working app to start from
rk live ~/hello                   # open it, and reopen it on every save
rk check ~/hello                  # test it with real clicks and typing
```

The first build takes about 20 seconds on an M2 once Rust has downloaded its dependencies. After that it's faster. Open `~/hello/src/lib.rt`, change a word and save, and the window updates. If something is missing, `rk doctor` tells you what it is and how to get it.

[The tutorial](https://rattleview.com/rattle-mac-app/) takes it from there: you build a tea timer, let the proof find a bug in it, and fix it.

From there, [the guide](docs/GUIDE.md) walks through building a small spending app. You don't need to know any Rattle to follow it.

## What an app looks like

Here is [`examples/counter`](examples/counter/src/lib.rt), minus its imports, its tests and the code that saves its data:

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

Every app has three parts: `new` creates it, `update` changes it when something happens, and `view` describes what the window should show. The kit updates the controls on screen to match, so your code has no callbacks and never touches AppKit.

Two things here aren't Rust. `#[total]` says that a function always finishes and never panics, and `rk prove` holds you to it. `ghost within: { count ≤ 1000 }` is an invariant, a promise about every `Counter` that will ever exist. It costs nothing at run time.

## Try what is new about Rattle

The quickest way to see what proofs do is to break something. Each row below is a small edit to one of the examples. We tried them all: the original is proved, and the edited copy is rejected.

| Change this | and `rk prove` says |
|---|---|
| Trust a saved file: in `counter`, change `count.min(LIMIT)` to `count` | the invariant of `Counter` may not hold any more after this |
| Forget a selection: in `spending`, remove `self.chosen = None;` in `delete` | the invariant of `Spending` may not hold any more after this |
| Be off by one: in `todo`, change `from < self.tasks.len()` to `<=` | `remove` could panic here |
| Hang: in `counter`, put `while step > 0 {}` after the first line of `update` | this loop has to end, and nothing says why it does |

Nobody had to think of these cases or write a test for them. The tea timer in the video has a similar bug. It looks fine while it counts down, and crashes one second after it reaches 0:00:

```console
$ rk prove docs/film/tea
docs/film/tea/src/lib.rt:56: this could go below what its type holds
    Event::Tick { .. } => self.left -= 1,
    needs: 1 ≤ self.left
```

Next, try writing a contract of your own. `requires` is what a function can assume, and `ensures` is what it promises in return:

```rust
#[total]
fn up(count: u32, step: u32) -> u32
    requires { count ≤ 1000 }
    ensures { (count ≤ result) × (result ≤ 1000) }
{
    if LIMIT - count < step { LIMIT } else { count + step }
}
```

Add it to `counter`, call it with `self.count = up(self.count, step);`, and it's proved. Now return 0 instead of `LIMIT`. The types still check, but the proof fails:

```console
counter/src/lib.rt:27: Rattle can't prove `returns`
    if LIMIT - count < step { 0 } else { count + step }
    needs: ⟦(count ≤ result) × (result ≤ 1000)⟧ where count = count, result = if-count-step.value
```

### What the proofs need

`rk prove` and `rk compare` run Rattle's own compiler in Docker. With Docker running, one command sets it up:

```bash
rk setup                          # once: asks, then downloads about 100 MB
rk prove ~/hello
```

The first proof takes about 3 minutes. After that, an app takes 10 to 40 seconds. These proofs assume that Rattle's standard library keeps its own promises. `rk library` proves that too. You only run it once, and it takes about 16 minutes.

Anthropic publishes the compiler as source only, so `rk setup` offers an unofficial build made by someone outside this project, and asks before downloading it. In a script, `rk setup --download` says yes. A second person built it independently and got the same file, byte for byte. The kit accepts only that file, and runs it only in Docker with the network off. If you'd rather not trust anyone's build, [PROOFS.md](docs/PROOFS.md) explains how to make your own, which takes a few hours. It also covers an experimental way to run proofs without Docker, using a Mac compiler from the Open Rattle community that you build yourself.

If you skip all this, everything else still works. Your app is tested, just not proved.

## The commands

| | |
|---|---|
| `rk new FOLDER` | creates a small working app, with instructions for coding agents |
| `rk run` | builds and opens it. Errors point to the line in your `.rt` file |
| `rk live` | does the same, and reopens the app where it was each time you save |
| `rk check` | runs the app's own tests in its real window, with real clicks and typing |
| `rk shake` | uses the app at random and compares every control with what the app says it should show |
| `rk setup` | installs Rattle's compiler, once, for the next three commands. Asks before it downloads |
| `rk prove` | proves that nothing in the app can panic, overflow or run forever, and that its invariants hold |
| `rk library` | proves Rattle's standard library, once |
| `rk compare` | sends 100,000 random events to Rattle's build and to the Mac's, and checks that both show the same thing |
| `rk bundle`, `rk ship` | makes a `.app`; signs it and has Apple notarize it |
| `rk guide`, `rk reference` | prints the docs for this version |
| `rk example` | lists the examples, or prints the source of one |

`rk prove`, `rk library` and `rk compare` need Docker and `rk setup`, and `rk compare` also needs `rk library` to have finished. The rest work right away.

## With a coding agent

Rattle is so new that no model has seen much of it, so the kit teaches it. `rk new` writes an `AGENTS.md`, which Codex and other agents read at startup, and a `CLAUDE.md` that loads the same text into Claude Code. It covers the rules, the commands, and what Rattle can and can't prove. [The reference](docs/REFERENCE.md) fits the entire API on one page, and a test fails if anything is missing from it.

Except for `rk run` and `rk live`, every command exits by itself, prints plain text, and returns a nonzero status when something is wrong. An agent can write, check, shake and prove an app unattended, and `rk prove` gives it a file, a line and usually a fix. Leave `rk live` open and you can watch the app change as the agent works.

To try it, run this in one terminal:

```bash
rk new ~/tea && rk live ~/tea
```

In another, start your agent in that folder:

```bash
cd ~/tea && git init && claude    # or: codex
```

Then ask for *a tea timer with three kinds of tea, checked and proved*.

`rk check` and `rk shake` work inside Codex's sandbox. `rk prove` has to reach Docker, so the agent will ask your permission to run it outside. The compiler itself still runs in Docker with the network off. Don't type while `rk check` or `rk shake` has its window open.

To work on the kit itself, start the agent in this repository. The instructions are in [AGENTS.md](AGENTS.md), and [CLAUDE.md](CLAUDE.md) points Claude Code to them.

## Examples

There are eleven, each between 90 and 560 lines, and all of them are proved. `rk run examples/todo` opens one. Copy whatever is useful.

<img src="docs/media/examples.jpg" width="880" alt="Six example apps: to-do, diary, spending, counter, notes and countdown">

<img src="docs/media/drawing.jpg" width="880" alt="Two more: Sketch, with a drawing of a snake in the sun, and Water, with a glass that fills up and a chart of the week">

| | What it shows |
|---|---|
| [`counter`](examples/counter) | the smallest invariant |
| [`todo`](examples/todo) | draggable rows, files, menus, dialogs |
| [`spending`](examples/spending) | a table, and fields that only accept numbers. [The guide](docs/GUIDE.md) builds this one |
| [`books`](examples/books) | a table to search and sort, with several rows selected at once and a checkbox in each row, where each row opens in its own window, and a list that prints or becomes a PDF |
| [`notes`](examples/notes) | an outline, a text editor, a divider to drag between them, several windows |
| [`countdown`](examples/countdown) | a timer that stays correct when the Mac sleeps |
| [`diary`](examples/diary) | dates, and pictures the user picks or drops in |
| [`vale`](examples/vale) | clickable pictures, a timer, and a game's rules written as invariants |
| [`sketch`](examples/sketch) | drawing with the mouse or keyboard, a slider, a pop-up menu |
| [`water`](examples/water) | a menu bar app, tabs, a chart |
| [`weather`](examples/weather) | calling a server, reading JSON, and handling everything that can go wrong |

## What you can build with it

| Works today | Not yet |
|---|---|
| text, buttons, checkboxes, sliders, pop-up menus, tabs, fields, search fields, text editors, date pickers, spinners, progress bars, tooltips | video, music |
| tables with a million rows, sorting, several selected rows at once, checkboxes, symbols and pictures in their cells, text to edit in place, outlines, lists with draggable rows | dragging things out of an app |
| custom drawing with mouse and keyboard input: charts, boards, games | automatic updates |
| pictures, SF Symbols, clickable pictures | the App Store, Intel Macs |
| multiple windows, toolbars, dividers to drag between parts of a window, menus with shortcuts, right-click menus, dialogs, default and Cancel buttons, opening and saving files, printing and PDFs with text that wraps | |
| menu bar apps | |
| HTTPS requests, and a proved JSON reader | |
| copying text, opening web pages in the browser, the Mac's alert sounds | |
| undo and redo, for typing and for what your app does | |
| dropping files and pictures on a window | |
| timers, dates and times | |
| saved data, with backups of the last ten days it changed | |
| a signed and notarized `.app`, with your own Apple Developer account | |

## How it works

```
 your app.rt ──┬── contracts blanked out ── rustc ──► the Mac app ◄── the shell: AppKit, files, time
               └── Rattle's compiler ───────────────► the proof
```

Rattle's compiler can't produce Mac programs. So the kit strips out the contracts and lets rustc build the rest for the Mac, while the real compiler proves the same source.

That means a proof covers your source, not the Mac binary, rustc, AppKit or the Rust code that talks to it. `rk compare` tests that the two builds behave the same. A proof also can't tell whether the app does what you had in mind, only whether it does what you wrote down. And Rattle itself is a research preview with known holes. [DESIGN.md](docs/DESIGN.md) lists what is proved, what is only tested, and what is taken on trust.

## Questions

**Do I have to know Rattle?** No. If you know some Rust, you can read every example.

**Do I have to write proofs?** Not for the basics. None of the eleven examples contains a handwritten proof. You write `#[total]`, plus any invariants you want, and the compiler usually finds the proof. When it can't, the message names the line and usually suggests a fix.

**Is it still Rattle if rustc builds it?** The source is, and Rattle's own compiler has to accept it before we call it proved. The Mac program comes from rustc, which is why `rk compare` exists.

**Which version of Rattle does it use?** Commit `3237c14`, the only release Anthropic has made so far.

## Where things are

| | |
|---|---|
| [`crates/rattleview`](crates/rattleview) | views, events and layout, written in Rattle and proved |
| [`crates/rattleview-mac`](crates/rattleview-mac) | the Rust code that talks to AppKit |
| [`crates/rattle-erase`](crates/rattle-erase) | strips out the contracts |
| [`crates/rk`](crates/rk) | the `rk` command |
| [`docs`](docs) | the guide, the reference, proofs, design, beta status, and [how the video was made](docs/film) |

## Tell us what broke

The most useful thing you can send us is an app you tried to build and couldn't, or an `rk prove` message that left you stuck. Include the output of `rk doctor`, and the app if you can share it.

[CHANGELOG.md](CHANGELOG.md) lists what's new, and [BETA.md](docs/BETA.md) covers what we've tested.

## License

[Apache 2.0](LICENSE), the same as Rattle. Use it, change it, and sell what you make with it. The video and its music aren't included: all rights to those are reserved, as [NOTICE](NOTICE) says.
