# Reference

Everything an app can use, on one page. `rk reference` prints it. [The guide](GUIDE.md) builds one app step by step, and [`examples/`](../examples) has eleven more to copy from. `rk example` lists them, and `rk example todo` prints one.

## An app

```rattle
use rattleview::{App, Event, Step, View, Window, button, column, field, row, text};
```

Import everything on this page from `rattleview` by name. `src/lib.rt` starts with `#![total(derives)]` and contains `pub type Main = MyApp;`. Your app's type derives `Drop`.

| `impl App for MyApp` | | If you leave it out |
|---|---|---|
| `fn window() -> Window` | `Window { title, width, height }`: a `String`, and the initial size in points | required |
| `fn new() -> Self` | the app in its starting state | required |
| `fn update(&mut self, event: Event)` | handles an event. The only place the app changes | required |
| `fn view(&self) -> View` | what the first window shows | required |
| `fn windows(&self) -> Vec<Extra>` | any other windows that should be open | none |
| `fn cell(&self, table: u32, row: usize, column: usize) -> String` | the text for a table cell. It may be called for a row that was just removed | empty |
| `fn mark(&self, table: u32, row: usize, column: usize) -> Mark` | what that cell shows before its text: a checkbox, a symbol or a picture. See [the views](#views) | `Mark::None` |
| `fn menus(&self) -> Vec<Menu>` | the app's own menus, in addition to the standard ones | none |
| `fn status(&self) -> Option<Status>` | its item at the right of the menu bar: see [Menus](#menus-the-menu-bar-and-windows) | nothing |
| `fn dialog(&self) -> Option<Dialog>` | the dialog to show, until this returns `None` | none |
| `fn fetches(&self) -> Vec<Fetch>` | the requests the app is waiting on: see [The network](#the-network) | no requests |
| `fn toolbar(&self, window: Option<u32>) -> Vec<Tool>` | the buttons in a window's toolbar, beside its title. `None` is the first window | no toolbar |
| `fn drops(&self, window: Option<u32>) -> Drops` | what can be dropped on a window. `None` is the first one | `Drops::Nothing` |
| `fn copies(&self, id: u32, item: u32) -> Option<String>` | the text that a click on this button or menu item copies to the clipboard | nothing is copied |
| `fn opens(&self, id: u32, item: u32) -> Option<String>` | the address that a click on it opens in the browser. It has to start with `https://`, `http://` or `mailto:` | nothing opens |
| `fn undoes(&self) -> Option<String>` | what Edit > Undo takes back now, such as `"Delete"`, shown as "Undo Delete". `None` disables it | nothing to undo |
| `fn redoes(&self) -> Option<String>` | the same for Edit > Redo | nothing to redo |
| `fn timer(&self) -> Option<u32>` | milliseconds between ticks | no timer |
| `fn sound(&self) -> Option<Sound>` | a sound to play: `Sound::Alert` for the user's alert sound, or `sound("Glass")` for one of the Mac's. It plays once, when this first returns it | no sound |
| `fn save(&self) -> Option<String>` | the text to keep for the next run | nothing is saved |
| `fn checks() -> Vec<Step>` | the steps `rk check` runs | `rk check` fails |

Write `#[total]` above each of these, and above every other function.

## Views

Text arguments are `&str` unless marked `String`.

| | Shows | Its events |
|---|---|---|
| `text(String)` | a line of text | |
| `styled(String, Font, Color)` | a line of text in that font and color | |
| `symbol(name, words, Font, Color)` | one of Apple's SF Symbols, such as `"star.fill"` | |
| `picture(name, words, width, height)` | a file in `pictures/`, or one the user chose | |
| `picture_button(id, name, words, width, height, enabled)` | the same, but clickable | `Click` |
| `button(id, title, enabled)` | a button | `Click` |
| `toggle(id, title, on)` | a checkbox | `Toggle` |
| `slider(id, value, least, most)` | a slider over whole numbers, all `u32` | `Slide` |
| `date_picker(id, day)` | a date the user can change. `day` is a `u32` counting days from January 1, 1970, like `Time::day` | `PickDay` |
| `spinner()` | a small wheel that turns for as long as it's shown, for waits of unknown length | |
| `progress(done, of)` | a bar filled as far as `done` is of `of`, both `u32`. More than `of` fills it, and an `of` of 0 leaves it empty | |
| `popup(id, titles, chosen)` | a pop-up menu. `titles` is a `Vec<String>`, and `chosen` is a `usize` starting at 0 | `Choose` |
| `tabs(id, titles, chosen)` | a row of tabs. Your `view` decides what goes below them | `Choose` |
| `drawing(id, words, width, height, shapes)` | [custom graphics](#drawing) at exactly this size | `Press`, `Drag`, `Release`, `Key` |
| `field(id, text, hint)` | one line to type in | `Edit`, `Submit` |
| `search_field(id, text, hint)` | a field that looks like the Mac's search fields, with a button that clears it. Escape clears it too, and only reaches an `.on_escape()` button once it's empty | `Edit`, `Submit` |
| `editor(id, text)` | many lines to type in | `Edit` |
| `table(id, titles, rows, version)` | rows that get their text from `cell`, and what is before the text from `mark`. `titles` is a `Vec<String>` | `Select`, or `SelectRows` with `.several()`, `OpenRow`, `Mark` for a checkbox, and `EditCell` with `.editable` |
| `movable_table(id, titles, rows, version)` | the same, with rows the user can drag | `Select`, `OpenRow`, `MoveRow`, `Mark`, `EditCell` |
| `outline(id, lines)` | lines that expand and collapse, made with `line(number, level, title)` | `Pick` |
| `grip(id)` | a handle for dragging a row of views | `Move` |
| `row(views)`, `column(views)` | a `Vec<View>`, side by side or stacked | |
| `split(id, at, first, second)`, `split_down(id, at, first, second)` | two views with a divider the user can drag: side by side, or `first` above `second`. `first` is `at` points wide, or high | `Divide` |
| `scroll(id, view)` | a view that can be taller than the space available | |
| `space()` | empty space that fills the room available | |

Four methods work on views. `.of(item)` says which of several it is, using a `u32` above 0, and applies to everything inside the view too. `.called("Delete Milk")` sets its VoiceOver name. `.tip("Drag to move")` sets the words that appear when the mouse rests on it, which a `row`, a `column` and a `space` can't show. `.context_menu(items)` takes a `Vec` of [`item`s](#menus-the-menu-bar-and-windows) to offer on a right click. Choosing one sends `Click` with the item's `id` and the view's own `item`. It has no effect on a `row`, `column`, `scroll`, `split`, `field`, `editor` or `popup`.

In a table or an outline, a right click first selects the row under the mouse, so the menu can act on the selected one. If that row is one of several selected rows, they all stay selected. The kit adds Copy to the end of that menu, unless yours has it. Copy and ⌘C copy the selected rows, one to a line, with tabs between the columns so that they paste into a spreadsheet, or the selected line of an outline. That works without a `.context_menu` too.

Two are for buttons. `.on_return()` makes a button its window's default: Return clicks it, and the Mac draws it in the accent color. Use it once per window. `.on_escape()` has Escape click a button, as for Cancel. The view the user is in gets the key first: Return in a field still sends that field's `Submit`, in an editor it starts a new line, and in a table with exactly one row selected it sends `OpenRow`. A button that isn't enabled ignores its key. In a view's nodes the key is a `Shortcut`: `None`, `Return` or `Escape`.

Six more are for tables:

- `.sorted(column, down)` lets the user click the column titles, and draws an arrow on this column, pointing down if `down` is `true`. A click only sends `SortBy`. Your app sorts its rows and changes `version`.
- `.selected(row)` takes an `Option<usize>` and keeps that row selected. Use it for any table whose rows can change order or be filtered, and store the selected item's own number instead of its row. Without it, the table keeps the same position selected, and after a search that could be a different item.
- `.several()` lets the user select more than one row: with ⌘ or ⇧ and a click, with ⇧ and an arrow key, or with Edit > Select All. The table then sends `SelectRows` with all of them after each change, and never `Select`. Return opens a row only while exactly one is selected. A `movable_table` ignores it.
- `.selected_rows(rows)` is `.selected` for such a table. It takes a `Vec<usize>` and keeps exactly those rows selected.
- `.wide(column, points)` sets a column's width, which is 160 points otherwise. Use it for a narrow column of numbers or checkboxes, so that more columns fit. The first column takes whatever room is left, and the user can still drag any column's edge, or drag a title to reorder the columns. The kit remembers both for the next run, by the table's `id`. A width that the user set gives way when your app names a different width for that column than it did at the time.
- `.editable(column)` lets the user change the text in that column's cells. A double click on a cell starts it, and so does Return, for the first such cell of the selected row, or a click on the text of a row that is already selected. Return, Tab or a click elsewhere then sends `EditCell` with the new text, and Escape leaves the cell alone. Store the text and change `version`. The cell shows what `cell` says afterward, so an app that stores nothing, or something else, has the last word. A double click anywhere else on the row still sends `OpenRow`, but Return no longer does. If `rows` or `version` changes while the user is typing in a cell, the typing is dropped: the row under it may be a different one by then.

A table cell can show something before its text. Whenever the table asks for `cell`, it also asks for `mark`, which returns one of these:

- `Mark::None` is text alone, and the default.
- `Mark::Check { on }` is a checkbox. A click sends `Mark { id, item, row, column, on }`, where `on` is what the user wants it to be. Store that and change `version`. If your app doesn't, the box goes back to what `mark` says. A click on the box doesn't select its row, and a double click on it doesn't send `OpenRow`. For a column of boxes alone, leave the cell's text empty: VoiceOver then names each box after its column's title.
- `Mark::Symbol { name, words, color }` is an SF Symbol, as in `symbol`. `words` is what VoiceOver says for it, and can be `""` if the cell's text already says it.
- `Mark::Picture { name, words }` is a picture, as in `picture`, as high as the row and at most three times as wide.

⌘C copies a checkbox that is on as ✓ before the cell's text.

- **`Font`:** `Body`, `Large`, `Title`, `Heading`, `Small`, `Code`.
- **`Color`:** `Normal`, `Quiet`, `Faint` (for lines), `Accent`, `Paper` (a writing background), `Red`, `Orange`, `Yellow`, `Green`, `Teal`, `Blue`, `Purple`, `Pink`, `Brown`, `Gray`. These all adapt to light and dark mode. `Rgb { red, green, blue }`, with `u8` values, stays the same in both.
- **Layout:** views are 8 points apart. Fields, sliders, editors, tables, outlines and `space()` share whatever room is left. There are no other sizes to set. Use `space()` wherever you want a gap.
- **`words`** describes a picture, for VoiceOver and for `Step::Picture`. If the picture is missing, a gray placeholder shows instead.
- **`version`** is a `u64`. Change it whenever a table's text or marks change, or the table keeps showing the old ones.
- **`chosen`** can be past the end, which means nothing is selected.

## Drawing

`drawing(id, words, width, height, shapes)` shows a `Vec<Shape>`, with the first one at the back. Positions are whole points (`i32`) from the top left corner, and sizes are `u32`. Anything past the edge is cut off.

| | |
|---|---|
| `rectangle(x, y, width, height, Color)` | a filled rectangle |
| `rounded(x, y, width, height, round, Color)` | the same, with rounded corners |
| `oval(x, y, width, height, Color)` | a filled oval, or a circle |
| `path(points, thick, Color)` | a line through a `Vec<Point>`. A single point makes a dot |
| `area(points, Color)` | the filled area inside such a line |
| `words(text, x, y, Align, Font, Color)` | a line of text. `y` is its top, and `x` is its left edge, middle or right edge, depending on `Align::Left`, `Align::Middle` or `Align::Right` |
| `image(name, x, y, width, height)` | a picture scaled to fit, with the same names as `picture` |

`point(x, y)` makes a `Point { x, y }`.

A line of `words` is drawn as it is, however long. Three functions let an app fit text into a width, all of them plain arithmetic that can be proved:

| Function | What it gives |
|---|---|
| `measure(text, Font)` | how many points wide `words` draws the text, rounded up, as a `u32` |
| `wrap(text, Font, width)` | the text's lines as a `Vec<String>`, each at most `width` points wide. Draw each with `words` |
| `line_height(Font)` | how far below a line the next one goes, as an `i32` to add to `y`: 16 points for `Font::Body` |

- `wrap` breaks at spaces and keeps the text's own line breaks. Several spaces count as one. A word wider than a whole line continues on the next. An empty text has no lines.
- `words` never draws a text wider than `measure` says, so a line that `wrap` made fits. The Mac moves some pairs of letters closer together, so most text comes out a little narrower, by a point or two in a line.
- The widths are exact for Latin letters with any of their marks (Vietnamese included), Greek and Cyrillic letters, digits and common signs, as macOS 27 draws them. Other writing and emoji are counted cautiously: Chinese, Japanese and Korean as wide as they're high, emoji half again as wide, so their lines break a little early. A few rare signs are wider than counted.
- The number of lines is known to your code, so it can decide where a box or a page ends.

- With an `id` above 0, a drawing takes mouse and keyboard input. Clicking it or tabbing to it gives it the keyboard. With 0, it's display only.
- `Key` is `Up`, `Down`, `Left`, `Right`, `Return`, `Escape`, `Delete`, or `Text { text }` with what was typed. Tab moves to the next control, and ⌘ shortcuts go to the menus.
- VoiceOver treats a drawing as one picture named by `words`. Put what matters in that text, and make sure the keyboard can do everything the mouse can.
- To animate, use `timer` and move things in `update`.
- `examples/sketch` supports drawing with the mouse and keyboard, and `examples/water` has a chart.

### Pages

To print, or to save a PDF, an app draws pages with the same shapes. `letter(pages)` and `a4(pages)` make a `Paper` from a `Vec<Vec<Shape>>`, one `Vec<Shape>` for each page, and `paper(width, height, pages)` makes one of any size.

- Places are in points from a page's top left corner, 72 to an inch. US Letter is 612 by 792, and A4 is 595 by 842.
- Nothing is added: no margins, no page numbers. Draw what you want on each page, and keep about 36 points from the edges, as most printers can't reach them.
- Paper is white, so colors are the light-mode ones whatever the screen shows. `Color::Normal` is black.
- A line of `words` isn't wrapped or cut off. Break a text that could be too long for its column with `wrap`, and count its lines to know where the page is full.
- Text in a PDF stays text: it can be selected and searched.
- Hand the `Paper` to `Dialog::Pdf` or `Dialog::Print`. `examples/books` prints its list, forty lines to a page, and a long title takes as many lines as it needs.

## Events

`id` and `item` are the ones you gave the view, and `item` is 0 if you didn't use `of`. End the `match` with `_ => {}`.

| | |
|---|---|
| `Click { id, item }` | a button, picture button or menu item was clicked |
| `Toggle { id, item, on }` | a checkbox was clicked |
| `Slide { id, item, value }` | a slider's value (`u32`), sent each time it changes |
| `PickDay { id, item, day }` | the user chose another day in a `date_picker` |
| `Divide { id, item, at }` | the user is dragging a `split`'s divider and wants the first part `at` points wide, or high. Sent at each step of the drag. Store it and pass it back to `split` |
| `Choose { id, item, choice }` | the choice in a pop-up menu or tabs: a `usize` starting at 0 |
| `Press { id, item, x, y }` | the mouse was pressed at this point in a drawing (`i32`) |
| `Drag { id, item, x, y }` | it moved while pressed, possibly outside the drawing |
| `Release { id, item, x, y }` | it was released |
| `Key { id, item, key }` | a key was pressed while the drawing had the keyboard |
| `Edit { id, item, text }` | the full text of a field or editor after each change. If you don't store it, the control goes back to the old text |
| `Submit { id, item }` | Return was pressed in a field |
| `Select { id, item, row }` | a table's selected row: `Option<usize>` |
| `SelectRows { id, item, rows }` | all the selected rows of a table with `.several()`, as a `Vec<usize>` from the first to the last. It's empty when none is selected |
| `Pick { id, item, line }` | an outline's selected line: `Option<u32>` |
| `Move { id, item, to }` | a `grip` was dragged past another: the row of `item` takes the place of that of `to`. Sent during the drag |
| `MoveRow { id, item, row, to }` | a table row was dragged: remove it from `row` and insert it at `to`. A `Select` for it follows, unless the table uses `.selected` |
| `OpenRow { id, item, row }` | a table row was double-clicked, or Return was pressed with it selected. In a table with an `.editable` column, Return and a double click on such a cell are for the text instead |
| `SortBy { id, item, column }` | a column title was clicked in a table that uses `.sorted`. It can be the column it's already sorted by |
| `Mark { id, item, row, column, on }` | the checkbox in a table cell was clicked, and the user wants it on, or off |
| `EditCell { id, item, row, column, text }` | the user typed new text into a cell of an `.editable` column and pressed Return or Tab, or clicked elsewhere. Not sent if the text is the same as before |
| `Undo`, `Redo` | Edit > Undo or ⌘Z, and Edit > Redo or ⇧⌘Z, while `undoes` or `redoes` returns something. While the user can take back typing in a field or editor, ⌘Z does that instead, and the app gets the `Edit` |
| `Tick { ms }` | the timer fired. `ms: u64` is the time that really passed, which can be hours if the Mac was asleep |
| `Time { now }` | the current time, sent at launch, at the start of each minute, and before any other event in a new second |
| `Restored { text }` | what `save` returned last time. It could contain anything |
| `Close { window }` | the red button on one of `windows` was clicked. Leave the window out to close it |
| `Answer { id, choice }` | the answer to `Dialog::Ask`: the position of the choice, a `usize` starting at 0 |
| `Opened { id, name, text }` | the user chose or dropped a text file |
| `Saved { id, name }` | the file was written |
| `Pictured { id, name }` | the user chose or dropped a picture. Pass `name` to `picture`, and save it, because it still works the next time the app runs |
| `Fetched { id, status, text }` | a server's answer. `status` is a `u32`, and 200 means success |
| `Canceled { id }` | the user closed the panel without choosing a file, or the print dialog without printing |
| `Printed { id }` | the pages of `Dialog::Print` went to the printer |
| `Failed { id, message }` | the file couldn't be read or written, or the server couldn't be reached. You can show `message` as is |

## Dialogs and files

`dialog` returns one of these for as long as it should be on screen. Set a field in your app to show it, and clear that field when the answer arrives.

- `Dialog::Ask { id, title, message, choices }`: `choices` is a `Vec<String>`, and Return picks the first one.
- `Dialog::Open { id }`: opens a text file, which arrives as `Opened`.
- `Dialog::Picture { id }`: chooses a picture, which arrives as `Pictured`.
- `Dialog::Save { id, name, text }`: writes `text` where the user chooses, then sends `Saved`. `name` is the suggested file name.
- `Dialog::Pdf { id, name, paper }`: writes [pages](#pages) as a PDF where the user chooses, then sends `Saved`.
- `Dialog::Print { id, paper }`: shows the Mac's print dialog for those pages, then sends `Printed` or `Canceled`.

For files dropped on a window, `drops` returns `Drops::Nothing`, `Drops::Text { id }` or `Drops::Picture { id }`.

## The network

`fetches` returns a `Vec<Fetch>` with the requests the app is waiting on. Each one is sent once, when it first appears in the list, and the answer arrives as `Fetched` or `Failed`. Leave it out after that, or sooner to cancel it. To repeat a request, leave it out for one event and then add it back.

- `fetch(id, url)` makes a GET request, and `post(id, url, body)` sends text. Add `.with(name, value)` to either one for a `Header { name, value }`.
- You can also write it out as `Fetch { id, url, body, headers }`, where `body` is an `Option<String>`. The `id` can't be the same as a dialog's.
- `encoded(text)` makes any text safe to use in a URL, such as something the user typed after `name=`.
- URLs have to start with `https://`. `http://` only works for `localhost` and `127.0.0.1`. Anything else gives you `Failed`.
- Answers are text, up to 10 MB. A byte order mark before one is dropped. Cookies aren't kept.
- What you send in a header or a body only goes to that server. If the server redirects to a different one, the app receives the redirect itself, such as a 302, and nothing is sent on.
- `save` writes a plain file. If you put a key or password in it, anyone who can read the user's files can read it. Tell the user, or don't save it.

`Json::read(&text)` returns an `Option<Json>`, which is `None` if the text isn't JSON. Paths pick out values: `daily.max.0` is the first item of the list `max` inside `daily`, and `""` is the whole document. You can't reach a name that contains a period.

| | |
|---|---|
| `json.text(path) -> Option<String>` | a string, or a number, `true` or `false` as written |
| `json.whole(path) -> Option<i64>` | a number, rounded to the nearest whole one |
| `json.count(path) -> usize` | the number of items in a list or object, or 0 if it doesn't exist |
| `quoted(text) -> String` | the text as a JSON string, with quotes, for building a request body |

`examples/weather` uses all of this, and its checks cover what can go wrong.

## Menus, the menu bar and windows

- `menu(title, items)`, `item(id, title, key, enabled)`, `separator()`. `key` is the ⌘ shortcut: `"n"` for ⌘N, `"N"` for ⇧⌘N, or `""` for none.
- `tool(id, title, symbol, enabled)` makes a `Tool`, a button for a window's toolbar, and `tool_space()` makes the flexible room that pushes the buttons after it to the far end. A click sends `Click` with the button's `id`, as a menu item does, so one handler serves both. The button shows its SF Symbol, and `title` is its tooltip and VoiceOver name. With `""` for the symbol it shows the title instead. Give each button of a toolbar its own `id`. Return the buttons from `toolbar` every time, with `enabled` as it is now. Return an empty `Vec` for a window without a toolbar.
- `status(symbol, title, words, items)` makes a `Status` for the right side of the menu bar: an SF Symbol, a short title (either of these can be `""`), a VoiceOver name, and a menu of `item`s that send `Click`. The kit adds Open and Quit. The app then lives in the menu bar: it isn't in the Dock, it starts without a window, and closing its window doesn't quit it. To show it in the Dock too, use `Status { symbol, title, words, items, dock: true }`.
- `extra(id, title, width, height, view)` makes a window for `windows`. No two windows can have a control with the same `id` and `item`.

## Time

`Time { day, hour, minute, second }`, where `day` is a day count, so tomorrow is `day + 1`. All are `u32`.

- `date(day) -> Date { year, month, day, weekday }`: `month` starts at 1, and `weekday` 0 is Monday.
- `day_of(year, month, day) -> Option<u32>`: `None` if there's no such day.
- `iso(day)`: formats a day like `2026-01-01`. `month_name(month)` and `weekday_name(weekday)`: in English.

## Checks

Each `Step` either does something or checks what's on screen. `rk check` runs them all and counts the failures.

| Actions | |
|---|---|
| `Click { id, item }` | clicks a button, picture button or checkbox, which has to be enabled |
| `Choose { title }` | chooses a menu item: from the menu a `RightClick` opened, or from the menu bar or the app's `status` menu |
| `RightClick { id, item, row }` | right-clicks a view. `row` is `Some(row)` for a table or an outline, counted from the top, and `None` for other views |
| `Slide { id, item, value }`, `PickChoice { id, item, choice }` | moves a slider; chooses from a pop-up menu or tabs |
| `Divide { id, item, at }` | drags a `split`'s divider until its first part would be `at` points |
| `PickDay { id, item, day }` | sets a `date_picker` to this day |
| `Draw { id, item, points }` | presses the mouse at the first `Point`, drags through the others, and releases |
| `Press { id, item, key }` | presses a `Key` in a drawing |
| `Focus { id, item }` | puts the caret at the end of a field or editor |
| `Type { text }`, `Return` | types text, or presses Return, at the caret. With no caret, `Return` goes to the window, for its default button |
| `Clear { id, item }` | clicks the button that clears a `search_field`, which has to hold text |
| `Escape` | presses Escape in the window that was used last |
| `Compose { texts }` | types the way an input method does |
| `SelectRow { id, item, row }`, `PickLine { id, item, line }` | selects a row in a table, or a line in an outline |
| `SelectRows { id, item, rows }` | selects exactly these rows in a table with `.several()`. An empty `Vec` selects none |
| `OpenRow { id, item, row }` | double-clicks a row in a table, beside any text that is `.editable`. A `Return` right after it goes to the table |
| `SortBy { id, item, column }` | clicks a column title |
| `Mark { id, item, row, column }` | clicks the checkbox in a table cell |
| `Tool { id }` | clicks the toolbar button with that `id`, in whichever window has it |
| `DragColumn { id, item, column, points }`, `MoveColumn { id, item, column, to }` | makes a table column that wide, or moves it to place `to` from the left, as the user does with the column's title. `column` is always your app's number for the column, wherever it is on screen |
| `EditCell { id, item, row, column }` | double-clicks a cell of an `.editable` column. Its text is then selected, so `Type` replaces it, `Return` sends it to the app, and `Escape` leaves the cell as it was |
| `Move { id, item, to }`, `MoveRow { id, item, row, to }` | drags a grip, or a table row |
| `Answer { title }` | picks an answer in the dialog on screen |
| `File { name }` | chooses this file in the open panel. Files the app saved during these checks are available, and so are its `pictures` |
| `Print` | answers `Dialog::Print` as if the user printed. Checks never show the print dialog, and nothing reaches a printer |
| `Drop { id, item, name }`, `DropWeb { id, item, name }` | drops a file on a view, or a picture from a web page, after scrolling to the view |
| `Fetched { id, status, text }`, `Unreachable { id }` | simulates a server's answer, or no answer. Checks never use the network |
| `Tick { ms }` | lets time pass. The timer doesn't run on its own in checks |
| `Time { now }` | sets the time. Checks start at 9:00 a.m. on January 1, 2026 |
| `Close { window }` | clicks the red button on one of `windows` |
| `Undo`, `Redo` | chooses Edit > Undo or Edit > Redo, which has to be enabled |
| `Reopen` | quits the app and reopens it with what it saved |
| `OpenWith { saved }` | opens the app as if it had saved this text, to test data that's old, corrupted or very large |

| Checks | |
|---|---|
| `Shows { text }`, `Hides { text }` | some label or button has exactly this text, or none does |
| `Looks { text, font, color }` | a label has this text, font and color |
| `Holds { id, item, text }` | a field's or editor's text |
| `Enabled { id, item, enabled }`, `On { id, item, on }` | whether a button is enabled, or a checkbox is on |
| `Fetches { urls }` | the app is waiting on exactly these URLs |
| `Value { id, item, value }`, `Chosen { id, item, title }` | a slider's value, or the title selected in a pop-up menu or tabs |
| `Spins { spins }`, `Progress { done, of }` | whether any window shows a `spinner`; some window has a `progress` bar given these numbers |
| `Paints { id, item, x, y, color }` | a drawing has this color at this point |
| `Pages { pages }` | the dialog on screen is a `Pdf` or `Print` whose pages, made into a real PDF, are this many and of the paper's size |
| `Prints { page, x, y, color }` | a page of that dialog, counting from 1, has this color at this point |
| `Status { title }` | the app's text in the menu bar |
| `Tools { window, titles }` | the toolbar buttons that can be clicked now, from the left, in the window with that title. A disabled button isn't listed |
| `Picture { words }` | a picture or symbol with this description is showing, and its file exists |
| `Called { id, item, words }` | the control's VoiceOver name |
| `Tip { id, item, words }` | the words from `.tip`, or `""` if the control has none |
| `Rows { id, item, rows }`, `Cell { id, item, row, column, text }` | a table's row count, or the text in one cell |
| `Wide { id, item, column, points }` | the width a table's column has on screen, to within a point |
| `Columns { id, item, order }` | the table's columns from left to right, by your app's numbers for them |
| `Marked { id, item, row, column, mark }` | what a cell shows before its text: `Mark::Check { on }` for its checkbox, a symbol or a picture with its `words` and the symbol's color, or `Mark::None` |
| `Selected { id, item, row }`, `SortedBy { id, item, column, down }` | a table's selected row, as an `Option<usize>`, or where its arrow is |
| `SelectedRows { id, item, rows }` | all of a table's selected rows, from the first to the last |
| `Divided { id, item, at }` | the width, or height, that a `split`'s first part has on screen |
| `Day { id, item, day }` | the day a `date_picker` shows |
| `Offers { titles }` | the menu that a `RightClick` opened has exactly these items enabled, including Copy |
| `Undoes { what }`, `Redoes { what }` | what Edit > Undo or Redo would act on now: `Some(name)` as `undoes` gives it, `Some("Typing")` while typing can be taken back, or `None` if it's disabled |
| `Copied { text }` | the app copied this since the last `Copied` step. Checks never touch the user's clipboard |
| `Visited { url }` | the app opened this address since the last `Visited` step. Checks don't really open it |
| `Sounded { sound }` | the sound the app played since the last `Sounded` step, as an `Option<Sound>`. Checks are silent |
| `Gone { id, item }` | the view isn't there |
| `Caret { id, item, after }` | the caret is in this control, after this many characters |
| `Asks { window }`, `Windows { titles }` | which window has a dialog on it, or which windows are open |
| `Above { id, item, other, other_item }`, `Apart { id, item, other, other_item }` | one view is above another, or the two don't overlap |

## Proofs

An invariant is a line in the struct: `ghost NAME: { FORMULA },`. A field's name stands for its value.

| | |
|---|---|
| `count ≤ 1000`, `passed < 80000` | numbers. Write the number itself, because you can't use a `const` here |
| `(1 ≤ minutes) × (minutes ≤ 180)` | both |
| `left ≤ minutes * 60000` | sums and products can't overflow here |
| `(row : ℕ) → chosen ≡ Some row → row < length entries` | if a row is chosen, it exists in the list |

| `rk prove` says | How to fix it |
|---|---|
| this could go below what its type holds | `saturating_sub`, or test first |
| this sum could be too large for its type | `saturating_add`, `checked_add`, `.min(MOST)` |
| this number may not fit the other type | test it, or use the smaller type from the start |
| `…` may run forever or panic: write `#[total]` above it | do that |
| can't prove `eq-…-ends`, or `eq` could panic here | `#![total(derives)]` at the top of `src/lib.rt` |
| this loop has to end, and nothing says why | use `for` instead of `while` |
| the invariant may not hold any more after this | limit the change, for example with `.min(1000)` |
| the invariant may not hold in this loop | fill a local variable and change `self` after the loop |

The examples use all of these, and they can be proved. On lists: `push`, `insert`, `remove` (after a test), `get`, `last`, `last_mut`, `iter`, `iter_mut`, `retain`, `position`, `clear`, `len`, `is_empty`. On text: `lines`, `split`, `split_once`, `split_whitespace`, `strip_prefix`, `trim`, `to_lowercase`, `parse`, `push_str`, `format!`. On numbers: `min`, `max`, `div_ceil`, and anything starting with `saturating_`, `wrapping_` or `checked_`.

## Files and limits

- `rk.toml` contains `name`, `identifier` and `version`, each written as `= "..."`, and nothing else.
- Saved data is in `~/Library/Application Support/IDENTIFIER/`. `rk run` uses `IDENTIFIER.dev`, and checks use neither.
- An app can't play sounds, run other programs, or read files the user didn't choose.
- About 1,000 rows of controls gets slow. Tables have no such limit.
