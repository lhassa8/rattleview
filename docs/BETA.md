# Beta

**Beta ready means:** someone who has never seen this project can take the repository, write a Mac app with it, prove it, and trust it with their own data every day. When something is wrong, they're told what to do about it.

This is 0.1.0, the first public beta. Every line below is ticked by a check that passed on 2026-12-29, on an M2 with macOS 27.0.1. The checks of the kit, the ten examples and their proofs passed again on 2026-12-30, with drawing, the menu bar, sliders, tabs, pop-up menus, the network and `rk live` in it. What only a person can check is listed after that, and isn't ticked.

## Checklist

**Starting**
- [x] A clean clone installs, and `rk new`, `run`, `check` and `bundle` work in a folder with a space in its name. *Tried in an empty folder.*
- [x] The oldest Rust that we say works does. *All of `rk` and the shell builds with 1.88.0.*
- [x] `rk doctor` says what is missing on this Mac, and how to get it. *Tried with and without Rust and Docker.*
- [x] Rattle is pinned to the commit that this is tested with. *The scripts refuse another, and a test keeps the docs' the same.*

**When something is wrong**
- [x] No folder, no Rust, a kit that has moved, or a Docker that hangs: each gives a message that says what to do. *Each was made to happen. `rk` gives up on Docker after 20 seconds.*
- [x] A mistake in an app names its `.rt` file and line, from `rk run` and from `rk prove`

**The user's data**
- [x] An app that is killed at any moment has its last save, whole. *A test kills one 40 times while it writes.*
- [x] Two copies of an app can't write over each other's data. *The second says so, and closes.*
- [x] Earlier days' data is kept, so a bad version of an app can't destroy it. *The last 10 days that brought a change.*
- [x] A full or locked disk is told once, and not every second

**The Mac side**
- [x] Random use of every example's real controls: they show what the app says after each step, and memory doesn't grow. *`rk shake`, with three or four seeds each. A bug planted in the shell is found at step 52.*
- [x] Every control can have a name for VoiceOver, and the examples give one where the text isn't enough. *This checks the names, not how it is to use.*
- [x] Questions show on the window that the user is in. *In the checks of `notes`.*
- [x] The menus that every Mac app has are there

**The network**
- [x] Each way that a server can misbehave gives the app an answer that it can show. *Nineteen cases, against a server on this Mac: not text, too large, no such address, too late, and being sent on to another server, which never got the app's key.*

**Proofs**
- [x] On a Mac with nothing set up, the first proof is there after 3 minutes. *21 seconds for `rk setup`, and 2 min 31 s for the proof.*
- [x] The compiler that `rk setup` gets proves all of it from nothing, without a network, in 8 GB. *20 minutes, of which 18 are for Rattle's library. [What it says is the same](PROOFS.md) as what our own build says.*
- [x] The kit and all ten examples are proved, fifteen broken copies are refused, and the two builds agree on 100,000 events each

**Trying it as a newcomer**
- [x] An app that isn't one of the examples, written from the guide, passes `check`, `shake`, `prove`, `compare` and `bundle`. *A book shelf of about 320 lines. Claude wrote it, so it isn't yet what a person makes of the guide. It showed that a loop in an app with an invariant needs advice, which `rk prove` and the guide now give.*
- [x] The reference names all that an app can use, the code in the docs is the examples', and no link is dead. *`scripts/docs.py`.*
- [x] The guide, the known limits and the list of changes are up to date

## What needs a person

On 2026-12-29 the owner went through the first list of these (dragging, choosing a picture, sleep, a second screen, VoiceOver) and said that they're fine. The rest, from 8 on, is open. The steps stay here for the next version.

Fifteen minutes on this Mac, and one other Mac if there is one. `rk` stands for `target/release/rk`, from the repository's folder.

**Dragging**
1. `rk run examples/spending`: add three entries, and drag one to another place by its row. A line shows where it goes, and it goes there.
2. `rk run examples/diary`: drag a picture out of a page in Safari onto the diary. It becomes the day's picture.
3. The same with a photo from Photos. No check can do this one, since macOS hands the photo over only in a real drag.

**With the Mac itself**
4. In the diary, choose a picture with the button, in the real panel.
5. `rk run examples/countdown`: start it, put the Mac to sleep for a minute, and wake it. The minute has gone by.
6. With a second screen: move a window there, quit, unplug the screen, and open the app. The window is on the screen that is left.
7. VoiceOver (⌘F5) in `rk run examples/todo`: go through a row. It says the to-do's name, "done", and "Delete" with the name. Move Up and Move Down are in the grip's actions (⌃⌥⌘Space).

**On another Mac**
8. `rk bundle` says that it runs on macOS 14 or later, but only 27 was tried. Open an app on an older one. It has to be signed for that, so ask the owner first.
9. Someone else follows the guide, and says where they got stuck.

**Still to decide**
- **The name.** It's RattleView, and was Rattlekit until 2026-12-30, when it turned out that other public projects are called that. "Rattle" is Anthropic's name, and its licence gives no right to it, so Anthropic could ask for another one. Trademarks weren't checked.
- **Updates.** They need a public place to download from.

## Known limits

- **Apple silicon only.** Proofs need Docker with 8 GB of memory.
- **The compiler that `rk setup` gets is a stranger's build** of Anthropic's source. [PROOFS.md](PROOFS.md) says what we do about that, and how to build your own.
- **A proof is about the source, not the Mac binary.** `rk compare` tests the two against each other.
- **Rattle is a research preview,** whose authors say that it's unmaintained and has known holes.
- **Not there:** sound, updates, and dragging things out of an app.
- **A drawing is one picture for VoiceOver,** with one name. What is in it can't be read out one by one.
- **Copies of chosen pictures are never deleted.** The kit can't tell for certain that an app no longer uses one, and a lost picture is worse than a used megabyte.
- **About 1,000 rows of controls get slow.** A table has no such limit. In an editor, each key takes about 1 ms for each 100 KB of its text.
- **One question at a time.**
- **One speed check doesn't always pass.** Reloading a table of a million rows takes about 5.6 ms, but on the evening of 2026-12-29 one reload in a hundred took 13 ms, which misses a 120 Hz frame. The version that had passed that afternoon then did the same, so it isn't a change in the kit. The reason isn't known.
- **The kit may still change** in ways that an app has to follow, until 1.0. [CHANGELOG.md](../CHANGELOG.md) says how.

## When something goes wrong

Send what `rk doctor` prints, what `rk check` or `rk prove` says, and the app if you can. For a wrong window, `rk shake` lists the last steps before it, and the same number does them again.
