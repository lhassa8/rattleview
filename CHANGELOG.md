# Changelog

## 0.4.0, January 1, 2027

- Toolbars. Write `toolbar` to return a window's buttons, each made with `tool(id, title, symbol, enabled)`, and `tool_space()` for flexible room between them. A click sends `Event::Click` with the button's `id`, as a menu item does. `rk example books` has Print and Save as PDF in its toolbar. In checks, `Step::Tool` clicks a button and `Step::Tools` lists the ones that can be clicked.
- Tables remember how the user left their columns: the widths they dragged and the order they put them in are there again in the next run. Your app does nothing for it. A width that your app changes still wins over an older one of the user's. In checks, `Step::DragColumn` and `MoveColumn` do what the user does, and `Step::Columns` checks the order.
- Text that wraps in a drawing or on a page. `wrap(text, font, width)` breaks a text into lines that fit, `measure(text, font)` says how wide a line is, and `line_height(font)` how far apart lines go. They are plain arithmetic on the widths of the Mac's fonts, so your code knows how many lines a text takes and can decide where a page ends. `rk example books` prints long titles on as many lines as they need.
- Text in a table's cells that the user can change in place. Add `.editable(column)` to a table and handle the new `Event::EditCell`, which arrives with the new text when the user presses Return or Tab or clicks elsewhere. A double click on the cell starts it, or Return for the selected row, as in the Finder. `rk example spending` renames entries and changes amounts this way. In checks, `Step::EditCell` double-clicks a cell. In a table with such a column, Return no longer sends `OpenRow`. `Show::Table` has a new field for it, `editable`.

## 0.3.0, January 1, 2027

- Table cells can show more than text. Write `mark` to put a checkbox, a symbol or a picture before a cell's text: `Mark::Check { on }`, `Mark::Symbol` or `Mark::Picture`. A click on a checkbox sends the new `Event::Mark`. `rk example books` ticks off the books that are read. In checks, use `Step::Mark` and `Marked`. ⌘C copies a checked box as ✓.
- `.wide(column, points)` sets the width of a table's column, which was always 160 points. With four columns or more, the last ones used to be cut off. `Step::Wide` checks it.
- Printing and PDFs. An app draws its pages with the shapes of a `drawing`: `letter(pages)` or `a4(pages)` makes a `Paper`, `Dialog::Pdf` saves it as a PDF, and `Dialog::Print` shows the Mac's print dialog, which answers with the new `Event::Printed`. `rk example books` prints its list. In checks, use `Step::Pages`, `Prints` and `Print`.
- `search_field(id, text, hint)` is a field with the Mac's magnifying glass and a button that clears it. It sends the same events as `field`. `rk example books` searches with one. `Step::Clear` clicks its button. `Show::Field` has a new field for it, `search`.
- `.tip("Drag to move")` on any control shows those words when the mouse rests on it. `rk example vale` has tips on its picture buttons. `Step::Tip` checks one. `Node` has a new field for it, `tip`.
- A divider the user can drag: `split(id, at, first, second)` puts two views side by side, and `split_down` one above the other. Handle `Event::Divide` by storing its `at`. `rk example notes` has one between its outline and the note. In checks, use `Step::Divide` and `Divided`.
- `date_picker(id, day)` is a date the user can change, which sends `Event::PickDay`. Its `day` is the same count as `Time::day`. `rk example diary` jumps to any day with one. In checks, use `Step::PickDay` and `Day`.
- Sounds: write `sound` to return `Sound::Alert` or one of the Mac's sounds, such as `sound("Glass")`. It plays once each time the answer changes. `rk example countdown` rings when the time is up. `Step::Sounded` checks it.
- `.on_return()` makes a button its window's default button, which Return clicks, and `.on_escape()` has Escape click one. In checks, `Step::Return` reaches the default button when nothing has the caret, and `Step::Escape` is new.
- `spinner()` shows that something is going on, and `progress(done, of)` shows how far it is. `rk example weather` and `rk example countdown` use them. In checks, use `Step::Spins` and `Progress`.
- Labels are faster to change. The kit remembers how large a label is with a text, which took up to half of its share of the time for a long list.
- Tables can have several rows selected. Add `.several()` to a table, handle `Event::SelectRows`, and use `.selected_rows(rows)` where you used `.selected(row)`. Copy and ⌘C then take every selected row. `rk example books` deletes and opens several books this way. In checks, use `Step::SelectRows` and `SelectedRows`.
- `Show` has new kinds: `Split`, `Spinner`, `Progress` and `DatePicker`. `Show::Button` has a new field, `key`. `Show::Table` has two new fields, `several` and `widths`, and its `selected` is a `Vec<usize>` now. This only matters to code that reads a `View`'s nodes, which apps normally don't.
- Undo and redo for what your app does. Write `undoes` and `redoes` to say what Edit > Undo and Redo would act on, and handle `Event::Undo` and `Event::Redo`. `rk example todo` takes back deletions this way. In checks, use `Step::Undo`, `Redo`, `Undoes` and `Redoes`.
- Fixed: ⌘Z in a field or an editor changed the text on screen but didn't tell the app, so what you had taken back returned with the next event.
- Fixed in checks: `Step::Drop` and `DropWeb` failed with “the window doesn’t take it” on a view that was scrolled out of sight, and `rk shake` could stop there in an app with a long list that takes files. They scroll to the view first now.
- The Edit menu has a line between Redo and Cut, as on the rest of the Mac.
- A byte order mark before a server's answer is dropped. Some servers send one, and `Json::read` then refused the answer.
- A `Fetch` with an empty address fails with "The address is empty."
- Fixed in `rk example weather`: when a city wasn't found, the message named what was typed by then, which could be another city than the one it had asked for.

