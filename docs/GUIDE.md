# Writing an app

*Looking for the full API? It's on one page in [the reference](REFERENCE.md).*

This guide builds [`examples/spending`](../examples/spending), an app that tracks what you've spent against a budget. You don't need to know Rattle. It reads like Rust, and the compiler finds most proofs for you.

You need a Mac with Apple silicon and Rust 1.88 or later. `rk prove` and `rk compare` also need Docker and Rattle's compiler ([how to set them up](PROOFS.md)). Everything else works without them.

```bash
cargo install --path crates/rk
rk new spending
cd spending
rk run
```

If something doesn't work, `rk doctor` tells you what your Mac is missing.

`rk new` creates `rk.toml` (the app's name, identifier and version) and `src/lib.rt`, a small working app you can edit as you read. It also writes `AGENTS.md` and `CLAUDE.md`, which teach a coding agent how to work on the app. `rk run` builds the app and opens it, and points to the line if something is wrong.

## An app is data plus functions that always finish

```rattle
#[derive(Drop)]
pub struct Spending {
    entries: Vec<Entry>,
    what: String,
    amount: String,
    chosen: Option<usize>,
```

- `new` returns the app in its starting state.
- `update` receives an `Event`, such as a click or typed text. It's the only place the app changes.
- `view` returns what the window should show. You never touch a control yourself. The kit updates the ones on screen to match, and they keep their focus and caret.

`pub type Main = Spending;` tells `rk` which type is the app. Write `#[total]` above every function. It says the function always finishes and never panics, and `rk prove` holds you to it.

## Views

```rattle
        column(vec![
            row(vec![styled(money::write(total), Font::Title, Color::Normal), space(), styled(left, Font::Heading, color)]),
            styled(format!("of {} this month", money::write(BUDGET)), Font::Small, Color::Quiet),
            row(vec![field(WHAT, &self.what, "What for?"), field(AMOUNT, &self.amount, "0.00").called("Amount"), button(ADD, "Add", ready)]),
            movable_table(LIST, vec!["What".to_string(), "Amount".to_string()], self.entries.len(), self.version).editable(0).editable(1),
            row(vec![space(), button(DELETE, "Delete", self.chosen.is_some())]),
        ])
```

| View | Its events |
|---|---|
| `text(string)`, `styled(string, font, color)` | |
| `picture(name, words, width, height)`, `symbol(name, words, font, color)` | |
| `spinner()` for a wait, `progress(done, of)` for how far something is | |
| `button(id, title, enabled)` | `Click` |
| `picture_button(id, name, words, width, height, enabled)`, a clickable picture | `Click` |
| `toggle(id, title, on)`, a checkbox | `Toggle` |
| `field(id, text, hint)`, one line | `Edit`, and `Submit` for Return |
| `search_field(id, text, hint)`, a field to search with, which has a button that clears it | the same |
| `editor(id, text)`, many lines | `Edit` |
| `table(id, titles, rows, version)`, which gets its text from `cell` | `Select`, `OpenRow` for a double click, `Mark` for a checkbox in a cell |
| `movable_table(id, titles, rows, version)`, whose rows the user can drag | `Select`, `OpenRow`, `MoveRow`, and `EditCell` with `.editable` |
| `outline(id, lines)`, lines that expand and collapse | `Pick` |
| `grip(id)`, a handle for dragging a row | `Move` |
| `row(views)`, `column(views)`, `scroll(id, view)`, `space()` | |
| `split(id, at, first, second)`, two views with a divider to drag | `Divide` |

In a window that works like a form, mark the button that finishes it with `.on_return()` and the one that backs out with `.on_escape()`. The window for a book in `examples/books` ends like this:

```rattle
                        row(vec![button(LOOK_UP, "Look It Up", !book.title.is_empty()), space(), button(DONE, "Done", true).on_return()]),
```

Return in one of its fields is still that field's `Submit`, so `books` treats `Submit` the same as a click on Done.

Give every control its own `id`. When a control repeats, once per item in a list, also say which item it belongs to: `row(...).of(task.key)`. `examples/todo` does this.

If a control's text doesn't explain it, give it a name for VoiceOver users: `button(DELETE, "✕", true).called("Delete Milk")`. Editors, tables and fields whose hint is only an example need this most. For those who do see it, `.tip("Delete Milk")` shows the words when the mouse rests on the control.

The fonts are `Body`, `Large`, `Title`, `Heading`, `Small` and `Code`. The usual colors are `Normal`, `Quiet`, `Accent`, `Red`, `Orange` and `Green`, and they all work in light and dark mode.

A table asks for its text through `cell(table, row, column)`, so a million rows is fine. Change `version` whenever that text changes. Use a table for long lists, because about 1,000 rows of controls gets slow.

A cell can have a checkbox, a symbol or a picture before its text. The table asks `mark` for it, the same way it asks `cell`. `examples/books` has a column of checkboxes for the books that are read:

```rattle
    fn mark(&self, _table: u32, row: usize, column: usize) -> Mark {
        match (self.book_at(row), column) {
            (Some(book), READ_COLUMN) => Mark::Check { on: book.read },
            _ => Mark::None,
        }
    }
```

A click on a box sends `Event::Mark` with the row, the column and whether the user wants it on. The box only changes if the app stores that, so an app can say no. `Mark::Symbol` and `Mark::Picture` put a symbol or a small picture there instead, for a status or a cover.

Two methods help when a table can be sorted or searched. `.sorted(column, down)` makes the column titles clickable and shows the arrow, and `.selected(row)` keeps the right row selected. With `.several()` the user can select more than one row, and `.selected_rows(rows)` then does what `.selected` does. This is from `examples/books`:

```rattle
        let books = table(LIST, titles, self.shown.len(), self.version).sorted(self.column, self.down).several().selected_rows(self.rows.clone());
```

Every column starts 160 points wide, and the first one takes the room that's left. `.wide(column, points)` changes one, so that the short columns leave room for the long ones:

```rattle
        let books = books.wide(2, 70).wide(READ_COLUMN, 60);
```

The app does the sorting itself when `Event::SortBy` arrives. It also remembers the selected books by their own numbers, not their rows, so Delete never removes a different book because the order changed.

A table with `.several()` sends all its selected rows at once, and `books` turns them into its books' numbers right away:

```rattle
            Event::SelectRows { id: LIST, rows, .. } => {
                self.rows = rows;
                self.chosen = self.chosen_keys();
            }
```

Delete and the right-click menu then act on every selected book, and ⌘C copies them all, one to a line.

## Right-click menus

`.context_menu` gives a view a menu. In `examples/todo`, a right click on a row's grip offers to mark that row as done, or to delete it:

```rattle
                    grip(GRIP).called(&format!("Move {}", task.title)).tip("Drag to move").context_menu(vec![item(MARK, mark, "", true), item(DELETE, "Delete", "", true)]),
```

Choosing Delete sends the same `Event::Click` as the row's Delete button, with the row's `item`, so there's nothing else to write for it. Tables and outlines select the row under the mouse first, and always offer Copy. Don't make a right click the only way to do something, because many people never try it.

## Events

```rattle
            Event::Edit { id: AMOUNT, text, .. } => {
                // Anything else isn't taken, and the field goes back to what it had.
                if text.is_empty() || money::read(&text).is_some() {
                    self.amount = text;
                }
            }
```

A field always shows what `view` says. If the app ignores what was typed, the field goes back to what it had, which is how this one rejects anything that isn't an amount.

## Pictures

```rattle
            Some(name) => picture(name, "This day’s picture", 240, 150),
            None => picture("empty.png", "No picture yet", 240, 150),
```

Pictures that ship with the app go in its `pictures` folder, and you refer to them by file name. `rk bundle` includes them.

To let the user pick one, return `Dialog::Picture`. The app gets its own copy, and `Event::Pictured` gives you a name to pass to `picture`. That name still works the next time the app runs, so save it with the rest of your data. The kit never deletes these copies, even when the app stops using them.

`symbol` shows one of Apple's SF Symbols, such as `"star.fill"`, in the font size and color you choose. `picture_button` is a picture you can click, and `examples/vale` builds a whole field of them. A disabled one looks the same as an enabled one, so use a different picture if the difference matters.

The `words` argument describes the picture for VoiceOver and for `Step::Picture`. If a picture is missing, a gray placeholder shows instead.

## Menus, dialogs and files

`menus` returns the app's own menus, and choosing an item sends a `Click` with its `id`. The standard Mac menus are already there. `dialog` returns the dialog to show right now:

- `Dialog::Ask` offers choices, and the answer arrives as `Event::Answer`.
- `Dialog::Open` and `Dialog::Save` let the user choose a file, and send `Opened`, `Saved`, `Canceled` or `Failed`.
- `Dialog::Pdf` and `Dialog::Print` take pages that the app draws, as it draws a `drawing`, and save them as a PDF or print them. The [reference](REFERENCE.md#pages) has the details, and `rk example books` prints a list.

Apart from files dropped on a window, this is the only way an app can read or write files.

### A toolbar

`toolbar` returns the buttons that sit beside a window's title. Each is an SF Symbol with a name, and a click sends the same `Click` as a menu item with that `id`, so the toolbar needs no events of its own. `examples/books` has two:

```rattle
            None => vec![tool(PDF, "Save as PDF", "arrow.down.doc", !self.shown.is_empty()), tool(PRINT, "Print", "printer", !self.shown.is_empty())],
```

`None` is the app's first window, and the other windows are asked by their `id`. Keep everything that is in the toolbar in a menu too: the menu bar is where people look for a command and its shortcut, and the toolbar is for the few they use all the time.

### Text of any length on a page

`words` draws one line, however long the text is. `wrap(text, font, width)` breaks a text into lines that fit a width, and `line_height(font)` says how far down the next line goes. This is how `examples/books` puts a title or an author into its column:

```rattle
    for line in wrap(text, Font::Body, width).iter() {
        if drawn < most {
            page.push(words(line, x, at, Align::Left, Font::Body, Color::Normal));
        }
        drawn = drawn.saturating_add(1);
        at = at.saturating_add(line_height(Font::Body));
    }
```

`wrap` is ordinary, proved code that knows how wide the Mac's fonts are, so its answer is a plain `Vec<String>`. Your app can count the lines before it draws them, and that is how `books` decides that a book no longer fits on a page and begins the next one. `measure(text, font)` gives the width of a single line, for a box around it or a column that is as wide as its longest entry. The same three work in a `drawing` in a window.

## Copying text and opening links

An app can put text on the clipboard, or open a web page in the user's browser, when the user clicks a button or chooses a menu item. The kit asks `copies` and `opens` just before it sends the `Event::Click`, with the same `id` and `item`. This is Copy All in `examples/spending`:

```rattle
    fn copies(&self, id: u32, _item: u32) -> Option<String> {
        if id != COPY_ALL {
            return None;
        }
```

After that it returns the text. `opens` works the same way and returns an address. `examples/books` uses it to look up a book, with `encoded` for the title. An address can start with `https://`, `http://` or `mailto:`, and the kit refuses anything else. Neither can happen without a click, so an app can't change the clipboard on its own.

## Undo and redo

The Edit menu's Undo and Redo work for typing in fields and editors without any code. To let them take back what your app does, say what there is to undo, and handle the two events. `examples/todo` keeps the list as it was before each deletion:

```rattle
    fn undoes(&self) -> Option<String> {
        match self.undos.last() {
            Some(change) => Some(change.what.clone()),
            None => None,
        }
    }
```

The menu shows that name, as in "Undo Delete", and is disabled when `undoes` returns `None`. Choosing it, or pressing ⌘Z, sends `Event::Undo`:

```rattle
            Event::Undo => {
                if let Some(change) = self.undos.pop() {
                    let Change { what, tasks } = change;
                    self.redos.push(Change { what, tasks: self.tasks.clone() });
                    self.tasks = tasks;
                }
            }
```

`redoes` and `Event::Redo` are the same in the other direction. Keeping whole copies is the simplest way and is fine for a list like this one. Limit how many you keep, and clear the redo list when the user makes a new change. While the user can take back typing in the field they're in, ⌘Z does that first, as in any Mac app.

## Dragging

### Files

`drops` says what the user can drop on a window. A dropped file arrives as the same event as a chosen one, with the `id` you give here:

```rattle
    fn drops(&self, _window: Option<u32>) -> Drops {
        Drops::Picture { id: DROPPED }
    }
```

`Drops::Text` accepts text files. A `window` of `None` means the app's first window, and `Some(id)` means one from `windows`. If the user drops several files, you get one event for each. `Drops::Picture` also accepts pictures dragged from a web page or from apps such as Photos.

### Rows

Put a `grip` in each row, and use `of` to say which row it is. Here's `examples/todo`:

```rattle
            Event::Move { id: GRIP, item, to } => self.move_to(item, to),
```

The row for `item` takes the place of the row for `to`. The event arrives during the drag, each time the row passes others, so the rows move along with it. VoiceOver users get Move Up and Move Down on each grip. The rows need to be stacked vertically in the same scroll view.

### Table rows

`movable_table` is a `table` with draggable rows, as in `examples/spending`:

```rattle
            Event::MoveRow { id: LIST, row, to, .. } => self.move_to(row, to),
```

This event arrives once, when the user lets go. Remove the row, insert it again so it ends up at `to`, and change `version`. The moved row becomes the selected one, and a `Select` for it follows. VoiceOver users get Move Up and Move Down on each cell.

### A divider

`split` puts two views side by side with a divider between them, and `split_down` puts the first above the second. Your app says how wide the first one is, and the user's drag only asks for a new width. This is how `examples/notes` shows its outline beside the note:

```rattle
        split(SIDE, self.side, outline(NOTES, lines).called("Notes").context_menu(choices), body)
```

```rattle
            Event::Divide { id: SIDE, at, .. } => self.side = at,
```

You don't have to check `at`. Whatever it is, the kit gives both sides the room their views need, so the divider stops at the edge of what fits. `notes` also writes the width into what it saves, so the window looks the same the next time. VoiceOver users get Move Left and Move Right on the divider.

## Editing a table in place

`.editable(column)` lets the user change the text in a column's cells, as they rename a file in the Finder: with a double click on the cell, or with Return for the selected row. `examples/spending` allows it for both of its columns:

```rattle
            movable_table(LIST, vec!["What".to_string(), "Amount".to_string()], self.entries.len(), self.version).editable(0).editable(1),
```

Nothing reaches the app while the user types. When they press Return or Tab, or click elsewhere, one event arrives with the new text. Escape sends none.

```rattle
            Event::EditCell { id: LIST, row, column, text, .. } => self.change(row, column, &text),
```

The cell then shows whatever `cell` returns, so the app decides what the text becomes. Spending trims a name and ignores an empty one, and it takes an amount only if it reads as one:

```rattle
                if column == 0 && !what.is_empty() {
                    entry.what = what.clone();
                    changed = true;
                }
```

An amount of "a lot" changes nothing, and the cell goes back to what it showed. Change `version` when you store the text, as for any other change to the rows.

## Timers

`timer` returns how many milliseconds should pass between one `Event::Tick` and the next, or `None` for no timer. `examples/countdown` only ticks while it's running:

```rattle
    fn timer(&self) -> Option<u32> {
        if self.running { Some(100) } else { None }
    }
```

Count with the `ms` in each tick rather than the number of ticks. It's the time that really passed, including any time the Mac was asleep:

```rattle
                    self.left = self.left.saturating_sub(ms);
```

An app has one timer. If you need several, count them all from the same ticks. When the app stops its timer, the time since the last tick is lost, so tick more often if a pause has to be exact.

If a dialog appears while the user is in another app, the kit plays the alert sound and bounces the Dock icon.

For a sound of your own, write `sound`. `countdown` rings when the time is up:

```rattle
    fn sound(&self) -> Option<Sound> {
        if self.over { Some(sound("Glass")) } else { None }
    }
```

The sound plays once, when `sound` first returns it, however long it keeps returning it. It plays again after `sound` has returned `None` or a different sound in between. The Mac's sounds are Basso, Blow, Bottle, Frog, Funk, Glass, Hero, Morse, Ping, Pop, Purr, Sosumi, Submarine and Tink, and `Sound::Alert` is whichever one the user chose for alerts.

Time stands still in checks. `Step::Tick { ms }` moves it forward.

## Dates and times

`Event::Time` gives the user's local time. It arrives when the app starts, at the start of each minute, and before any other event that happens in a new second. Store it, and use the stored value in `view`. This is how `examples/diary` turns to a new page at midnight:

```rattle
            Event::Time { now } => self.now = now,
```

`now.day` is a day count, so tomorrow is `now.day + 1`. `date(day)` converts it to a year, month, day and weekday, `day_of(year, month, day)` goes the other way, and `iso(day)` formats it like 2026-01-01.

To let the user choose a day, show a `date_picker` with a day count. `diary` has one beside its buttons:

```rattle
            Event::PickDay { id: GO_TO, day, .. } => self.turn_to(day),
```

`turn_to` goes to today for any later day, and the picker then shows today too, because it always shows what the app says.

In checks, it's 9:00 a.m. on January 1, 2026 until `Step::Time` says otherwise.

## More windows

`windows` returns every window that should be open besides the first. Leave one out and it closes. `examples/notes` opens a note in its own window:

```rattle
                windows.push(extra(note.line, &title(note), 320, 240, editor(OWN_BODY, &note.body).called("Note").of(note.line)));
```

The red button sends `Event::Close`, and the window stays open until you leave it out. On the first window, the red button quits the app.

Events don't say which window they came from, so no two windows can have a control with the same `id` and `item`. Dialogs appear on the window the user is working in.

Windows remember their size and position between runs, and tables remember the widths and the order of their columns. The kit goes by the window's `id` and the table's, so always use the same one for the same content.

## Saving data

```rattle
    fn save(&self) -> Option<String> {
```

Return some text from `save`, and the kit writes it to disk a second after each change and when the app quits. The next time the app runs, that text comes back as `Event::Restored`, before anything else. Treat it with suspicion: the file could be old or edited, so skip whatever you can't read.

The file is `~/Library/Application Support/IDENTIFIER/data.txt`. `rk run` uses a separate one in `IDENTIFIER.dev`, so working on an app can't damage the data you use it for. In the same folder, `data before.txt` holds what the app found the last time it started, and `earlier` has a backup from the start of each of the last 10 days the data changed. Only one copy of an app can run at a time, so two copies can't overwrite each other.

## Checks

```rattle
            focus(AMOUNT),
            // Only an amount is taken.
            typed("4x5-0.5.09"),
            Step::Holds { id: AMOUNT, item: 0, text: "450.50".to_string() },
```

`checks` is a list of steps: things to do to the app, and what it should show afterward. `rk check` runs them in the real window, so don't type while it's going. `Step::Reopen` quits the app and starts it again with what it saved. [The reference](REFERENCE.md#checks) lists every step. Checks never touch your real data.

`rk shake` uses the app at random for a thousand steps: clicking, typing, dragging, choosing and reopening. After each step it compares every control with what `view` says, and at the end it checks whether memory grew. If something goes wrong it lists the last few steps. To replay the same run, pass the seed it prints after the number of steps, as in `rk shake . 1000 SEED`.

## Proofs

`rk prove` asks Rattle whether anything in the app could panic, overflow or run forever, for any input at all. If it can't rule that out, it shows you where:

```
src/lib.rt:20: this could go below what its type holds
    count - step
    needs: step ≤ count
```

Most of the time it has found a real mistake. Here's what helps:

- Keep `#![total(derives)]` at the top of `src/lib.rt`. Using `==` on your own types calls derived code, and that code isn't proved without this line.
- Test first: `if count < step { 0 } else { count - step }`.
- Or use operations that can't fail: `saturating_sub`, `wrapping_add`, `checked_mul(10)?`, `list.get(i)`.
- Prefer `for` to `while`. A `for` loop over a list always ends. For a `while` loop, `rk prove` prints a proof file for you to fill in with whatever gets smaller each time around.
- If the app has an invariant, change the app after a loop, not inside it. Inside a loop, the proof forgets what was true before. Let the loop fill a separate list, as `read` does in `examples/spending`, and then store that in the app.

You can also state what is always true, with an invariant:

```rattle
    /// The chosen row is one of the list's.
    ghost chosen_is_there: { (row : ℕ) → chosen ≡ Some row → row < length entries },
```

Because of this one, the code below can remove the chosen row without testing it first, even though `remove` panics if there's no such row. Rattle proves that nothing ever breaks the invariant. Leave out `self.chosen = None` and the proof fails.

```rattle
        if let Some(row) = self.chosen {
            // Can't panic: the invariant says that there is such a row.
            self.chosen = None;
            self.entries.remove(row);
```

Invariants use math notation for numbers and lists: `≤`, `≡` for equals, `×` for "and", `length entries`. A field's name stands for its value. [Rattle's own guide](https://github.com/anthropics/rattle) covers the rest.

A proof doesn't tell you that the app does what you meant, or that the Mac program is correct, since rustc compiles that. `rk compare` tests the second part. It sends 100,000 random events to Rattle's build and to the Mac's, and both have to show the same thing.

## Sharing your app

`rk bundle` makes `target/NAME.app` for your own Mac. `rk ship FOLDER PROFILE` signs it, has Apple notarize it, and makes a zip that opens on other Macs. For that you need a Developer ID certificate and a login saved with `xcrun notarytool store-credentials PROFILE`. Give your app its own `identifier` first, because its saved data is stored under that name.

## What else there is

This guide skipped three features that [the reference](REFERENCE.md) covers: drawing (see `examples/sketch`), menu bar apps (`examples/water`) and the network (`examples/weather`). Sound, automatic updates and dragging things out of an app aren't supported yet.
