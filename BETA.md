# Beta

**Beta ready means:** someone who has never seen this project can take the repository, write a Mac app with it, prove it, and trust it with their own data every day. When something is wrong, they're told what to do about it.

Each line below is ticked only once a check has passed, and says which.

## Checklist

**Starting**
- [ ] A clean clone installs, and `rk new`, `run`, `check` and `bundle` work in a folder with a space in its name
- [ ] The oldest Rust that we say works does
- [ ] `rk doctor` says what is missing on this Mac, and how to get it
- [ ] Rattle is pinned to the commit that this is tested with

**When something is wrong**
- [ ] No folder, no Rust, a kit that has moved, or a Docker that hangs: each gives a message that says what to do
- [ ] A mistake in an app names its `.rt` file and line, from `rk run` and from `rk prove`

**The user's data**
- [ ] An app that is killed at any moment has its last save, whole
- [ ] Two copies of an app can't write over each other's data
- [ ] Earlier days' data is kept, so a bad version of an app can't destroy it
- [ ] A full or locked disk is told once, and not every second

**The Mac side**
- [ ] Random use of every example's real controls: they show what the app says after each step, and memory doesn't grow
- [ ] Every control can have a name for VoiceOver, and the examples give one where the text isn't enough
- [ ] Questions show on the window that the user is in
- [ ] The menus that every Mac app has are there

**Proofs**
- [ ] The kit and every example are proved, the broken copies are refused, and the two builds agree

**Trying it as a newcomer**
- [ ] An app that isn't one of the examples, written from the guide, passes `check`, `prove`, `compare`, `shake` and `bundle`
- [ ] The guide, the known limits and the list of changes are up to date