## 0.2.1, December 31, 2026

- Fixed, and worth proving your app again for: on a Mac where `rk library` hadn't run yet, `rk prove` said PROVED for an app in which a method of `App` had no `#[total]`. That method could still panic or run forever. The step that checks this did fail, but the script went on and reported success. Versions 0.1.0 and 0.2.0 have this. Proofs after `rk library`, proofs with `OPEN_RATTLE`, and the kit's own `scripts/prove.sh` weren't affected.
- Fixed: an app could declare a foreign function with `extern` and give it any contract, true or not, and its proof then relied on that contract without saying so. Rattle's full check refuses this, but the quick proof before `rk library` and the `OPEN_RATTLE` route don't run that check. `rk prove` now refuses an app that has `extern` in it.
- Fixed: the proof didn't call `status` and `fetches`, so an app could be proved though one of them had no `#[total]`. It calls every method of `App` now.
- Tables can be sorted. Add `.sorted(column, down)` to make the column titles clickable, and handle `Event::SortBy`.
- Double-clicking a table row, or pressing Return on it, sends `Event::OpenRow`.
- `.selected(row)` lets the app say which table row is selected. Use it for any table that can be sorted or searched. Otherwise the same position stays selected, and it can hold a different item.
- New checks for tables: `Step::SortBy`, `OpenRow`, `Selected` and `SortedBy`.
- Right-click menus: give a view `.context_menu(items)`. In checks, use `Step::RightClick`, `Offers` and `Choose`.
- ⌘C copies the selected row of a table or line of an outline, and a right click on one offers Copy. Your app gets this without any changes. `Step::Copied` checks it.
- Your app can copy any text and open web pages. Write `copies` or `opens` to say what a button or menu item copies or opens. `Step::Copied` and `Step::Visited` check them.
- `rk example books` is a new example that uses all of this.
- `rk shake` now also compares right-click menus, an outline's titles, VoiceOver names, fonts and colors with what the app says, and it clicks any line of an outline that shows, not only the top ones.
- Fixed: if two apps had the same name and shared a `CARGO_TARGET_DIR`, `rk` could run or check the wrong one, and say that it passed. Each app folder now has its own build there.
- The speed check for reloading a million rows failed at random. The first reloads after a pause are slower, 25 to 40 ms instead of 5.5, and the check mixed them in. It now reports them separately.
- The speed check for changing 200 labels compared two measurements taken one after the other, so its result swung between 0.6 and 1.5 ms whenever the Mac was busy with something else. The two now take turns.
- The README said that the tea timer in the video works fine until one second after it reaches 0:00. That was wrong: it started at 0:00, so it crashed a second after it opened. The copy in `docs/film/tea` now starts at 2:00, and the text is corrected.
- There's [a tutorial](https://rattleview.com/rattle-mac-app/) that builds and proves that timer.

## 0.2.0, December 31, 2026

