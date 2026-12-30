# Reference

All that an app can use, on one page. `rk reference` prints it. [The guide](GUIDE.md) goes through one app step by step, and [`examples/`](../examples) has seven to copy from.

## An app

```rattle
use rattleview::{App, Event, Step, View, Window, button, column, field, row, text};
```

Everything on this page is in `rattleview`, by its own name. `src/lib.rt` starts with `#![total(derives)]`, and says `pub type Main = MyApp;`. The type derives `Drop`.

| `impl App for MyApp` | | If you leave it out |
|---|---|---|
| `fn window() -> Window` | `Window { title, width, height }`: a `String`, and its first size in points | needed |
| `fn new() -> Self` | the app as it first starts | needed |
| `fn update(&mut self, event: Event)` | something happened. The only place that changes the app | needed |
| `fn view(&self) -> View` | what the first window shows | needed |
| `fn windows(&self) -> Vec<Extra>` | the other windows that are open now | none |
| `fn cell(&self, table: u32, row: usize, column: usize) -> String` | a table's text. It may be asked for a row that has just gone | empty |
| `fn menus(&self) -> Vec<Menu>` | the app's own menus. The usual ones are there anyway | none |
| `fn dialog(&self) -> Option<Dialog>` | the question to show now, until this is `None` | none |
| `fn drops(&self, window: Option<u32>) -> Drops` | what can be dropped on a window. `None` is the first one | `Drops::Nothing` |
| `fn timer(&self) -> Option<u32>` | milliseconds between ticks | no timer |
| `fn save(&self) -> Option<String>` | the text to keep for the next run | keeps nothing |
| `fn checks() -> Vec<Step>` | what `rk check` does, and has to see | `rk check` fails |

Write `#[total]` above each one, and above every other function.

## Views

Texts are `&str` unless it says `String`.

| | Shows | Its events |
|---|---|---|
| `text(String)` | a line of text | |
| `styled(String, Font, Color)` | a line of text that looks so | |
| `symbol(name, words, Font, Color)` | one of Apple's SF Symbols, such as `"star.fill"` | |
| `picture(name, words, width, height)` | a file in `pictures/`, or one that the user chose | |
| `picture_button(id, name, words, width, height, enabled)` | the same, and can be clicked | `Click` |
| `button(id, title, enabled)` | a button | `Click` |
| `toggle(id, title, on)` | a checkbox | `Toggle` |
| `field(id, text, hint)` | one line to type in | `Edit`, `Submit` |
| `editor(id, text)` | many lines to type in | `Edit` |
| `table(id, titles, rows, version)` | rows whose text `cell` gives. `titles` is a `Vec<String>` | `Select` |
| `movable_table(id, titles, rows, version)` | the same, and the user can drag its rows | `Select`, `MoveRow` |
| `outline(id, lines)` | lines that open and close, made with `line(number, level, title)` | `Pick` |
| `grip(id)` | a handle to drag a row of views by | `Move` |
| `row(views)`, `column(views)` | views side by side, or one below the other: a `Vec<View>` | |
| `scroll(id, view)` | a view that may be taller than there is room for | |
| `space()` | nothing, as large as there is room for | |

On any view: `.of(item)` says which of many it is, with a `u32` above 0, and also counts for what is in it. `.called("Delete Milk")` is its name for VoiceOver.

- **`Font`:** `Body`, `Large`, `Title`, `Heading`, `Small`, `Code`.
- **`Color`:** `Normal`, `Quiet`, `Accent`, `Red`, `Orange`, `Green`. Each suits light and dark mode.
- **Layout:** views are 8 points apart. Fields, editors, tables, outlines and `space()` take the room that is left. There are no other sizes to set: put `space()` where you want nothing.
- **`words`** say what a picture shows, for VoiceOver and for `Step::Picture`. A picture that isn't there shows a grey sign.
- **`version`** is a `u64`. Change it whenever a table's text changes, or the table keeps the old text.
- **No drawing of your own.** Make a board or a chart from `picture` or `picture_button`, as `examples/vale` does.

## Events

`id` and `item` are the ones that the view has, and `item` is 0 if it isn't `of` one. End the `match` with `_ => {}`.

| | |
|---|---|
| `Click { id, item }` | a button, a picture button, or a menu's item |
| `Toggle { id, item, on }` | a checkbox |
| `Edit { id, item, text }` | a field's or editor's whole text, after each change. If you don't take it, the control goes back |
| `Submit { id, item }` | Return, in a field |
| `Select { id, item, row }` | a table's selected row: `Option<usize>` |
| `Pick { id, item, line }` | an outline's selected line: `Option<u32>` |
| `Move { id, item, to }` | a `grip` was dragged past another: the row of `item` takes the place of that of `to`. It comes while the user still drags |
| `MoveRow { id, item, row, to }` | a table's row was dragged: take it out of `row`, and put it in at `to`. A `Select` for it comes next |
| `Tick { ms }` | the timer. `ms: u64` is the time that really passed, and can be hours if the Mac slept |
| `Time { now }` | what time it is: first of all at the start, and as each minute begins |
| `Restored { text }` | what `save` gave in the last run. It can hold anything |
| `Close { window }` | the red button of one of `windows`. Leave the window out to close it |
| `Answer { id, choice }` | the answer to `Dialog::Ask`: the place of the choice, a `usize` from 0 |
| `Opened { id, name, text }` | the user chose or dropped a text file |
| `Saved { id, name }` | the file is written |
| `Pictured { id, name }` | the user chose or dropped a picture. Give `name` to `picture`, and save it: it works in later runs too |
| `Canceled { id }` | the user chose no file |
| `Failed { id, message }` | the file can't be read or written |

