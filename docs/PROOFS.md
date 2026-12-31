# Setting up the proofs

`rk prove` and `rk compare` need Rattle's own compiler. It only runs on x86-64 Linux, so on a Mac it runs in Docker. Everything else in the kit works without it.

```bash
rk setup                  # once: asks, gets the compiler, and tries it
rk doctor                 # should now say that the compiler is there
rk prove examples/counter
rk library                # once, when you have a quarter of an hour
```

You need [Docker Desktop](https://www.docker.com/products/docker-desktop) with Rosetta turned on (Settings, General) and 8 GB of memory (Settings, Resources). If you say yes to the download, `rk setup` gets about 100 MB, which takes about half a minute. The first proof takes about 3 minutes. After that, an app takes about half a minute, or a second or two if nothing changed.

## What `rk library` is for

Your app calls Rattle's standard library: its lists, strings and so on. A proof of your app relies on what each of those functions promises. Whether they keep those promises is a separate proof, which takes about 16 minutes and nearly all of the 8 GB. Until you've run it, `rk prove` ends with a note that it's relying on the library. The library is the same on every Mac, and we've proved it here.

`rk compare` needs `rk library` to have finished, because it runs a program that Rattle only builds once everything is proved. You can stop `rk library` and pick it up later without losing finished steps.

## Where the compiler comes from

Anthropic publishes the compiler as source only. If you haven't built it yourself, `rk setup` offers to download [an unofficial build](https://github.com/CS21B043/rattle-bench), made by someone who has no connection to us or to Anthropic. It asks first and downloads the compiler only if you say yes. Where there's no terminal to ask in, such as a script, it stops unless you pass `rk setup --download`. Here is why we offer that build and how we limit the risk:

- A second person built [an identical file](https://github.com/Decryptu/rattle-prebuilt), byte for byte, so a single builder can't have slipped something in.
- `rk setup` accepts only that file. It checks the SHA-256 and stops unless it's `f33002fb…`.
- The compiler only runs in Docker, with the network off. It can see its own Docker volume, plus your app's folder and the kit, both read-only.
- It gives the same answers as the one we built from Anthropic's source. With either one, the library, the kit and the examples are proved, and the broken copies are rejected. All 1,554 files of checked logic match, apart from the stamps that identify the build and the checksums that cover those stamps. The two compilers aren't identical files, because ours was built on an Arm Mac and theirs on x86, and each compiler carries a stamp of that.

The parts of Rattle's source that proofs read come from Anthropic's own repository, at the one commit we test with: `3237c1496bb7566637d2bacf51c67d8c984d4e56`.

## Building it yourself

Plan on a few hours, about 25 GB of disk, and Docker with 18 GB of memory and 16 GB of swap. On an 8-core M2 it took 3 h 24 min.

```bash
git init -q ~/src/rattle && cd ~/src/rattle
git fetch --depth 1 https://github.com/anthropics/rattle 3237c1496bb7566637d2bacf51c67d8c984d4e56
git checkout -q FETCH_HEAD && cd -
scripts/prove/compiler.sh ~/src/rattle           # hours; ends by itself
rk setup                                         # finds yours, and keeps it
```

`rk setup` finds your build and doesn't ask about the other one. If you've already downloaded that one, `docker volume rm rattle-build` deletes that build along with everything proved so far.

Either way, the compiler lives in a Docker volume called `rattle-build`. Be careful with `docker system prune --volumes`, which would delete it.

## Without Docker (experimental)

[Open Rattle](https://github.com/openrattleorg/rattle), a community version of Rattle, has a compiler that runs directly on Apple silicon. It's still under review there, in [pull request 998](https://github.com/openrattleorg/rattle/pull/998). If you build it yourself, `rk prove` can use it. We don't download or distribute it.

The build takes about two hours on an 8-core M2, with about 10 GB of disk and at least 16 GB of memory. You need Rust from [rustup](https://rustup.rs), which fetches the compiler version it asks for.

```bash
git init -q ~/src/open-rattle && cd ~/src/open-rattle
git fetch --depth 1 https://github.com/openrattleorg/rattle 67d85a63196b27c8b5d2e5435c4ae0926c0cd3a2
git checkout -q FETCH_HEAD
```

Then follow "Building From Scratch" in its `rattle/bootstrap/macos/README.md`. When it's done, tell `rk` where it is:

```bash
export OPEN_RATTLE=~/src/open-rattle
rk doctor                 # should say that the Mac compiler is there
rk prove examples/counter
```

The first proof takes about 3 minutes and nearly 5 GB of memory. After that, an app takes 10 to 30 seconds. Unset `OPEN_RATTLE` to go back to Docker.

Before you rely on it, you should know how it differs:

- It's a changed version of Anthropic's compiler. On our kit, ten examples and 15 broken copies it gives the same answers as the original, but that's a test of those cases only.
- Every proof relies on Open Rattle's standard library keeping its promises, and `rk prove` says so each time. That library marks three more modules as unproved than Anthropic's does: `ptr` and `sync-atomic` in `core`, and `os-linux` in `std`.
- We've only tested the commit above. With any other, `rk prove` and `rk doctor` tell you.
- `rk library` and `rk compare` still use Docker.

As in Docker, the compiler runs with the network off. It can only write to the app's `target` folder and to `~/Library/Caches/rattleview`, which takes about 1 GB. Once it has run on your Mac, `rk prove` also works inside a coding agent's sandbox.

## Working on the kit itself

`scripts/prove.sh` proves the kit and every example, and makes sure that broken copies are rejected. `scripts/agree.sh` compares the two builds of every example. `scripts/prove-mac.sh` runs the same proofs through `rk prove` with the compiler in `OPEN_RATTLE`.

You can also test the step that strips out contracts against Rattle's own programs, and check the kit's model. Build `antt` on the Mac and pass both to the gate:

```bash
(cd ~/src/rattle/antt && cargo build --release -p antt)     # fetches its own pinned nightly
scripts/gate.sh ~/src/rattle ~/src/rattle/antt/target/release/antt
```
