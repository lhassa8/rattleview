# Reference

All that an app can use, on one page. `rk reference` prints it. [The guide](GUIDE.md) goes through one app step by step, and [`examples/`](../examples) has ten to copy from: `rk example todo` prints one, and `rk example` lists them.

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
| `fn status(&self) -> Option<Status>` | what it shows at the right of the menu bar: see [Menus](#menus-the-menu-bar-and-windows) | nothing |
| `fn dialog(&self) -> Option<Dialog>` | the question to show now, until this is `None` | none |
| `fn fetches(&self) -> Vec<Fetch>` | what to ask servers now: see [The network](#the-network) | asks nothing |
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
| `slider(id, value, least, most)` | a slider over whole numbers, each a `u32` | `Slide` |
| `popup(id, titles, chosen)` | a button that shows a list to choose from. `titles` is a `Vec<String>`, and `chosen` a `usize` from 0 | `Choose` |
| `tabs(id, titles, chosen)` | tabs, side by side. What is below them is up to your `view` | `Choose` |
| `drawing(id, words, width, height, shapes)` | [what you draw](#drawing), of just this size | `Press`, `Drag`, `Release`, `Key` |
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
- **`Color`:** `Normal`, `Quiet`, `Faint` (for lines), `Accent`, `Paper` (what one writes on), `Red`, `Orange`, `Yellow`, `Green`, `Teal`, `Blue`, `Purple`, `Pink`, `Brown`, `Gray`. Each suits light and dark mode. `Rgb { red, green, blue }`, each a `u8`, is always the same.
- **Layout:** views are 8 points apart. Fields, sliders, editors, tables, outlines and `space()` take the room that is left. There are no other sizes to set: put `space()` where you want nothing.
- **`words`** say what a picture shows, for VoiceOver and for `Step::Picture`. A picture that isn't there shows a grey sign.
- **`version`** is a `u64`. Change it whenever a table's text changes, or the table keeps the old text.
- **`chosen`** may be past the end, which shows nothing chosen.

## Drawing

`drawing(id, words, width, height, shapes)` shows a `Vec<Shape>`, the first one at the back. Places are whole points, as `i32`, from the top left corner. Sizes are `u32`. What goes past the edge isn't seen.

| | |
|---|---|
| `rectangle(x, y, width, height, Color)` | a filled rectangle |
| `rounded(x, y, width, height, round, Color)` | the same with round corners |
| `oval(x, y, width, height, Color)` | a filled oval, or a circle |
| `path(points, thick, Color)` | a line through a `Vec<Point>`. A single point is a dot |
| `area(points, Color)` | what is inside such a line, filled |
| `words(text, x, y, Align, Font, Color)` | a line of text. `y` is its top, and `x` is its `Align::Left`, `Align::Middle` or `Align::Right` |
| `image(name, x, y, width, height)` | a picture, as large as fits in there, by the same name as for `picture` |

`point(x, y)` makes a `Point { x, y }`.

- **With an `id` above 0** it takes the mouse and the keys: a click in it, or Tab, gives it the keys. With 0 it's only to look at.
- **`Key`:** `Up`, `Down`, `Left`, `Right`, `Return`, `Escape`, `Delete`, or `Text { text }` with what was typed. Tab goes to the next control, and ⌘ to the menus.
- **It's one picture for VoiceOver,** with `words` for its name. So say there what matters in it, and let the keys do all that the mouse can.
- **To animate,** use `timer`, and move things in `update`.
- `examples/sketch` draws by mouse and by keys, and `examples/water` has a chart.

## Events

`id` and `item` are the ones that the view has, and `item` is 0 if it isn't `of` one. End the `match` with `_ => {}`.

| | |
|---|---|
| `Click { id, item }` | a button, a picture button, or a menu's item |
| `Toggle { id, item, on }` | a checkbox |
| `Slide { id, item, value }` | a slider's number, each time that it changes: a `u32` |
| `Choose { id, item, choice }` | a popup's or tabs' choice: a `usize` from 0 |
| `Press { id, item, x, y }` | the mouse went down in a drawing, at this place: two `i32` |
| `Drag { id, item, x, y }` | it moved while down. This can be outside the drawing |
| `Release { id, item, x, y }` | it's up again |
| `Key { id, item, key }` | a key, while the drawing has the keys |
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
| `Fetched { id, status, text }` | a server's answer. `status` is a `u32`, and 200 if all is well |
| `Canceled { id }` | the user chose no file |
| `Failed { id, message }` | the file can't be read or written, or the server can't be reached. `message` can be shown as it is |

## Questions and files

`dialog` returns one of these for as long as it should show. Set a field of the app to ask, and clear it at the answer.

- `Dialog::Ask { id, title, message, choices }`: `choices` is a `Vec<String>`, and Return takes the first.
- `Dialog::Open { id }`: a text file, which comes as `Opened`.
- `Dialog::Picture { id }`: a picture, which comes as `Pictured`.
- `Dialog::Save { id, name, text }`: writes `text` where the user says, and `Saved` comes. `name` is what the panel suggests.

What a window takes by dropping: `Drops::Nothing`, `Drops::Text { id }`, `Drops::Picture { id }`.

## The network

`fetches` returns what the app waits for now, a `Vec<Fetch>`. Each is asked once, when it first is there. Its answer comes as `Fetched`, or `Failed`. Leave it out after that, or earlier to give up. To ask the same again, leave it out for one event in between.

- `fetch(id, url)` asks for what is at an address. `post(id, url, body)` sends a text there. `.with(name, value)`, on either, adds a `Header { name, value }`.
- The same as a value: `Fetch { id, url, body, headers }`, where `body` is an `Option<String>`. Its `id` is its own among the app's questions too.
- `encoded(text)` makes any text fit to be a part of an address, such as `name=` and what the user typed.
- **Only `https://`.** `http://` works with `localhost` and `127.0.0.1`, for a server on this Mac. Anything else is `Failed`.
- **An answer is text,** of at most 10 MB. No cookies are kept.
- **A key in a header stays with its server.** If that sends the app on to another one, the app gets that answer, such as a 302, and nothing goes there.
- **`save` keeps a plain file.** If the app saves a key or a password, others who can read the user's files can read that too. Say so to the user, or don't save it.

**JSON:** `Json::read(&text)` gives an `Option<Json>`, and none if the text isn't JSON. A path says which value: `daily.max.0` is the first of the list `max` in `daily`, and `""` is all of it. A name with a point in it can't be reached.

| | |
|---|---|
| `json.text(path) -> Option<String>` | a text, or a number, `true` or `false` as it was written |
| `json.whole(path) -> Option<i64>` | a number, to the nearest whole one |
| `json.count(path) -> usize` | how many a list or an object has. 0 if there is no such |
| `quoted(text) -> String` | a text as JSON writes it, with its quotes, to build a body |

`examples/weather` does all of this, and has checks for what can go wrong.

## Menus, the menu bar and windows

- `menu(title, items)`, `item(id, title, key, enabled)`, `separator()`. `key` goes with ⌘: `"n"`, or `"N"` for ⇧⌘N, or `""`.
- `status(symbol, title, words, items)` is a `Status` for the right of the menu bar: an SF Symbol and a short text, of which one may be `""`, a name for VoiceOver, and a menu of `item`s, which come as `Click`. The kit adds Open and Quit. The app then lives there: it isn't in the Dock, starts without a window, and closing the window doesn't quit it. To have it in the Dock too, use `Status { symbol, title, words, items, dock: true }`.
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
| `Choose { title }` | a menu's item, also in the menu bar's right end |
| `Slide { id, item, value }`, `PickChoice { id, item, choice }` | a slider; a popup or tabs |
| `Draw { id, item, points }` | presses the mouse at the first `Point`, drags it over the others, and lets go |
| `Press { id, item, key }` | a `Key`, in a drawing |
| `Focus { id, item }` | puts the caret at the end of a field or editor |
| `Type { text }`, `Return` | where the caret is |
| `Compose { texts }` | types as an input method does |
| `SelectRow { id, item, row }`, `PickLine { id, item, line }` | in a table, or an outline |
| `Move { id, item, to }`, `MoveRow { id, item, row, to }` | drags a grip, or a table's row |
| `Answer { title }` | a choice of the question that shows |
| `File { name }` | chooses this file in the panel that shows. What the app saved in these checks is there, and its `pictures` |
| `Drop { id, item, name }`, `DropWeb { id, item, name }` | drops a file on a view, or a picture from a web page |
| `Fetched { id, status, text }`, `Unreachable { id }` | a server's answer, or none. Checks never use the network, so this is what the app gets |
| `Tick { ms }` | lets time pass. The timer doesn't run by itself in checks |
| `Time { now }` | it's this time now. Checks start at 9:00 on 1 January 2026 |
| `Close { window }` | the red button of one of `windows` |
| `Reopen` | quits the app and opens it again, with what it saved |
| `OpenWith { saved }` | opens it as if it had saved this text: from an older version, broken, or with thousands of items |

| Looks | |
|---|---|
| `Shows { text }`, `Hides { text }` | a label or button has exactly this text, or none has |
| `Looks { text, font, color }` | a label has this text, and looks so |
| `Holds { id, item, text }` | a field's or editor's text |
| `Enabled { id, item, enabled }`, `On { id, item, on }` | a button, a checkbox |
| `Fetches { urls }` | the app waits for answers from just these addresses |
| `Value { id, item, value }`, `Chosen { id, item, title }` | a slider's number, and the title that a popup or tabs show |
| `Paints { id, item, x, y, color }` | a drawing has this colour at this place |
| `Status { title }` | the text in the menu bar |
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
- **An app can't** make sounds, run other programs, or read files that the user didn't choose.
- **About 1,000 rows of controls get slow.** A table has no such limit.
