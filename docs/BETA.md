# Beta status

Our bar for the beta: someone who has never seen this project can clone it, write a Mac app, prove it, and trust it with their own data every day. When something goes wrong, they're told what to do about it.

This is 0.4.0, a beta. Every item checked off below passed on December 29, 2026, on an M2 running macOS 27.0.1. The kit's tests, the ten examples and their proofs passed again on December 30, after we added drawing, the menu bar, sliders, tabs, pop-up menus, the network and `rk live`, and once more on December 31 for 0.2.0. An eleventh example, `books`, came later that day, and all eleven passed again for 0.2.1, and on January 1, 2027, for 0.3.0 and for 0.4.0. The second list covers what only a person can check.

## Checklist

**Getting started**
- [x] A clean clone installs, and `rk new`, `run`, `check` and `bundle` work in a folder with a space in its name. *Tested in an empty folder.*
- [x] The oldest version of Rust we claim to support works. *`rk` and the Mac side both build with 1.88.0.*
- [x] `rk doctor` says what's missing on a Mac and how to get it. *Tested with and without Rust and Docker.*
- [x] Rattle is pinned to the commit we test with. *The scripts refuse any other, and a test keeps the docs in sync.*

**When something goes wrong**
- [x] A missing folder, missing Rust, a kit that has moved, and a Docker that hangs each produce a message that says what to do. *We caused each one on purpose. `rk` gives up on Docker after 20 seconds.*
- [x] For a mistake in an app, `rk run` and `rk prove` name the `.rt` file and line.

**User data**
- [x] If an app is killed at any moment, its last save survives intact. *A test kills one 40 times while it's writing.*
- [x] Two copies of an app can't overwrite each other's data. *The second one says so and closes.*
- [x] Data from earlier days is kept, so a bad version of an app can't destroy it. *Backups cover the last 10 days that had a change.*
- [x] A full or locked disk is reported once, not every second.

**The Mac side**
- [x] When every example's real controls are used at random, they show what the app says after each step, and memory doesn't grow. *`rk shake`, with three or four seeds each. It finds a bug we planted at step 52.*
- [x] Every control can have a VoiceOver name, and the examples provide one where the text isn't enough. *This checks the names, not what VoiceOver is like to use.*
- [x] Dialogs appear on the window the user is in. *Covered by the checks in `notes`.*
- [x] The standard Mac menus are there.

**The network**
- [x] However a server misbehaves, the app gets an answer it can show. *`gate.sh` runs an app with 24 requests against a server in the same process. They include data that isn't text, answers that are too large or that the app no longer waits for, addresses that don't exist, and a redirect to another server, which never receives the app's key.*

**Proofs**
- [x] On a Mac with nothing set up, the first proof finishes within 3 minutes. *21 seconds for `rk setup`, and 2 min 31 s for the proof.*
- [x] The compiler that `rk setup` installs proves everything from scratch, with no network, in 8 GB. *20 minutes, 18 of them for Rattle's library. [Its answers match](PROOFS.md) those from our own build.*
- [x] The kit and all eleven examples are proved, 27 broken copies are rejected, and the two builds agree on 100,000 events each.

**Trying it as a newcomer**
- [x] An app that isn't one of the examples, written by following the guide, passes `check`, `shake`, `prove`, `compare` and `bundle`. *It was a bookshelf app of about 320 lines. A coding agent wrote it, so we still don't know how the guide works for a person. It showed that loops in an app with an invariant need some advice, which the guide and `rk prove` now give.*
- [x] The reference names everything an app can use, the code in the docs matches the examples, and no links are broken. *`scripts/docs.py`.*
- [x] The guide, the known limits and the changelog are up to date.

## What needs a person

On December 29, 2026 we went through items 1 to 7 by hand, and they were fine. Items 8 and 9 are still open. The steps stay here for the next version.

They take about fifteen minutes on one Mac, plus a second Mac if you have one. `rk` means `target/release/rk`, run from the repository's folder.

**Dragging**
1. `rk run examples/spending`: add three entries, then drag one by its row to a new position. A line shows where it will land, and it lands there.
2. `rk run examples/diary`: drag a picture from a web page in Safari onto the diary. It becomes that day's picture.
3. Do the same with a photo from Photos. This can't be automated, because macOS only hands over the photo during a real drag.

**Working with the Mac**

4. In the diary, use the button to choose a picture from the real file panel.
5. `rk run examples/countdown`: start it, put the Mac to sleep for a minute, and wake it. The minute should have been counted.
6. If you have a second display, move a window there, quit, unplug the display, and open the app. The window should appear on the remaining display.
7. Turn on VoiceOver (⌘F5) in `rk run examples/todo` and move through a row. It should read the to-do's name, "done", and "Delete" with the name. Move Up and Move Down are in the grip's actions (⌃⌥⌘Space).

**On another Mac**

8. `rk bundle` says the app runs on macOS 14 or later, but we've only tried 27. Open an app on an older version. The app has to be signed for that, so ask the owner first.
9. Have someone else follow the guide and tell us where they got stuck.

**Still to decide**
- The name. It was Rattlekit until December 30, 2026, when we found other public projects using that name. "Rattle" is Anthropic's name, and its license doesn't give us any right to it, so Anthropic could ask us to change ours. We haven't checked trademarks.
- Automatic updates, which need a public place to download from.

## Known limits

- It only runs on Apple silicon. Proofs need Docker with 8 GB of memory.
- The compiler that `rk setup` offers is an unofficial build of Anthropic's source, and it asks before downloading it. [PROOFS.md](PROOFS.md) explains how we limit that risk and how to build your own.
- A proof covers the source, not the Mac binary. `rk compare` tests the two against each other.
- Rattle is a research preview. Its authors say it's unmaintained and has known holes.
- There's no sound, no automatic updates, and no dragging things out of an app.
- VoiceOver treats a drawing as one picture with one name. It can't read out the individual parts.
- Copies of chosen pictures are never deleted. The kit can't be certain that an app is done with one, and losing a picture is worse than wasting a megabyte.
- About 1,000 rows of controls gets slow. Tables have no such limit. In an editor, each keystroke takes about 1 ms per 100 KB of text.
- Only one dialog shows at a time.
- After a pause, the first reload of a table with a million rows takes 25 to 40 ms, and the next few get faster until they take about 5.5 ms. So a single click on such a table can miss a frame or two. One speed check used to mix the two and failed at random. It now measures them separately.
- Until 1.0, the kit may change in ways that require changes to your app. [CHANGELOG.md](../CHANGELOG.md) will say how.

## When something goes wrong

Send us the output of `rk doctor`, what `rk check` or `rk prove` says, and the app if you can. If a window shows the wrong thing, `rk shake` lists the steps that led to it, and running it again with the same seed repeats them.