## Questions and files

`dialog` returns one of these for as long as it should show. Set a field of the app to ask, and clear it at the answer.

- `Dialog::Ask { id, title, message, choices }`: `choices` is a `Vec<String>`, and Return takes the first.
- `Dialog::Open { id }`: a text file, which comes as `Opened`.
- `Dialog::Picture { id }`: a picture, which comes as `Pictured`.
- `Dialog::Save { id, name, text }`: writes `text` where the user says, and `Saved` comes. `name` is what the panel suggests.

What a window takes by dropping: `Drops::Nothing`, `Drops::Text { id }`, `Drops::Picture { id }`.

## Menus and windows

- `menu(title, items)`, `item(id, title, key, enabled)`, `separator()`. `key` goes with ⌘: `"n"`, or `"N"` for ⇧⌘N, or `""`.
- `extra(id, title, width, height, view)` is a window for `windows`. No two windows may have a control with the same `id` and `item`.

## Time

`Time { day, hour, minute, second }`, where `day` counts days, so tomorrow's is one more. All are `u32`.

- `date(day) -> Date { year, month, day, weekday }`: `month` from 1, and `weekday` 0 for Monday.
- `day_of(year, month, day) -> Option<u32>`: none if there is no such day.
- `iso(day)`: such as `2026-01-01`. `month_name(month)` and `weekday_name(weekday)`: in English.

## Checks

Each `Step` does something, or looks at what shows. `rk check` stops at none, and counts the failures.

| Does | |
|---|---|
| `Click { id, item }` | a button, picture button or checkbox, which has to be enabled |
| `Choose { title }` | a menu's item |
| `Focus { id, item }` | puts the caret at the end of a field or editor |
| `Type { text }`, `Return` | where the caret is |
| `Compose { texts }` | types as an input method does |
| `SelectRow { id, item, row }`, `PickLine { id, item, line }` | in a table, or an outline |
| `Move { id, item, to }`, `MoveRow { id, item, row, to }` | drags a grip, or a table's row |
| `Answer { title }` | a choice of the question that shows |
| `File { name }` | chooses this file in the panel that shows. What the app saved in these checks is there, and its `pictures` |
| `Drop { id, item, name }`, `DropWeb { id, item, name }` | drops a file on a view, or a picture from a web page |
| `Tick { ms }` | lets time pass. The timer doesn't run by itself in checks |
| `Time { now }` | it's this time now. Checks start at 9:00 on 1 January 2026 |
| `Close { window }` | the red button of one of `windows` |
| `Reopen` | quits the app and opens it again, with what it saved |

| Looks | |
|---|---|
| `Shows { text }`, `Hides { text }` | a label or button has exactly this text, or none has |
| `Looks { text, font, color }` | a label has this text, and looks so |
| `Holds { id, item, text }` | a field's or editor's text |
| `Enabled { id, item, enabled }`, `On { id, item, on }` | a button, a checkbox |
| `Picture { words }` | a picture or symbol with these words, and there is such a file |
| `Called { id, item, words }` | what VoiceOver calls it |
| `Rows { id, item, rows }`, `Cell { id, item, row, column, text }` | a table |
| `Gone { id, item }` | there is no such view |
| `Caret { id, item, after }` | the caret is there, after so many characters |
| `Asks { window }`, `Windows { titles }` | the window with a question on it, and those that are open |
| `Above { id, item, other, other_item }`, `Apart { id, item, other, other_item }` | where two views are |

## Proofs

An invariant is a line in the struct: `ghost NAME: { FORMULA },`. A field's name stands for its value.

| | |
|---|---|
| `count ≤ 1000`, `passed < 80000` | numbers. Write them out: a `const` has no name here |
| `(1 ≤ minutes) × (minutes ≤ 180)` | both |
| `left ≤ minutes * 60000` | sums and products can't overflow here |
| `(row : ℕ) → chosen ≡ Some row → row < length entries` | if a row is chosen, the list has it |

| `rk prove` says | What helps |
|---|---|
| this could go below what its type holds | `saturating_sub`, or test first |
| this sum could be too large for its type | `saturating_add`, `checked_add`, `.min(MOST)` |
| this number may not fit the other type | test it, or have the smaller type from the start |
| `…` may run forever or panic: write `#[total]` above it | that |
| can't prove `eq-…-ends`, or `eq` could panic here | `#![total(derives)]` at the top of `src/lib.rt` |
| this loop has to end, and nothing says why | `for` in place of `while` |
| the invariant may not hold any more after this | keep the change within it, such as with `.min(1000)` |
| the invariant may not hold in this loop | fill a local variable, and change `self` after the loop |

These are used in the examples, and prove: on lists `push`, `insert`, `remove` (after a test), `get`, `last`, `last_mut`, `iter`, `iter_mut`, `retain`, `position`, `clear`, `len`, `is_empty`; on text `lines`, `split`, `split_once`, `split_whitespace`, `strip_prefix`, `trim`, `to_lowercase`, `parse`, `push_str`, `format!`; on numbers `min`, `max`, `div_ceil`, and all that starts with `saturating_`, `wrapping_` or `checked_`.

## Files and limits

- **`rk.toml`** has `name`, `identifier` and `version`, each `= "..."`, and nothing else.
- **Data** is in `~/Library/Application Support/IDENTIFIER/`. `rk run` uses `IDENTIFIER.dev`, and checks use neither.
- **An app can't** use the network, draw, make sounds, run other programs, or read files that the user didn't choose.
- **About 1,000 rows of controls get slow.** A table has no such limit.
