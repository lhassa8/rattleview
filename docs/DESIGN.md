# RattleView: design

RattleView is a kit for native Mac apps whose logic is written in [Rattle](https://github.com/anthropics/rattle), Anthropic's Rust-like language whose contracts are proved in AnTT. It only targets the Mac. It doesn't depend on Ferrokit, our earlier Rust UI kit, but it uses what we learned there.

This was first written on December 28, 2026 against Rattle commit `3237c14`, a research preview that describes itself as unmaintained, with known holes.

## The problem

| Fact | Source |
|---|---|
| Rattle only produces x86-64 Linux code. | Its README, "Limitations" |
| Its README says that building the compiler takes 4 to 6 hours on 12 cores with 32 GiB. It took us 3 h 24 min on an M2 with 8 cores and 24 GiB, in Docker. AnTT ran natively, and only the x86-64 programs went through Rosetta. The last two stages were identical, byte for byte. Anthropic has no prebuilt releases, but other people do: see [PROOFS.md](PROOFS.md). | Our own build: `scripts/prove/compiler.sh` |
| A Rattle program that foreign code calls into can't get a verdict, because that requires `proved = False`. AppKit is nothing but callbacks. | `compiler/backend/abi/ffi/README.md` |
| Rattle's syntax is Rust's, plus contracts and ghost code that never runs. | Its guide |
| AnTT, the proof checker, is written in Rust, and it builds and runs on Apple silicon. | Our own test: it builds in 3.6 minutes and checks its 3,601 library declarations in 0.7 s. Its authors only vouch for x86-64 Linux. |

## The decision

We erase the contracts and compile what's left. `rattle-erase` blanks out contracts and ghost code in `.rt` files, and rustc compiles the rest to arm64. The same source goes to the real Rattle compiler, which proves it.

```
 app.rt ──┬── rattle-erase ── rustc ──────► arm64, in the .app
          └── rattle (x86-64 Linux) ──────► proofs
```

AppKit stays outside. An app is data plus total functions, and the shell (the Rust code that talks to AppKit) calls them:

```rattle
pub trait App: Drop {
    #[total] fn window() -> Window;
    #[total] fn new() -> Self;
    #[total] fn update(&mut self, event: Event);
    #[total] fn view(&self) -> View;
    // An app has these if it needs them:
    #[total] fn windows(&self) -> Vec<Extra>;
    #[total] fn cell(&self, table: u32, row: usize, column: usize) -> String;
    #[total] fn menus(&self) -> Vec<Menu>;
    #[total] fn status(&self) -> Option<Status>;
    #[total] fn dialog(&self) -> Option<Dialog>;
    #[total] fn fetches(&self) -> Vec<Fetch>;
    #[total] fn drops(&self, window: Option<u32>) -> Drops;
    #[total] fn save(&self) -> Option<String>;
    #[total] fn timer(&self) -> Option<u32>;
    #[total] fn checks() -> Vec<Step>;
}
```

- An app saves its data as text. `save` returns it, and it comes back as an event on the next run. The file could contain anything, so whatever an app does with that text is proved for any input.
- None of these functions has a `requires`, so the shell can't call one incorrectly. If an app depends on something being true, it states it as an invariant on its own type, such as `ghost within: { count ≤ 1000 }`.
- They're all `#[total]`, so proved app logic can't panic or hang the window, short of running out of stack or memory. A trait can't require that of its methods. Each app marks its own, and the program that the verdict covers needs them to be total.
- Menus, dialogs and checks are data too, so an app contains no Rust at all. An app only touches a file when the user picks it in a dialog or drops it on a window, and the shell does the reading and writing. The network works the same way: the app says what it wants, and the shell makes the request.

| Part | Language | What it does |
|---|---|---|
| `crates/rattle-erase` | Rust | Turns `.rt` into Rust, keeping every line and column in place |
| `crates/rattleview` | **Rattle** | Views, events, the difference between two views, and layout |
| `crates/rattleview/model` | **AnTT** | Proofs about that difference |
| `crates/rattleview-mac` | Rust | The shell: windows, controls, menus, dialogs, and running an app's checks |
| `crates/rk` | Rust | The command that creates, runs, checks and bundles apps |
| `examples/` | **Rattle** | `counter`, `todo`, `notes`, `spending`, `countdown`, `diary`, `vale`, `sketch`, `water`, `weather` and `books`, plus `gate`, which measures speed and has a `main.rs` |

### How the window follows the view

A view's `id`, together with the `item` it belongs to, identifies its control. After an update, each new node takes over the control of an old node with the same kind and key, wherever that was. The shell only creates what's new and only removes what's gone.

Rows and columns aren't AppKit views. The kit computes every position, and the shell applies it. A control that moves from one row to another stays where it is in AppKit's hierarchy, so it keeps its focus, caret and undo history.

A view under a different `item` is a different control. That's how `notes` gives each note its own editor.

### Alternatives we rejected

- Run Rattle's own binaries in a Linux VM behind a Mac window. The verdict would then cover machine code, but every app would have to ship a Linux VM and x86 emulation.
- Write an arm64 backend. Rattle's reference front end runs in AnTT and could give us MIR on the Mac, so we'd no longer have to trust rustc's reading of the source. It's far more work, and it could replace the eraser later without any changes to apps.
- Relink Rattle's x86-64 objects for Rosetta. That relies on Apple keeping Rosetta, and on system calls that Linux and macOS don't share.

## What is proved, and what isn't

| Claim | Status |
|---|---|
| Applying the computed changes to the old view produces the new one, for any two lists of the same length (`changes_give_new`) | **Proved** in AnTT, with no holes. This is about the algorithm. |
| When views appear, disappear or move, no old control is used twice, and each reused one has the right kind and key (`plan_is_sound`) | **Proved** in AnTT, again about the algorithm |
| No function in `rattleview` or the eleven examples can panic, overflow, index out of bounds or run forever | **Proved** by the Rattle compiler, for all inputs |
| `Counter` stays between 0 and 1000, whatever its saved file contains | **Proved** by the Rattle compiler. It rejects eight broken copies: one with no limit, one with no limit on saved data, one that overflows, one with an endless loop, one with a method that isn't `#[total]`, and one that leans on a foreign function with a false contract. The last two are tried both before and after Rattle's library is proved. |
| The selected row in `Spending` is always a row in its list | **Proved** by the Rattle compiler. It rejects a copy that forgets to clear the selection. |
| `Json::read` accepts any text without panicking, and always finishes | **Proved** by the Rattle compiler |
| `date` and `day_of` return the right dates | Not proved, except that they always return something. `scripts/gate.sh` compares every day of the 2,000 years from 1970 with a count that advances one day at a time, and they agree. |
| `Json::read` parses JSON correctly | Not proved. On 300,000 random texts, valid and broken, it gives the same result as `serde_json`. |
| The Rattle code of `difference` implements those algorithms | Not proved. They agree on 200,000 random pairs of views. |
| Views in a row or column stay inside it and don't overlap | Not proved. It holds for 50,000 random views, each in a window with enough room. |
| The apps do the right thing beyond that, such as the to-do list deleting only what it should | Not proved, and not stated anywhere. `rk check` tests some of it. |
| The arm64 program does what the Rattle source means | Trusted, and tested. Rattle's binary and the Mac build agree on Rattle's own programs and on at least 100,000 random events for each example (`rk compare`). |
| The shell, objc2, AppKit | Trusted. This is ordinary Rust. |

A verdict covers the source as Rattle's compiler reads it, **not the arm64 binary**. We say "proved source", never "verified app".

### Where the Mac build can differ

When the eraser sees something it doesn't recognize, it leaves it for rustc to reject. That leaves a few ways for a program to build and still behave differently:

- `n as u8` truncates a number that doesn't fit. Rattle requires a proof that it fits.
- Arithmetic that overflows panics here, in every build. Rattle requires a proof that it can't.
- The standard library is Rust's, not Rattle's. For one thing, its hash maps iterate in a different order.
- Crates in editions before 2024 drop some temporaries later. We build everything as 2024.
- A panic aborts in both, with different exit statuses.
- A `.rs` module can have `#[cfg(...)]`, and `env!` reads the build's environment. Code that depends on either can be one thing in the proof, which is of the Linux build, and another on the Mac. `rk compare` only sees the difference if its random events get there.

## What Ferrokit taught us

- Use real controls and update them in place. A change should only touch its own control.
- AppKit can call back at any time, even while a view is changing. So the shell never holds a borrow of the app while AppKit runs, and an event that arrives in the meantime waits its turn.
- AppKit sometimes asks for a row that's already gone, so `cell` has to answer for any row.
- Tables should pull their text. Rows aren't copied, and a fixed row height keeps AppKit from measuring a million of them.
- Apps should test themselves through real controls, with nobody at the keyboard.

We did two things differently from Ferrokit. Apps have no signals or closures, because closures that capture `&mut` are hard to prove things about and plain data isn't. And a panic ends the process, as it does in Rattle, because an app with a broken invariant shouldn't keep going.

## Working on an app

An app is a folder with `rk.toml` and `src/lib.rt`, which contains `pub type Main = MyApp;`.

1. `rk new FOLDER` creates a starting point.
2. `rk run` builds the app and opens it. Errors name the `.rt` file and line. `rk live` does it again whenever a file is saved, and the app continues with its saved data.
3. `rk check` runs the app's `checks` in its real window: clicks, typing, menus, and what should be on screen afterward.
4. `rk shake` uses the app at random and compares its controls with its view.
5. `rk bundle` makes an optimized, unsigned `.app`. `rk ship` signs and notarizes it (phase 4).
6. `rk prove` proves the app and explains in plain English what it couldn't prove. A passing build without this step means *built and tested*, not proved.
   With `OPEN_RATTLE` set, it uses a Mac compiler that the user built from Open Rattle's source, without Docker. This is an experiment: [PROOFS.md](PROOFS.md#without-docker-experimental) says how it differs.
7. `rk compare` sends the same random events to Rattle's build and the Mac's.

[The guide](GUIDE.md) covers all of this. `rk` uses the kit from the checkout it was built from.

## Phases

Each phase ends with a check that either passes or fails.

### Phase 0: is it possible, and fast enough? Done December 28, 2026

`scripts/gate.sh RATTLE_CHECKOUT ANTT` runs all of this along with phase 1's checks. Times are p99 main-thread work per frame on an M2.

| Check | Budget | Result |
|---|---|---|
| Rattle's own programs that build here print what Rattle's tests expect | none wrong | **86 match, 0 wrong.** 24 of the 110 don't build, and say so. |
| Rattle's `.rt` files that erase without an error | all | 1,616 of 1,616 |
| The model's proof is accepted, and a broken algorithm is rejected | both | Both |
| Opening a window with a million rows | 500 ms | about 175 ms |
| Scrolling the table by a page | 8.3 ms | 6.5 to 7.4 ms |
| Reloading a million rows, many times in a row | 8.3 ms | 5.8 ms. The first one after a pause takes 25 to 40 ms |
| What the toolkit adds to changing 200 labels at once | 1 ms | 0.1 to 0.8 ms |

Our share of the 200 labels is mostly two things: asking AppKit how large each label is with its new text, and moving those that follow it in the row. The first is remembered by text and font, since a list's labels repeat. The share also depends on what else is on the screen. With one of macOS's crash notices left open, the same code measured 1.1 ms instead of 0.1 to 0.5, and the check failed.

**Known miss:** changing 200 labels at once takes 13 to 15 ms, which fits in a 60 Hz frame but not a 120 Hz one. Our original budget was 8.3 ms for the whole operation. AppKit alone takes that long for the same labels, so the budget now covers only our share, and the gate prints the miss each time. A screen like that should use a table or a drawing.

The programs that don't build here use Linux system calls, inline assembly, or library features that only Rattle has.

### Phase 1: enough to write a real app. Done December 28, 2026

This phase added views that come and go, our own layout, menus, dialogs, outlines, a text editor, and `rk`.

**Check:** a to-do app written only in Rattle passes its own checks, and typing in a field survives a row being added above it. **Passed:** all 52 steps of `examples/todo`, in its optimized bundle too. With control reuse turned off, 25 of them fail, so they really do test it.

Limits:

- File panels are only half checked. `rk check` opens the real one but chooses the file without going through it, because AppKit runs the panel in another process. We saved and opened a list by hand in the notarized to-do app, and both worked.
- Typing is checked from AppKit's `insertText` and `setMarkedText` onward, not from the keyboard. That covers the calls an input method makes (phase 5), but we haven't tried a real one, such as Japanese.
- Long lists of controls are slow. Adding a row to 1,000 rows of three controls takes about 42 ms, and some of that is the menu's. Tables have no such limit, but they only show text.

### Phase 2: the proofs. Done December 28, 2026

**Check:** the compiler gives a verdict that `Counter` keeps its limit and that its functions are total, and gives no verdict once the limit check is removed from `update`. **Passed**, for `todo` and `notes` as well. `scripts/prove.sh` runs it.

What the compiler required:

- `#[total]` isn't allowed on a trait's method, so we removed it from four in `App`.
- Derived code such as `==` is only total if the crate has `#![total(derives)]`.
- The loops in eleven functions needed invariants or measures, which are in `crates/rattleview/proofs/Invariants.antt`, and four functions needed contracts. The default tactic proves the rest.
- `todo` counted the remaining items as `len - done`. Rattle can't show that this doesn't overflow, because `filter(..).count()` has no contract in its library. `todo` now counts the remaining items directly.

We still haven't proved that `difference` is the model's algorithm.

### Phase 3: the two builds agree. Done December 29, 2026

The same events run through the Rattle binary and the Mac build, and we compare the views.

**Check:** 100,000 random events for each example, with no difference. **Passed**, with three seeds. `scripts/agree.sh` runs it in about a minute.

A single program, `crates/rk/src/compare.rs`, is built both ways. It generates the events. Most are things a user could do to the views on screen, and one in eight is anything at all, including text that two libraries might treat differently. After each event it prints the views, how they changed, where they go, the menus and the dialog, and the two outputs have to match byte for byte. It catches a Mac copy of the to-do list that uses `trim_start` instead of `trim`.

Limits:

- It's a test, not a proof. Some other event could still behave differently.
- It doesn't include the shell. Only `rk check` and `rk shake` test `rattleview-mac`, the AppKit side. Control sizes are random here.
- Rattle's binary ran through Rosetta, not on an x86-64 processor.

### Phase 4: shipping

This phase covers signing, notarizing and updates.

`rk ship FOLDER PROFILE` bundles the app, signs it with the Developer ID certificate and the hardened runtime, has the signed app check itself, sends it to Apple, staples Apple's ticket to it, and zips it. Apple accepted the to-do app on December 29, 2026. Its zip, unpacked and marked as downloaded, passes Gatekeeper's assessment (`spctl`) and the app's 52 steps on the Mac that made it. It then opened on another Mac. `rk` never sees the login, which `notarytool` keeps in the keychain.

We haven't started on automatic updates. They need a public place to download from.

**Check:** a notarized example opens on a Mac that has never seen it. **Passed** December 29, 2026, with `todo`.

### Phase 5: a beta. Done December 29, 2026

Someone with this repository can write a new app, prove it, and use it every day.

**Check:** the app that [the guide](GUIDE.md) builds passes `rk check`, `rk prove`, `rk compare` and `rk bundle`. **Passed**, with `examples/spending`. `scripts/docs.py` keeps the guide's code identical to the app's.

- `rk prove` and `rk compare` work for any app. A proof takes about half a minute, or a second or two if nothing changed.
- Apps keep their data, which is written a second after a change and on quitting. If the file can't be read, the kit leaves it alone and tells the user.
- Fonts and colors are chosen by meaning, for light and dark mode.
- A field shows what the app says, even when the app rejects what was typed. Text that an input method is still working on is left alone.

### Timers. Done December 29, 2026

An app says how often it wants a tick (`App::timer`), and each tick says how much time really passed, so a countdown stays correct no matter how late a tick arrives. `examples/countdown` uses it.

**Check:** the countdown is proved, a copy that overflows after a long sleep is rejected, and its two builds agree. In `scripts/gate.sh`, a real timer reports 1,501 of 1,509 ms in 15 ticks and stops when told to. **Passed.** We use the clock that macOS documents as continuing during sleep, and we later confirmed it by hand on a Mac that slept.

### More windows, the time, and pictures. Done December 29, 2026

- Windows are data. `App::windows` lists the ones open besides the first, and the shell opens, updates and closes them to match. Each has its own view. Events don't say which window they came from, because controls have unique ids.
- The time is an event, so an app never asks for it, and checks can set it. An app hears the time before any other event in a new second, so it's never behind by more than what the user just did.
- A picture is a name. It refers to a file in the app's `pictures`, or to the shell's own copy of one the user chose. A name can't point outside those folders, which matters because saved text can contain anything.

`examples/notes` opens notes in their own windows, and `examples/diary` has a page for each day, with a picture.

**Check:** both pass their steps, are proved, and agree in their two builds. A copy of the diary that goes back past the first day is rejected. The diary's bundle finds its own picture. **Passed.**

Copies of pictures stay after the app stops using them. As with other files, checks choose a picture without going through the real panel.

### Windows that stay put, and drag and drop. Done December 29, 2026

- The shell remembers each window's frame in `windows.txt`, next to the app's data, so apps don't have to. If the title bar would be out of reach, for example because a display was unplugged, the window moves to the nearest screen and goes back when the display returns.
- A dropped file works like one chosen in a panel. The app says what a window accepts (`App::drops`) and gets events it already handles. AppKit's text view would insert the file's path into the text, so ours passes files along if the app accepts them.
- A row moves while it's being dragged. Its `grip` sends `Event::Move` each time it passes the middle of another row. This works because a control that moves is still the same control, so AppKit keeps sending it the mouse.
- VoiceOver reads the rows in their new order, because the shell sorts AppKit's views to match.

**Check:** the to-do list's steps drag rows in both directions with the caret in one, and drop files. The diary's steps drop a picture on its text. These go through AppKit's own calls with synthetic mouse events. We also dragged a row, and a photo from the Finder, by hand, and both worked. All examples are proved and agree in their two builds. **Passed.**

Dragging out of an app, or between two apps, isn't supported.

### Table rows, and pictures that aren't files. Done December 29, 2026

- A table row moves when it's released, not during the drag, as in the Mac's own tables. So `Event::MoveRow` says where the row ends up. AppKit's selection is a position, not a row, so the shell selects the row that moved and always reports it, even if that position was already selected.
- If the table changes during a drag, the drag does nothing, because the row could be a different one by then.
- A picture can arrive in three ways: as a file, as a file that's only promised (Photos), or as raw bytes (a web page). The kit uses the first one available. TIFF, which apps often give each other, is saved as PNG. The kit never downloads a dropped picture from its URL.
- Fields use our own field editor, so that a file dropped on the field being edited also goes to the window. AppKit's would have typed its path.

**Check:** `spending` moves rows in both directions, `diary` accepts a picture's bytes on its text, and `todo` accepts a file on the field with the caret. The table steps call the same data source methods AppKit does, and don't use the mouse. **Passed.**

The automated check can't confirm that a promised file arrives, because AppKit only delivers one during a real drag. The check stops when the window accepts it. We tried these drags by hand afterward: see [BETA.md](BETA.md).

### Beta ready. Done December 29, 2026

[BETA.md](BETA.md) has the checklist, how each item was tested, and what still needs a person. Decisions we made along the way:

- `rk shake` compares the controls with the view, not with what they ought to do, which only the app's own checks know. It tests the shell, since the app's logic can't panic. File panels stay closed during it, because they run in another process and take a second each.
- Memory is measured by repeating the app's own checks from scratch, so that growth in the app's own data doesn't count. AppKit's objects have to be released after each event, as AppKit's own loop does, or every removed view stays in memory. The shell now does this after each app event as well, because timer ticks happen outside AppKit's loop.
- A running app locks its data with `flock`, which is released however the process ends. If a disk doesn't support locks, the app still runs.
- Backups are kept by day, not by launch, so opening a bad version ten times doesn't push out the good data.
- A VoiceOver name is part of a view's node, so an app sets it right where it defines the view.

### Clickable pictures, and docs for agents. Done December 29, 2026

- `picture_button` is its own kind of view, not a flag on `picture`, because AppKit uses a button for one and an image view for the other. AppKit dims a disabled picture and ours doesn't. How that should look is up to the app, and snow shouldn't turn gray.
- An app's own pictures are read once and kept in memory. Ones the user chose aren't, because photos are large.
- The reference is written by hand and checked by a script. `scripts/docs.py` fails if it leaves out a view, an event, a step or one of their fields.
- `rk` includes the docs, so an agent in an app's folder can read them without the repository, and they always match its version.

**Check:** `vale` passes its steps, is proved, and agrees in its two builds. A copy whose barn has no limit is rejected. **Passed.**

Since then, two coding agents have each built an app of over 2,000 lines from these docs alone. [The changelog](../CHANGELOG.md) lists what we fixed as a result.

### Sorting, and opening a row. Done December 31, 2026

- The app sorts, not the table. A click on a title is an event like any other, so what the rows' order means is in proved code, and the shell only draws the arrow where the app says.
- AppKit remembers a selection by position. After a sort or a search, that position can hold another item, and a Delete button would then delete the wrong one. With `.selected`, the app says which row it is after every event, as it already does for a field's text. Tables without it behave as before.
- The shell puts the arrow and the selection back after each click, in case the app didn't accept it.

**Check:** `books` sorts, searches, opens and deletes with a book selected, and does it with 5,000 books. Its steps click with synthetic mouse events. `rk shake` compares the arrow and the selection with the view.

### Right-click menus, and copying. Done December 31, 2026

- A view's menu is part of its node, like its VoiceOver name, and its items are the same data as the menu bar's. An item's click carries the view's `item`, so a menu in a list knows its row.
- The Mac's own tables let a right click act on a row that isn't the selected one. Ours selects it first, because then an app has one answer to "which row", and its menu can depend on it. If the app doesn't accept the selection, no menu opens, since it would be about another row.
- Copying a row is the shell's job. It reads the same `cell` text that the table shows, so apps get it for free.
- Checks copy to a clipboard of their own and then discard it.

**Check:** `books`, `notes` and `todo` use their menus in their steps, and `rk shake` right-clicks at random. The steps ask AppKit for the menu that a right click would open, but don't show it, because AppKit would then wait for a real mouse.

### Copying text and opening links. Done December 31, 2026

- These are questions to the app (`copies`, `opens`), and not events or commands. An app stays plain data that answers, there is no state to clear afterwards, and existing apps don't change.
- They are asked before the click reaches `update`, so a click can copy something and delete it.
- They only follow a click. A program that changes the clipboard or opens pages by itself is a nuisance.
- Only web pages and emails open. Other addresses can start programs or open files.
- `rk compare` writes down both answers for every click, so the two builds are compared on them too.

**Check:** `spending` copies its list and `books` opens a page in their steps. Neither the user's clipboard nor browser is used for that.

### Undo and redo. Done December 31, 2026

- Both trial apps had to invent undo, and one gave its own menu item ⌘Z, which fights with Edit > Undo. So the Edit menu's two items are the kit's now.
- They ask the window's undo manager first, if the user is in a field or an editor and has typed. Otherwise they ask the app (`undoes`, `redoes`) and send `Event::Undo` or `Event::Redo`. The app keeps its own history, in whatever form suits its data, and its proofs cover it.
- Each editor has its own history of typing, which goes when the editor does. With the window's shared one, Undo reached into an editor that had been replaced, and crashed. `rk shake` found that in the first app with two editors in a window.
- AppKit changes a field's text on undo without telling its delegate. The app kept what was typed and put it back with the next event. The shell now reports the change itself. `rk shake` found this the first time it tried ⌘Z.

**Check:** `todo` takes back a deletion and does it again in its steps, and `rk shake` chooses Undo and Redo at random, in text and out of it.

### Selecting several rows. Done December 31, 2026

- A table takes one row unless the app asks for more with `.several()`, and then its selection is a different event, `SelectRows`, with all the rows each time. An app that was written for one row never gets a list it doesn't expect, and an app that wants several has one event to handle instead of two.
- The view holds the selected rows as a list either way, so `.selected` and `.selected_rows` are the same thing to the shell, which selects the first of them in a table that takes one.
- A right click on one of several selected rows leaves them selected, as in Finder. On any other row it selects that one alone. Return opens a row only if it's the only one selected.
- Copy takes every selected row, one to a line.
- A `movable_table` stays with one row. Dragging several rows at once needs an event that says where each went, and nobody has asked for it yet.

**Check:** `books` selects two books, turns the order around, copies both, and deletes several at once in its steps. `rk shake` selects none, one or a few rows at random and compares the table's selection with the view's. A shell that kept only two of the app's rows selected was caught within 65 steps. `scripts/checks/rows` is a small app for the gate, with a table that doesn't follow the app: its selection survives rows going away, and a change from several rows to one.

### A divider to drag. Done December 31, 2026

- The layout is the kit's, in proved code, and AppKit's split view would have taken a part of it away. So a `split` is two places with a gap, like a row of two, and the shell only adds a view in the gap that follows the mouse.
- Where the divider is belongs to the app, as a slider's value does. A drag asks (`Event::Divide`), the app stores the number, and `place` keeps both parts at least as large as what is in them needs. An app can save the number, limit it, or ignore the drag.
- The first part's size is the one that is given, and the second gets the rest. When the window grows, the second part grows, which is what a sidebar wants.

**Check:** `notes` drags its divider past both ends and finds it again in the next run. `scripts/checks/splits` has a split inside another, across and down. `rk shake` drags every divider to anywhere, also far outside the window.

### A spinner and a bar. Done December 31, 2026

- Both are views like a label: the app shows a spinner while its own data says it's waiting, and a bar says how far it is by two numbers. Nothing starts or stops them. When the wait is over, the app leaves the spinner out.
- The bar jumps to its value. AppKit can animate it, but then what is on the screen isn't what the app says for a while, and `rk shake` compares the two.
- They have no `id`, since the user can't do anything to them. Checks ask whether a spinner turns anywhere, and whether some bar shows two numbers, as `Shows` asks for a text.

**Check:** `weather` has a spinner while it waits for its server, and `countdown` a bar for the time that is gone. `rk shake` compares every bar with the view.

### Return and Escape for buttons. Done December 31, 2026

- The key is part of the button, as in AppKit, and not an event of its own: the app gets the same `Click` as for the mouse, and a button that can't be clicked ignores its key.
- Whatever the user is in has the key first, which is AppKit's own order. So Return in a field is still `Submit`, and an app that wants it to finish the form says so itself. Sending a click as well would do the form's work twice in apps that handle both.
- While a field is being typed in and another window has the keys, AppKit says that the default button has no key, and gives it back afterward. So the shell sets the key whenever the app's view changes, without asking what it is now, and `rk shake` allows for it.
- When the app gives an editor or a field other text than the user typed, what Undo knew of the typing is dropped. It remembers places in the old text, and taking it back crashed where the new text was shorter. `rk shake` found that in `notes`, where one note shows in two windows.

**Check:** `scripts/checks/form` presses both keys from a field, an editor and a table, with the default button enabled and not. `rk shake` presses Escape anywhere, and Return where nothing is being typed.

### Sounds. Done January 1, 2027

- A sound is an answer like the others: the app says which one goes with the state it's in, and the shell plays it when that answer changes. There is no command to play one, so `update` still only changes data, and both builds can be compared on what they would play.
- It plays once per change, as a fetch is sent once. An alarm can then simply ask for its sound for as long as it rings.
- Only the Mac's own sounds, by name. A sound file of the app's would need the `pictures` folder's rules for another kind of file, and nobody has asked.

**Check:** `countdown` rings when it's over, once, in its steps. A test finds each sound that the docs name on this Mac and plays one at no volume. Checks themselves are silent.

### A date picker. Done January 1, 2027

- Its value is a day number, the same one as `Time::day`, so an app compares it with today and stores it without a calendar of its own. `date` and `day_of` turn it into a date and back, in proved code.
- The shell turns AppKit's moment into that day with the user's clock, at noon, so that no change to summer time puts it in the day before.
- It has no limits of its own beyond 1970 and the year 9999. An app that wants some takes another day than the one it's given, and the picker then shows the app's.
- Both trial apps had typed dates into text fields and parsed them.

**Check:** `diary` goes to any day with it, and to today for a day that hasn't come. `rk shake` sets it to days around the one it shows, also before 1970.

### Tips. Done January 1, 2027

- `.tip(words)` shows words when the mouse rests on a control. A button that is only a picture, or a grip, says nothing else to someone who sees it.
- It's a field of the node, as the VoiceOver name is, and not of each kind of view: every control can have one, and none has to handle it.
- The two stay apart. A VoiceOver name replaces what the control says, and a tip adds to it, so one text seldom suits both.

**Check:** `vale` has tips on its seeds and a tip on Pause that changes, and `todo` on its grips. `rk shake` compares every control's tip with the view. With a changed tip left unshown, both the step and shake fail.

### A search field. Done January 1, 2027

- `search_field` is a field with `search: true`, and not a kind of view of its own. The app gets the same `Edit` and `Submit`, so a list that was searched with a `field` changes one word.
- AppKit sends a search field's action for Return, but also twice whenever the field is cleared. So Return is found where the key's command is, and the action only serves to tell the app of a text that changed without any typing: a field cleared while the caret is elsewhere says so in no other way.
- Escape empties the field, as everywhere on the Mac, and goes to the window's Escape button only when there is nothing to empty.
- `Step::Return` now goes the way the key does, through the text's owner, for every field and editor.

**Check:** `books` searches with one and clears it. `scripts/checks/form` has one beside a default button and an Escape button: Return is only a `Submit`, Escape empties it before it cancels, and the clear button works from another field. `rk shake` found that last case. It clears search fields at random, and compares the kind of each field with the view.

### Pages: a PDF, and the printer. Done January 1, 2027

- An app draws its pages, with the shapes it already draws a `drawing` with. `Paper` is a size and a `Vec<Shape>` for each page, so where a page ends is the app's to decide, in code that can be proved. `books` proves that forty lines to a page never overflows and always ends, also when a title takes several of them.
- We didn't print views. A window is laid out for a screen, and what a user wants on paper (an invoice, a list, a report) rarely looks like the window that it came from.
- `Dialog::Pdf` and `Dialog::Print` are two more answers of `dialog`, so nothing new is asked of the shell: the app says what it wants for as long as it wants it.
- Both go through AppKit's print operation, which is the one way to get a PDF of several pages with text that stays text. The PDF is made in a temporary file and then written where the user chose, all at once, as a text is.
- The pages are drawn in light mode. A color such as `Normal` is white on a dark screen, which paper has no use for.
- The kit adds nothing to a page: no margins and no page numbers.
- Checks never show the print dialog, which would go and look for printers. `Step::Pages` does make the PDF, and counts its pages and measures them.

**Check:** `books` saves 5,000 books as 125 pages, and prints the two pages that a search leaves, whose second has its line under the titles. `rk shake` answers both dialogs at random.

### Text that wraps, in a drawing or on a page. Done January 1, 2027

- `words` draws one line. An invoice has descriptions of any length, and a list on paper has long titles. `books` cut them short at 44 letters, which is the kind of thing both trial apps did.
- The shell could wrap text in a box, but then only the shell would know how many lines it made, and the app couldn't say where the next row or the next page begins. Where a page ends is the app's decision, in code that can be proved. So the lines have to be broken there.
- The kit therefore knows how wide the Mac's fonts are. `lines.rt` has a table for each of the six fonts: the Latin letters with all their marks, as Vietnamese has them too, the Greek and Cyrillic ones, the digits and the common signs, in 1024ths of a point. `measure` adds them up, and `wrap` breaks lines with that sum. It's arithmetic, and it's proved like the rest.
- The sum is never less than what AppKit draws. AppKit moves some pairs of letters together (AV, To) and none apart, so a line that is measured to fit does fit, and is usually a point or two short of what it could be.
- Characters without a table are guessed on the safe side: as wide as the font is high for Chinese, Japanese and Korean, half again for emoji, a tenth more than the height for the rest. Their lines break early, which is the smaller harm. A few rare signs are wider than the guess.
- The tables are what macOS 27 draws. `scripts/widths.swift` makes them, and a test of the shell compares every entry with AppKit, so another version of macOS with other fonts is found by `cargo test` and not by a user.
- `line_height` gives an `i32`, since what an app does with it is add it to a `y`.
- Lines break at spaces alone. Nothing is hyphenated, and a word wider than the line is cut where the line ends.

**Check:** the kit's tests wrap 3,000 random texts and find no line too wide and no letter lost. The shell's tests hold all 6,090 table entries against AppKit, and draw wrapped lines of eleven sentences in every font at four widths. `rk compare` has both builds wrap random text after every event. `books` prints titles of several lines.

### Cells with a checkbox, a symbol or a picture. Done January 1, 2027

- A cell is still text that the app is asked for. What comes before the text is a second question, `mark`, with the same row and column. An app that never answers it has the tables it had, and their cells are the same labels as before, made the same way.
- A cell with a mark is a view of another kind: AppKit's own cell view, with a checkbox or an image view and a label in it. The row tells such a view when it's selected, so the text turns white there as everywhere else.
- A checkbox is the app's data, as a `toggle` is. A click sends `Event::Mark` with what the user wants, and the box then shows what `mark` says. If the app takes the event and changes nothing, the box goes back.
- The box and the text are two things. A click on the text selects the row, and a double click there opens it. The box takes its own clicks, so ticking one doesn't change the selection, and ticking it twice fast doesn't open anything.
- A picture is made small once, at the size it shows, and kept. A table of photos would otherwise read each whole photo again whenever its row scrolled into view.
- When a cell gets a mark or loses it while its row stays, only that cell is made anew.
- Copy writes a checkbox that is on as ✓, so a pasted row still says it.
- Every marked cell has its mark at the left. A column where only some rows have one doesn't line up its text, and an app that wants it to gives every row a symbol.

**Check:** `books` ticks books as read in its table and in a book's own window, sorts by the boxes, and opens a saved list from before there were any. `scripts/checks/cells` has all three marks in a table whose rows move: a click the app refuses, and cells that gain and lose a picture in place. `rk shake` clicks boxes at random and compares every cell that shows with what the app says. With the refresh after a click left out, or the remake of a changed cell, the steps and shake both fail.

### Column widths. Done January 1, 2027

- Every column was 160 points wide, and a fourth one no longer fit in a window of 600. A column of checkboxes made that plain, but any table of numbers had the same trouble.
- `.wide(column, points)` is all there is. The first column still takes the room that is left, so an app names only the columns that should be narrow, or wide.
- The user can drag a column's edge, and that stays. The shell sets a width only when the app gives another one than it gave before, so a view that says the same thing again and again doesn't undo the drag.
- The widths weren't saved between runs at first, and neither was the order of columns that the user moved. They are now: see below.

**Check:** `books` has a narrow year and a narrow column of boxes, and `Step::Wide` measures them. `scripts/checks/cells` changes a width while it runs, and the column beside it stays as it was.

### A toolbar. Done January 1, 2027

- A Mac app with more than a handful of commands has a toolbar, and an app without one has to spend a row of its window on buttons. It was the plainest thing missing next to the Mac's own apps.
- It is one more answer of the app, as its menus are: `toolbar(window)` gives the buttons for that window now, and the shell makes the real toolbar agree. Whether a button can be clicked is part of the answer, so the shell turns off AppKit's own asking around.
- A click is `Event::Click` with the button's `id`, which is what a menu item sends. Most toolbar buttons have a menu item that does the same, and the app then handles both in one place.
- A button is a symbol with a name. The name is the tooltip and what VoiceOver says, and it shows in place of a symbol that is missing. There are no pictures of the app's own, no menus under a button, and no search field in the toolbar yet.
- AppKit knows a button by a name, which here is its `id`. The second button with an `id` that the toolbar has already is left out. Buttons that stay are changed in place, so one that is under the mouse doesn't flicker when its neighbor is disabled.
- Users can't customize it. What they moved would have to be kept and matched with what the app says next, and few people do it.
- Every toolbar has a name that no other one of the run has. AppKit takes toolbars with the same name for one, so a button that was taken from one window's toolbar went from another window's too, and the app stopped when that one had fewer buttons. `rk shake` found this within a few hundred steps. For the same reason a window keeps its one toolbar while it shows none, and puts it back on later.

**Check:** `scripts/checks/tools` has buttons that come and go, a button that changes its name, one without a symbol, one with an `id` used twice, no toolbar at all, and a second window with a toolbar of its own. `books` prints from its toolbar. `rk shake` clicks toolbar buttons at random and compares each window's toolbar with what the app says. With one name for all toolbars, the app stops in the steps that change a toolbar while a second window is open.

### Columns as the user left them. Done January 1, 2027

- A user who drags a table's columns into an order and to widths that suit their data expects to find them so tomorrow. It's the same wish as for a window's frame, and the shell grants it the same way: in a file of its own, `columns.txt`, next to the app's data. Apps do nothing for it.
- A table is known by its `id` and `item`, as its events are. If it has another number of columns than it had, what was kept is for another table and isn't used.
- The rule for widths during a run holds across runs too: a column that the user dragged stays so until the app gives it another width than before. So each width is kept with what the app said of that column at the time, and the app's width wins when it says something else now. An app whose new version has other widths isn't stuck with the old ones.
- AppKit reports a column's new width the same way whether the user dragged it or a window's new size gave the first column more room, so both are noted. That costs a line in a file.
- In checks, `DragColumn` and `MoveColumn` set the width and the place directly, which is what a drag ends in. They don't go through the header's own tracking of the mouse.

**Check:** `scripts/checks/cells` drags a column, moves another to the front, reopens and finds both, and its cells still show their own column's text. A width that the app changes in the next run wins. `rk shake` drags and moves columns at random in every app with a table, which found that a check's double click has to aim at a cell's text: in a column dragged narrow, the middle of the cell is its checkbox. With the columns not put back, or the app's new width not winning, the steps fail.

### Text that the user changes in a cell. Done January 1, 2027

- A table was for reading. To change a row, an app had fields beside the table or a window for the row, which is a lot of app for fixing a typo in a name.
- `.editable(column)` is per column, and not per cell. An app that wants to keep one cell as it is ignores the event for it, and the cell goes back. That needs no new method of `App`.
- The app hears once, when the user is done: `Event::EditCell` with the whole text. A field tells the app of every key because the app holds the field's text. A cell's text is the app's answer to `cell`, and half a word in it is nobody's business yet. So there's nothing to take back on Escape either.
- After the event the cell shows what `cell` says, whatever was typed. That's the same rule as for a checkbox: the app stores it or doesn't.
- How it starts is the Finder's way: a double click on the text, Return with the row selected, or a click on the text of a row that is already selected. The last one is AppKit's own. Return therefore no longer opens a row in a table that has such a column, and a double click opens it only beside the text. A table without `.editable` is as it was.
- If `rows` or `version` changes while the user types, the shell ends the typing and sends nothing. The event names a row by its place, and after a sort or a deletion that place holds another row. Dropping a few typed letters is the smaller harm. What else the app shows meanwhile, with the same `version`, leaves the typing alone. The same happens if the column stops being editable.
- Asking a field for its text while the user types in it makes that text the field's own, and Escape then has nothing to go back to. The random check did exactly that and found it. The shell shows the app's text again after Escape, and the check now looks away from a cell that is being typed in.

**Check:** `spending` renames an entry and changes an amount in place, with an amount that isn't one and a name that is empty. `scripts/checks/edits` has text beside a checkbox, a row that refuses, a row that goes for an empty name, rows that turn around under the typing, a column that locks, and Undo after each. `rk shake` starts typing in cells at random. With the text left as typed after Escape, or the typing kept when the rows change, the steps fail.

### A check with a real server. Done January 1, 2027

- An app's own checks answer for the server, so they never run the code that asks a real one. That code decides where an app's key may go, and it had only been tried by hand.
- `CHECK=net` runs `examples/gate` as an app with 24 requests. Most go to a small server in the same process, and the rest are ones that must never be sent. The server sends data that isn't text, answers that are too large or come in pieces, hangs up, and redirects to another server. It records what it was asked, so the check can say that no other server saw the key.
- `gate.sh` runs it each time. With the redirect rule taken out, three of its checks fail.
- It found that a byte order mark before an answer reached the app, where `Json::read` refuses it. The shell drops it now: it says how a text is written, and is no part of the text.

## License and name

The license is Apache 2.0, the same as Rattle's. It doesn't cover the video or its music (see `NOTICE`). No code from Rattle or Ferrokit is copied here.

"Rattle" is Anthropic's name, and Rattle's license doesn't give us any right to it. They could ask us to choose another.
