# Writing an app

*[The reference](REFERENCE.md) has everything that an app can use, on one page.*

This builds [`examples/spending`](../examples/spending): a list of what was spent, against a budget. You need no Rattle to start. It reads like Rust, and most proofs are found for you.

You need macOS on Apple silicon and Rust 1.88 or later. `rk prove` and `rk compare` also need Docker and Rattle's compiler ([how to build it](PROOFS.md)); everything else works without them.

```bash
cargo install --path crates/rk
rk new spending
cd spending
rk run
```

If something doesn't work, `rk doctor` says what this Mac still needs. `rk new` makes `rk.toml` (the app's name, its identifier and its version) and `src/lib.rt`, a small app that works. It also writes `AGENTS.md` and `CLAUDE.md`, which tell a coding agent how to work on the app. Change it as you read on. `rk run` builds and opens it, and names the line if something is wrong.

## An app is data, and functions that always end

```rattle
#[derive(Drop)]
pub struct Spending {
    entries: Vec<Entry>,
    what: String,
    amount: String,
    chosen: Option<usize>,
```

- **`new`** gives the app as it starts.
- **`update`** gets an `Event`, such as a click or typed text, and is the only place that changes the app.
- **`view`** gives what the window has to show. You never touch a control: the kit changes those on screen to match, and they keep their focus and caret.

`pub type Main = Spending;` tells `rk` which type is the app. Write `#[total]` above every function. It says that the function always ends and never panics, and `rk prove` holds you to it.

## Views

```rattle
        column(vec![
            row(vec![styled(money::write(total), Font::Title, Color::Normal), space(), styled(left, Font::Heading, color)]),
            styled(format!("of {} this month", money::write(BUDGET)), Font::Small, Color::Quiet),
            row(vec![field(WHAT, &self.what, "What for?"), field(AMOUNT, &self.amount, "0.00").called("Amount"), button(ADD, "Add", ready)]),
            movable_table(LIST, vec!["What".to_string(), "Amount".to_string()], self.entries.len(), self.version),
            row(vec![space(), button(DELETE, "Delete", self.chosen.is_some())]),
        ])
```

| View | Its events |
|---|---|
| `text(string)`, `styled(string, font, color)` | |
| `picture(name, words, width, height)`, `symbol(name, words, font, color)` | |
| `button(id, title, enabled)` | `Click` |
| `picture_button(id, name, words, width, height, enabled)`, a picture that can be clicked | `Click` |
| `toggle(id, title, on)`, a checkbox | `Toggle` |
| `field(id, text, hint)`, one line | `Edit`, and `Submit` for Return |
| `editor(id, text)`, many lines | `Edit` |
| `table(id, titles, rows, version)`, whose text `cell` gives | `Select` |
| `movable_table(id, titles, rows, version)`, whose rows the user can drag | `Select`, `MoveRow` |
| `outline(id, lines)`, lines that open and close | `Pick` |
| `grip(id)`, to drag a row by | `Move` |
| `row(views)`, `column(views)`, `scroll(id, view)`, `space()` | |

- **Give each control an `id` of its own.** Controls that repeat, one for each item of a list, also say which item: `row(...).of(task.key)`. See `examples/todo`.
- **Say what a control is** if its own text doesn't, for those who hear the window and don't see it: `button(DELETE, "✕", true).called("Delete Milk")`. An editor, a table, and a field whose hint is only an example need it most.
- **Fonts** are `Body`, `Large`, `Title`, `Heading`, `Small` and `Code`. **Colours** are `Normal`, `Quiet`, `Accent`, `Red`, `Orange` and `Green`, and each suits light and dark mode.
- **A table asks for its text** through `cell(table, row, column)`, so a million rows are fine. Change `version` whenever that text changes. A long list belongs in a table: about 1,000 rows of controls get slow.

## Events

```rattle
            Event::Edit { id: AMOUNT, text, .. } => {
                // Anything else isn't taken, and the field goes back to what it had.
                if text.is_empty() || money::read(&text).is_some() {
                    self.amount = text;
                }
            }
```

A field shows what `view` says. So an app that doesn't take what was typed has a field that refuses it.

## Pictures

