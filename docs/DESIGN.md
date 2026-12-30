# RattleView: design

Native Mac apps whose logic is written in [Rattle](https://github.com/anthropics/rattle), Anthropic's Rust-like language with contracts proved in AnTT. Mac only. It doesn't depend on Ferrokit, but uses what Ferrokit taught.

Written 2026-12-28 against Rattle commit `3237c14`, a research preview that says it is unmaintained and has known holes.

## The problem

| Fact | Where it comes from |
|---|---|
| Rattle only makes x86-64 Linux code. | Its README, "Limitations" |
| Building its compiler takes 4 to 6 hours on 12 cores with 32 GiB, says its README. **It took 3 h 24 min here**, on an M2 with 8 cores and 24 GiB, in Docker: AnTT ran natively, and only the x86-64 programs went through Rosetta. The last two stages were equal, byte for byte. Anthropic has no prebuilt releases, but others do: see [PROOFS.md](PROOFS.md). | Tried here: `scripts/prove/compiler.sh` |
| A Rattle program that foreign code calls can't have a verdict: it needs `proved = False`. AppKit is all callbacks. | `compiler/backend/abi/ffi/README.md` |
| Rattle's syntax is Rust's, plus contracts and ghost code that never run. | Its guide |
| AnTT, the proof checker, is Rust, and **builds and runs on Apple silicon**. | Tried here: 3.6 minutes to build, and it checks its 3,601 library declarations in 0.7 s. Its authors vouch only for x86-64 Linux. |

## The decision

**Erase and compile.** `rattle-erase` blanks the contracts and ghost code out of `.rt` files, and rustc compiles the rest to arm64. The same source can go to the real Rattle compiler, which proves it.

```
 app.rt ──┬── rattle-erase ── rustc ──────► arm64, in the .app
          └── rattle (x86-64 Linux) ──────► proofs
```

**AppKit stays outside.** An app is data and total functions, and the shell calls them:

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

- **An app's data for its next run is a text** that `save` gives, and that comes back as an event. The file may hold anything, so what an app does with it is proved for any text.
- **None has a `requires`,** so the shell can't call one wrongly. What an app relies on is an invariant of its own type (`ghost within: { count ≤ 1000 }`).
- **All are `#[total]`.** So proved app logic can't panic or hang the window, other than by running out of stack or memory. A trait can't ask that of its methods, so each app's own say it, and the program that an app's verdict is about needs it.
- **Menus, questions and self-checks are data too,** so an app has no Rust in it at all. An app touches files only when the user chooses one in a dialog or drops one on a window: the shell reads or writes that one. The network is the same: the app says what it wants to know, and the shell asks.

| Part | In | What it does |
|---|---|---|
| `crates/rattle-erase` | Rust | `.rt` to Rust, keeping each line and column |
| `crates/rattleview` | **Rattle** | Views, events, the difference between two views, and the layout |
| `crates/rattleview/model` | **AnTT** | The proofs about that difference |
| `crates/rattleview-mac` | Rust | The shell: windows, controls, menus, dialogs, and doing an app's checks |
| `crates/rk` | Rust | The command that makes, runs, checks and bundles apps |
| `examples/` | **Rattle** | `counter`, `todo`, `notes`, `spending`, `countdown`, `diary`, `vale`, `sketch`, `water` and `weather`; and `gate`, which measures, with a `main.rs` |

### How the window follows the view

- **A view's `id`, and the `item` it is `of`, say which control is whose.** After an update, a node takes over the control of an old node with the same kind and key, wherever it was. Only what is new is made, and only what is gone is removed.
- **Rows and columns aren't AppKit views.** The kit works out every place, and the shell sets it. So a control that goes from one row to another stays where it is in AppKit, with its focus, caret and undo.
- **A view under another `item` is another control.** That is how `notes` gives each note an editor of its own.

### Considered and not chosen

- **Run Rattle's own binaries in a Linux VM** beside a Mac window. It keeps the verdict on machine code, but every app would ship a Linux VM and x86 emulation.
- **Write an arm64 backend.** Rattle's reference front end, which runs in AnTT, could give us MIR on the Mac. That would drop rustc's reading of the source from what is trusted. It is much more work, and could replace the eraser later without changing an app.
- **Relink its x86-64 objects for Rosetta.** It rests on Apple keeping Rosetta, and on calls that Linux and macOS don't share.

## What is proved, and what isn't

| Claim | Status |
|---|---|
| Making the computed changes to the old view gives the new one, for any two lists of the same length (`changes_give_new`) | **Proved** in AnTT, with no holes. It is about the algorithm. |
| When views come, go or move, no old control is used twice, and each one used is of the right kind and key (`plan_is_sound`) | **Proved** in AnTT, likewise about the algorithm |
| No function of `rattleview` or of the ten examples can panic, overflow, index out of bounds or run forever | **Proved** by the Rattle compiler, for all inputs |
| `Counter` stays within 0 to 1000, whatever its saved file holds | **Proved** likewise. Five broken copies are refused: with no limit, with none for saved data, with an overflow, with an endless loop, and with a method that isn't `#[total]`. |
| The chosen row of `Spending` is always one of its list's | **Proved** likewise. A copy that forgets to clear it is refused. |
| `date` and `day_of` give the right dates | Not proved, other than that they always give an answer. Every day of the 2,000 years from 1970 agrees with one counted a day at a time, which `scripts/gate.sh` runs. |
| `Json::read` takes any text without a panic, and always ends | **Proved** likewise |
| It reads JSON right | Not proved. 300,000 random texts, good and broken, give the same as `serde_json`. |
| The Rattle code of `difference` is those algorithms | Not proved. 200,000 random pairs of views agree. |
| Views in a row or column are inside it, and don't cover each other | Not proved. 50,000 random views agree, each in a window with room for it. |
| That the apps do the right thing beyond that, such as that the to-do list deletes only what it should | Not proved, and not stated. `rk check` tests some of it. |
| The arm64 program does what the Rattle source means | Trusted, and tested: on Rattle's own programs, and on 100,000 or more random events for each example (`rk compare`), where Rattle's binary and the Mac build agree |
| The shell, objc2, AppKit | Trusted. Ordinary Rust. |

A verdict is about the source as Rattle's compiler reads it, and **not about the arm64 binary**. We say "proved source", never "verified app".

### Where the Mac build can differ

The eraser leaves what it doesn't know for rustc to refuse. These are the ways left for a program to build and yet differ:

- **`n as u8`** cuts a number that doesn't fit. Rattle asks for a proof that it does.
- **Arithmetic** that would overflow panics here, in every build. Rattle asks for a proof.
- **The standard library** is Rust's, not Rattle's. Its hash maps have another order, for one.
- **A crate in an edition before 2024** drops some temporaries later. We build all as 2024.
- **A panic** aborts in both, with another exit status.

## What Ferrokit taught

- **Real controls, updated in place.** A change touches only its own control.
- **AppKit calls back at any time,** also while a view changes. So no borrow of the app is held while AppKit runs, and an event that arrives meanwhile waits its turn.
- **AppKit may ask for a row that has gone.** `cell` answers for any row.
- **A table pulls its text.** Rows aren't copied, and one fixed row height keeps AppKit from measuring a million.
- **Apps check themselves,** through real controls, with nobody there.
- **Differently from Ferrokit:** no signals or closures in the app. Closures that capture `&mut` are hard to prove things about, and plain data isn't. And a panic ends the process, as in Rattle, since an app whose invariant broke shouldn't go on.

## Working on an app

An app is a folder with `rk.toml` and `src/lib.rt`, which says `pub type Main = MyApp;`.

1. `rk new FOLDER` makes one to start from.
2. `rk run` builds it and opens it. Errors name the `.rt` file and line. `rk live` does so again each time that a file is saved, and the app goes on with what it saved.
3. `rk check` does the app's `checks` on its real window: clicks, typing, menus, and what has to show then.
4. `rk shake` uses the app at random, and compares its controls with its view.
5. `rk bundle` makes an optimized `.app`, not signed. `rk ship` signs and notarises it (phase 4).
6. `rk prove` proves it, and says in plain words what it can't. A green build without that means *built and tested*, not proved.
7. `rk compare` sends it the same random events in Rattle's build and in the Mac's.

[The guide](GUIDE.md) goes through all of it.

`rk` uses the kit in the checkout it was built from.

## Phases

Each ends with a check that passes or fails.

### Phase 0: is it possible, and fast enough? Done, 2026-12-28

`scripts/gate.sh RATTLE_CHECKOUT ANTT` runs all of this, and phase 1's checks. Times are an M2's main-thread work per frame, p99.

| Check | Budget | Result |
|---|---|---|
| Rattle's own programs that build here print what Rattle's tests expect | none wrong | **86 the same, 0 wrong.** 24 of the 110 don't build, and say so. |
| Rattle's `.rt` files that erase without an error | all | 1,616 of 1,616 |
| The model's proof, and a broken algorithm is refused | accepted, refused | Both |
| A window with a million rows opens | 500 ms | about 175 ms |
| Scrolling the table by a page | 8.3 ms | 6.5 to 7.4 ms |
| Reloading a million rows | 8.3 ms | 5.8 ms |
| What the toolkit adds to changing 200 labels at once | 1 ms | 0 to 0.6 ms |

**Known miss:** changing 200 labels at once takes 13 to 15 ms, which fits a 60 Hz frame and not a 120 Hz one. The first budget was 8.3 ms for all of it. AppKit alone takes as long for the same labels, so the budget is now on our share, and the gate prints the miss each time. A screen like that should be a table or, later, a canvas.

The programs that don't build here use Linux calls, inline assembly, or library parts that only Rattle has.

### Phase 1: enough to write a real app. Done, 2026-12-28

Views that come and go, our own layout, menus, dialogs, outlines, a text editor, and `rk`.

**Check:** a to-do app written only in Rattle. Its self-checks pass, and typing in a field survives a row being added above it. **Passes:** all 52 steps of `examples/todo`, also in its optimized bundle. With the reuse of controls switched off, 25 of them fail, so they do test it.

What it doesn't do yet:

- **File panels are only half checked.** `rk check` opens the real one, but then chooses a file around it: AppKit runs it in another process. The owner saved and opened a list by hand in the notarised to-do app, and both work.
- **Typing is checked from AppKit's `insertText` and `setMarkedText` on,** not from the keyboard. So an input method's calls are checked (phase 5), and a real one, for Japanese say, wasn't tried.
- **Long lists of controls are slow.** Adding a row to 1,000 rows of three controls takes about 42 ms, some of it the menu's own. A long list belongs in a table, which has no such limit but only shows text.

### Phase 2: the proofs. Done, 2026-12-28

**Check:** a verdict that `Counter` keeps its limit and that its functions are total; and with the limit check removed from `update`, no verdict. **Passed**, for `todo` and `notes` too. `scripts/prove.sh` runs it.

What the compiler asked for:

- `#[total]` can't stand on a trait's method, so four came off `App`.
- Derived code such as `==` is total only if the crate says `#![total(derives)]`.
- Invariants or measures for the loops of eleven functions, in `crates/rattleview/proofs/Invariants.antt`, and four functions' contracts. The default tactic proves the rest.
- `todo` counted what is left as `len - done`, which can't be shown not to overflow, since `filter(..).count()` has no contract in Rattle's library. It now counts what is left.

Still open: that `difference` is the model's algorithm.

### Phase 3: the two builds agree. Done, 2026-12-29

Run the same events through the Rattle binary and the Mac build, and compare the views.

**Check:** 100,000 random events for each example, with no difference. **Passed**, with three seeds. `scripts/agree.sh` runs it in about a minute.

One program, `crates/rk/src/compare.rs`, is built both ways. It makes up the events, most of them what a user could do to the views on screen, and one in eight anything at all, with text that two libraries could treat differently. After each event it prints the views, how they changed, where they go, the menus and the question, and the two outputs have to be equal byte for byte. A Mac copy of the to-do list with `trim_start` for `trim` is caught.

What it doesn't show:

- **It's a test, not a proof.** Another event could still differ.
- **The shell isn't in it.** AppKit's side, `rattleview-mac`, has only `rk check`. The controls' sizes are random here.
- **Rattle's binary ran through Rosetta,** not on an x86-64 processor.

### Phase 4: shipping

Signing, notarising, and updates. Needs the owner.

`rk ship FOLDER PROFILE` is written: it bundles the app, signs it with the Developer ID certificate and the hardened runtime, has the signed app check itself, sends it to Apple, staples the answer to it and zips it. Apple accepted the to-do app on 2026-12-29. Its zip, unpacked and marked as downloaded, passes Gatekeeper's assessment (`spctl`) and the app's 52 steps on the Mac that made it. It then opened on another Mac. `rk` never sees the login, which `notarytool` keeps in the keychain.

Updates aren't started. They need a public place to download from, and so the owner's decision.

**Check:** a notarised example opens on a Mac that has never seen it. **Passed**, 2026-12-29, with `todo`.

### Phase 5: a beta. Done, 2026-12-29

Someone with this repository can write a new app, prove it, and use it every day.

**Check:** the app that [the guide](GUIDE.md) builds passes `rk check`, `rk prove`, `rk compare` and `rk bundle`. **Passed**, with `examples/spending`. `scripts/docs.py` keeps the guide's code the same as the app's.

- **`rk prove` and `rk compare`** work for any app. Proving one takes about half a minute, and a second or two if nothing changed.
- **Apps keep their data,** written a second after a change and on quitting. A file that can't be read is left alone, and the user is told.
- **Fonts and colours** by what they mean, for light and dark mode.
- **A field shows what the app says,** also when the app refuses what was typed. Text that an input method still works on is left alone.

What it lacks: updates, and the network. Nobody but Claude has written an app with it yet.

### Timers. Done, 2026-12-29

An app says how often it wants a tick (`App::timer`), and a tick says how much time really passed. So a countdown stays right however late a tick comes. `examples/countdown` uses it.

**Check:** the countdown is proved, a copy that a long sleep would make overflow is refused, and its two builds agree. A real timer, in `scripts/gate.sh`, tells an app 1,501 of 1,509 ms in 15 ticks, and stops when told. **Passed.** The clock is the one that macOS says goes on during sleep; that wasn't tried with a Mac that really slept.

### More windows, the time, and pictures. Done, 2026-12-29

- **Windows are data.** `App::windows` lists those that are open beside the first one, and the shell opens, changes and closes them to match. Each has its own view, which follows the app as the first one's does. An event doesn't say which window it is from, as controls have ids of their own.
- **The time is an event,** so an app never asks for it, and checks can say what time it is. An app hears it before any event in another second, so it is never behind by more than what the user has just done.
- **A picture is a name.** It stands for a file in the app's `pictures`, or for the shell's own copy of one that the user chose. A name can't lead out of those folders, since a saved text can hold anything.

`examples/notes` opens notes in windows, and `examples/diary` has a page for each day, with a picture.

**Check:** both pass their steps, are proved, and agree in their two builds. A copy of the diary that goes back before the first day is refused. The diary's bundle finds its picture in itself.

What it doesn't do:

- **Copies of pictures stay** after the app stops using them.
- **Choosing a picture is checked around the real panel,** as for other files.

### Windows that stay put, and drag and drop. Done, 2026-12-29

- **The shell remembers each window's frame,** in `windows.txt` beside the app's data, so an app has nothing to do for it. If the title bar would be out of reach, as after a screen is gone, the window comes to the nearest screen, and goes back when the screen does.
- **A dropped file is as one chosen in a panel.** An app says what a window takes (`App::drops`), and gets the events that it knows already. AppKit's text view would put the file's path in the text, so ours passes files on if the app takes them.
- **A row moves while it's dragged.** Its `grip` sends `Event::Move` each time that it passes the middle of others. That works since a control that goes elsewhere stays the same one, so AppKit goes on sending it the mouse.
- **VoiceOver reads the rows in their new order,** which the shell sorts AppKit's views into.

**Check:** the to-do list's steps drag rows both ways with the caret in one, and drop files, and the diary's drop a picture on its text. They go through AppKit's own calls and mouse events, but those are made up. The owner then dragged a row, and a photo from the Finder, by hand, and both work. All examples are proved, and agree in their two builds.

What it doesn't do: drag anything out of an app or between two apps.

### Table rows, and pictures that aren't files. Done, 2026-12-29

- **A table's row moves when it's let go,** not while it's dragged, as in the Mac's own tables. So `Event::MoveRow` says where the row ends up. AppKit's selection is a place and not a row, so the shell selects the row that moved and always says so, also if the place was selected before.
- **If the table changes during a drag,** the drag moves nothing: the row may be another one by then.
- **A picture can come in three ways:** a file, a file that is only promised (Photos), or the bytes alone (a web page). The first that there is counts. TIFF, which is what apps give each other, is kept as PNG. The kit never fetches a picture's address, since it doesn't use the network.
- **Fields have an editor of ours,** so that a file dropped on the one being typed in is for the window too. With AppKit's own its path was typed.

**Check:** `spending` moves rows both ways, `diary` takes a picture's bytes on its text, `todo` takes a file on the field with the caret. The table's steps call what AppKit calls on its data source, and don't work the mouse.

**Not checked:** that a promised file arrives. AppKit gives one only in a real drag, so the check stops at the window taking it. Nor was a row of a table, or a picture from a browser, dragged by hand yet.

### Beta ready. Done, 2026-12-29

[BETA.md](BETA.md) has the checklist, what was checked for each line, and what still needs a person. What was decided on the way:

- **`rk shake` compares the controls with the view,** and not with what they should do, which only the app's own checks know. It is about the shell, since the app's logic can't panic. File panels stay closed in it: they run in another process, and take a second each.
- **Memory is measured over the app's own checks,** done again and again from nothing, so that what grows isn't the app's data. A check has to give AppKit's objects back after each event, as AppKit's own loop does, or every view that goes stays in memory. The shell now does so after each event of an app too, since a timer's ticks come outside of AppKit's.
- **A run locks its data** with `flock`, which ends with the process however it ends. A disk that can't lock doesn't keep an app from running.
- **Earlier data is kept by day,** and not by start, so that an app that is opened ten times with a bad version doesn't lose the good text.
- **A name for VoiceOver is part of a view's node,** so an app says it where it says the rest.

### A picture that can be clicked, and docs for agents. Done, 2026-12-29

- **`picture_button` is a kind of its own,** and not a flag of `picture`, since AppKit has a button for one and an image view for the other. AppKit dims a picture that can't be clicked. Ours doesn't: what that looks like is up to the app, and snow shouldn't be grey.
- **An app's own pictures are read once.** Those that the user chose aren't kept, as photos are large.
- **The reference is checked, not made.** `scripts/docs.py` fails if it leaves out a view, an event or a step, or if one of their fields is missing. What it says about them is still written by hand.
- **`rk` carries the docs,** so an agent in an app's folder can read them without the repository, and they are always those of its version.

**Check:** `vale` passes its steps, is proved, and agrees in its two builds. A copy whose barn has no limit is refused. No agent other than the one that wrote it has tried `AGENTS.md` yet.

## Licence and name

- **The licence** is Apache 2.0, as Rattle's is. The film and its music are left out of it (`NOTICE`). No code of Rattle's or Ferrokit's is copied here.
- **The name.** "Rattle" is Anthropic's, and the licence of Rattle gives no right to it. We could be asked for another.
