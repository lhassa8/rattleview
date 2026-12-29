# Changes

## 0.1.0-beta.1, 2026-12-29

The first beta. What it can do is in [the guide](docs/GUIDE.md), and what was checked in [BETA.md](BETA.md).

New since the examples were first proved:

- `rk doctor` says what a Mac still needs, and `rk shake` uses an app at random.
- `View::called` names a control for VoiceOver, and `Step::Called` checks it.
- `movable_table` has rows that the user can drag, which is `Event::MoveRow`.
- `Drops::Picture` also takes pictures from web pages and from apps such as Photos.
- One copy of an app runs at a time, and ten earlier days of its data are kept.
- A question shows on the window that the user is in, and no longer always on the first.
- The menu bar has About, Hide Others, Show All, Zoom, Full Screen and the list of windows.

An app written before this needs no change, unless it makes a `Node` or a `Show::Table` itself.