```rattle
            Some(name) => picture(name, "This day’s picture", 240, 150),
            None => picture("empty.png", "No picture yet", 240, 150),
```

- **An app's own pictures** are the files in its `pictures` folder, by name. `rk bundle` puts them in the app.
- **`Dialog::Picture` has the user choose one.** The app gets a copy, and `Event::Pictured` brings a name for `picture`. The name still works in later runs, so save it with the rest.
- **`symbol` shows one of Apple's SF Symbols,** such as `"star.fill"`, in a font's size and a colour.
- **`picture_button` is a picture that can be clicked.** `examples/vale` makes a whole field of them. It looks the same when it can't be clicked, so give it another picture if that matters.
- **`words` say what it shows,** for VoiceOver and for `Step::Picture`.

A picture that isn't there shows a grey placeholder. Copies of chosen pictures are never deleted, also when the app no longer uses them.

## Menus, questions and files

`menus` gives the app's own menus, and choosing an item is a `Click` with its `id`. The Mac's usual ones are there anyway. `dialog` gives the question to show now:

- `Dialog::Ask` has choices, and the answer is an `Event::Answer`.
- `Dialog::Open` and `Dialog::Save` have the user choose a file, and give `Opened`, `Saved`, `Canceled` or `Failed`. An app reads and writes files in no other way.

## Dragging

**Files.** `drops` says what the user can drop on a window. A dropped file comes as the same events as a chosen one, with the `id` that you give here:

```rattle
    fn drops(&self, _window: Option<u32>) -> Drops {
        Drops::Picture { id: DROPPED }
    }
```

`Drops::Text` takes text files. `None` is the app's first window, and `Some(id)` one of `windows`. Several files at once are an event each. `Drops::Picture` also takes a picture straight from a web page, or from an app such as Photos.

**Rows.** Put a `grip` in each row, and say which row it is with `of`. `examples/todo` does:

```rattle
            Event::Move { id: GRIP, item, to } => self.move_to(item, to),
```

The row of `item` takes the place of the one of `to`. It comes while the user still drags, once for each time that they pass others, so the rows move along. VoiceOver has Move Up and Move Down on each grip.

Rows are one below the other, in the same scroll.

**Rows of a table.** `movable_table` is a `table` whose rows can be dragged, as in `examples/spending`:

```rattle
            Event::MoveRow { id: LIST, row, to, .. } => self.move_to(row, to),
```

It comes once, when the user lets go. Take the row out, put it in again so that it's at `to`, and change `version`. The row that moved is then the selected one, and a `Select` for it comes next. VoiceOver has Move Up and Move Down on each cell.

## Timers

`timer` says how many milliseconds to let pass between one `Event::Tick` and the next, or `None`. `examples/countdown` ticks only while it runs:

```rattle
    fn timer(&self) -> Option<u32> {
        if self.running { Some(100) } else { None }
    }
```

**Count with the `ms` that a tick brings,** not with the number of ticks. It is the time that really passed, also while the Mac slept:

```rattle
                    self.left = self.left.saturating_sub(ms);
```

- **There is one timer.** An app that needs several counts them from its ticks.
- **The time since the last tick is lost** when the app stops its timer, so tick more often if a pause has to be exact.
- **A question that comes while the user is in another app** plays the alert sound and bounces the app in the Dock.
- **In checks, time stands still.** `Step::Tick { ms }` lets some pass at once.

## The date and the time of day

`Event::Time` says what time it is where the user is: first of all when the app starts, before any event in another second than the last one, and as each minute begins. Keep it, and show it from there. `examples/diary` turns to a new page at midnight this way:

```rattle
            Event::Time { now } => self.now = now,
```

`now.day` counts days, so tomorrow's is one more. `date(day)` gives its year, month, day and weekday, `day_of(year, month, day)` goes the other way, and `iso(day)` writes it as 2026-01-01.

In checks it is 9:00 on 1 January 2026 until `Step::Time` says otherwise.

## More windows

`windows` gives the windows that are open beside the first one. Leave one out, and it closes. `examples/notes` opens a note in its own:

```rattle
                windows.push(extra(note.line, &title(note), 320, 240, editor(OWN_BODY, &note.body).called("Note").of(note.line)));
```