We had two coding agents build an invoicing app and a project planner (2,700 and 2,100 lines) using only the kit's instructions. These changes fix what got in their way.

- `Json` is fast on large files. It used to search from the beginning for every value, so 5,000 invoices took over a minute. Now 50,000 items take less than half a second.
- `rk example` prints the source of the examples, so you don't need the repository to read them.
- `Step::OpenWith` opens the app with any saved text. Use it to test data from an older version, corrupted data, or thousands of items.
- `rk check` no longer quits inside a sandbox such as Codex's when the app asks for a file. Dragging still doesn't work there, and those steps now say so.
- `rk check` marks any step that takes a second or more as SLOW.
- The `AGENTS.md` that `rk new` writes now covers larger apps, and explains that your own types need `Drop`.
- Experimental: `rk prove` can run without Docker, using a copy of [Open Rattle](https://github.com/openrattleorg/rattle)'s Mac compiler that you built yourself. Set `OPEN_RATTLE` to its folder. Docker is still the default. [PROOFS.md](docs/PROOFS.md#without-docker-experimental) explains how to set it up and what such a proof relies on.
- `rk setup` now asks before it downloads the compiler, says that the build is unofficial, and points to the steps for building your own. In a script, use `rk setup --download`. Without a terminal or that flag, it stops. Thanks to lahavi for suggesting it.
- We rewrote the docs to be easier to read.

## 0.1.0, December 30, 2026

The first public version. It's a beta.

- The kit is now called RattleView. It was Rattlekit, but other projects already use that name. In your app, change `use rattlekit::` to `use rattleview::`. The command is still `rk`. Apps keep their saved data as long as the `identifier` in `rk.toml` stays the same. The examples got new identifiers, so they start out empty.
- `rk live` reopens the app half a second after you save a file, with its data intact.
- Coding agents in a sandbox, such as Codex's, are told what works there. `rk prove` no longer claims that Docker is closed when the sandbox is blocking it.
- Apps can use the network. An app lists the requests it wants in `fetches`, and `Json` reads the answers. See `examples/weather`.
- The first proof takes 3 minutes instead of 18. It tells you that it relies on Rattle's own library, which the new `rk library` command proves once. `rk compare` needs that done first.
- `rk setup` installs Rattle's compiler in about half a minute. Before, you had to spend hours building it, and you still can if you prefer.
- Proofs now run without network access. If you built the compiler yourself, run `rk setup` once so it can find your build and keep it.
- `drawing` shows custom graphics and takes mouse and keyboard input. See `examples/sketch`.
- New controls: `slider`, `popup` and `tabs`.
- An app with a `status` lives in the menu bar. See `examples/water`.
- There are more colors, plus `Rgb` for custom ones.
- The license is Apache 2.0. It doesn't cover the video or its music.
- The video and the README are now about the kit itself. The app from the video is in `docs/film/tea`.

## 0.1.0-beta.2, December 29, 2026

- `picture_button` is a clickable picture. `examples/vale`, a small farm game, is built from them.
- `rk new` also writes `AGENTS.md` and `CLAUDE.md` for coding agents.
- `rk guide` and `rk reference` print the docs. The reference is new and covers everything an app can use.
- When `==` on one of your own types can't be proved, `rk prove` tells you the fix: `#![total(derives)]`, which new apps already include.
- `rk doctor`, `rk prove` and `rk compare` no longer report that Rattle's compiler is missing when Docker wrongly says its image isn't there.

Existing apps don't need any changes.

## 0.1.0-beta.1, December 29, 2026

The first beta. [The guide](docs/GUIDE.md) shows what it can do, and [BETA.md](docs/BETA.md) lists what we tested.

New since the examples were first proved:

- `rk doctor` tells you what your Mac is missing, and `rk shake` uses an app at random.
- `View::called` names a control for VoiceOver, and `Step::Called` checks the name.
- `movable_table` has rows the user can drag, which sends `Event::MoveRow`.
- `Drops::Picture` also accepts pictures from web pages and from apps such as Photos.
- Only one copy of an app runs at a time, and backups of its data are kept for the last ten days it changed.
- Dialogs appear on the window the user is in, not always on the first one.
- The menu bar has About, Hide Others, Show All, Zoom, Full Screen and a list of windows.

Older apps don't need any changes unless they create a `Node` or a `Show::Table` directly.
