# Changes

## Not released yet

Found by having two coding agents build an invoicing app and a project planner, of 2,700 and 2,100 lines, from the kit's instructions alone.

- **`Json` is quick with large texts.** It looked for each value from the start, so 5,000 invoices took over a minute. Now 50,000 items take less than half a second.
- **`rk example` prints the source of the examples,** for those who don't have the repository.
- **`Step::OpenWith` opens the app with any saved text,** to check it with an older version's data, with broken data, or with thousands of items.
- **In a sandbox such as Codex's, `rk check` no longer ends when the app asks for a file.** Dragging can't be done there, and its steps say so.
- `rk check` says SLOW for a step that takes a second or more.
- `AGENTS.md` says how to go about a larger app, and that your own types need `Drop`.

## 0.1.0, 2026-12-30

The first public version. It is a beta.

- **The kit is now called RattleView.** It was Rattlekit, and other projects are called that. In an app, write `use rattleview::` for `use rattlekit::`. The command is still `rk`. An app's saved data stays, as long as its `identifier` in `rk.toml` does. Those of the examples changed, so they start with nothing saved.
- **`rk live` opens the app again each time that you save a file,** half a second later, with what it saved.
- **Coding agents in a sandbox,** such as Codex's, are told what works in it. `rk prove` no longer says there that Docker is closed.
- **The network:** an app says in `fetches` what it wants from which server, and `Json` reads the answer. `examples/weather` shows it.
- **The first proof takes 3 minutes in place of 18.** It says that it counts on Rattle's own library, which the new `rk library` proves, once. `rk compare` needs that done.
- **`rk setup` gets Rattle's compiler in about half a minute.** Before, you had to build it for hours. You still can.
- Proofs now run without a network. If you built the compiler yourself, run `rk setup` once: it finds yours, and keeps it.
- `drawing` shows what you draw, and takes the mouse and the keys. `examples/sketch` is made with it.
- `slider`, `popup` and `tabs` are new.
- An app with a `status` lives in the menu bar, as `examples/water` does.
- There are more colours, and `Rgb` for one of your own.
- The licence is Apache 2.0. The film and its music are left out of it.
- The film and the README are about the kit itself. The film's app is in `docs/film/tea`.
- The README is for people who want to try Rattle on an app: what it's for, a tour of what the proofs catch, and what there isn't yet.

## 0.1.0-beta.2, 2026-12-29

- `picture_button` is a picture that can be clicked. `examples/vale`, a small farm, is made of them.
- `rk new` also writes `AGENTS.md` and `CLAUDE.md`, for coding agents.
- `rk guide` and `rk reference` print the docs. The reference is new, and has all that an app can use.
- `rk prove` says what to do when `==` on an app's own type can't be proved: `#![total(derives)]`, which new apps have.
- `rk doctor`, `prove` and `compare` no longer say that Rattle's compiler isn't built when Docker wrongly answers that its image isn't there.

An app needs no change.

## 0.1.0-beta.1, 2026-12-29

The first beta. What it can do is in [the guide](docs/GUIDE.md), and what was checked in [BETA.md](docs/BETA.md).

New since the examples were first proved:

- `rk doctor` says what a Mac still needs, and `rk shake` uses an app at random.
- `View::called` names a control for VoiceOver, and `Step::Called` checks it.
- `movable_table` has rows that the user can drag, which is `Event::MoveRow`.
- `Drops::Picture` also takes pictures from web pages and from apps such as Photos.
- One copy of an app runs at a time, and ten earlier days of its data are kept.
- A question shows on the window that the user is in, and no longer always on the first.
- The menu bar has About, Hide Others, Show All, Zoom, Full Screen and the list of windows.

An app written before this needs no change, unless it makes a `Node` or a `Show::Table` itself.