- **The red button sends `Event::Close`,** and the window stays until the app leaves it out. The first window's quits the app.
- **An event doesn't say which window it is from.** So no two windows may have a control with the same `id` and `item`.
- **A question shows on the window that the user is in.**
- **Each opens where the user left it,** and as large, also in later runs. It goes by the window's `id`, so give a thing's window the same one each time.

## Keeping data

```rattle
    fn save(&self) -> Option<String> {
```

Give a text from `save`, and it's written a second after each change and when the app quits. In the next run it comes back before anything else, as `Event::Restored`. **Take care with that text:** the file may be old or changed, so leave out what you can't read.

The file is `~/Library/Application Support/IDENTIFIER/data.txt`. `rk run` has its own, in `IDENTIFIER.dev`, so work on an app can't spoil what you use it for. Beside it, `data before.txt` is what the last start found, and `earlier` has the text that each of the last 10 days with a change began with. Only one copy of an app runs at a time, so that two can't write over each other's data.

## Checks

```rattle
            focus(AMOUNT),
            // Only an amount is taken.
            typed("4x5-0.5.09"),
            Step::Holds { id: AMOUNT, item: 0, text: "450.50".to_string() },
```

`checks` says what to do to the app, and what it then has to show. `rk check` does it on the real window, so don't type meanwhile. `Step::Reopen` quits and starts again, with what was saved. [The reference](REFERENCE.md#checks) has all the steps. Checks never touch your real data.

`rk shake` then uses the app at random, a thousand steps of clicking, typing, dragging, choosing and reopening. After each it compares every control with what `view` says, and at the end it looks whether memory grew. If something is wrong, it lists the last steps, and the same number after `rk shake . 1000` does them again.

## Proofs

`rk prove` asks Rattle whether anything in the app can panic, overflow or run forever, for any input at all. If it can't tell, it says where:

```
src/lib.rt:20: this could go below what its type holds
    count - step
    needs: step ≤ count
```

Mostly it has found a real mistake. What helps:

- **Keep `#![total(derives)]` at the top of `src/lib.rt`.** `==` on a type of your own is derived code, and without this line it isn't proved.
- **Test it first:** `if count < step { 0 } else { count - step }`.
- **Or use what can't fail:** `saturating_sub`, `wrapping_add`, `checked_mul(10)?`, `list.get(i)`.
- **Use `for`, not `while`.** A `for` over a list always ends. For a `while`, `rk prove` prints a proof file to fill in, with what gets smaller each time.
- **Change an app that has an invariant after a loop, and not in it.** A proof forgets in a loop what held before. So let the loop fill a list of its own, as `read` does in `examples/spending`, and then put that in the app.
- **Or say what always holds,** with an invariant:

```rattle
    /// The chosen row is one of the list's.
    ghost chosen_is_there: { (row : ℕ) → chosen ≡ Some row → row < length entries },
```

This is why the app below can remove the chosen row with no test, though `remove` panics for a row that isn't there. Rattle proves that nothing ever breaks the invariant. Forget `self.chosen = None`, and there is no proof.

```rattle
        if let Some(row) = self.chosen {
            // Can't panic: the invariant says that there is such a row.
            self.chosen = None;
            self.entries.remove(row);
```

An invariant is about numbers and lists as mathematics has them: `≤`, `≡` for equal, `×` for and, `length entries`. A field's name stands for its value. [Rattle's guide](https://github.com/anthropics/rattle) has the rest.

**What a proof doesn't say:** that the app does what you meant, or that the Mac's program is right. rustc compiles that one, and `rk compare` tests it: the app gets 100,000 random events in Rattle's build and in the Mac's, and both have to show the same.

## Giving it to others

`rk bundle` makes `target/NAME.app` for this Mac. `rk ship FOLDER PROFILE` signs it, has Apple notarise it, and makes a zip that opens on other Macs. That needs a Developer ID certificate, and a login that `xcrun notarytool store-credentials PROFILE` keeps. Give your app an `identifier` of your own first, since its data goes by that.

## What there isn't yet

Dragging things out of an app, sound, or updates. Three things that the guide didn't need are in [the reference](REFERENCE.md): drawing, which `examples/sketch` shows, living in the menu bar, which `examples/water` does, and the network, which `examples/weather` uses.
