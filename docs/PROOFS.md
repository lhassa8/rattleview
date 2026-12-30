# Setting up the proofs

`rk prove` and `rk compare` need Rattle's own compiler. It runs only on x86-64 Linux, so on a Mac it runs in Docker. Everything else in the kit works without.

```bash
rk setup                  # once: gets the compiler, and tries it
rk doctor                 # should now say that the compiler is there
rk prove examples/counter
rk library                # once, when you have a quarter of an hour
```

**What it takes:** [Docker Desktop](https://www.docker.com/products/docker-desktop), with Rosetta on (Settings, General) and 8 GB of memory (Settings, Resources). `rk setup` downloads about 100 MB in about half a minute. The first proof takes about 3 minutes. After that an app takes about half a minute, and a second or two if nothing changed.

**What `rk library` is for.** Your app calls Rattle's own library, such as its lists and texts. A proof about your app reads only what each of those functions promises. That they keep it is a proof of its own, which takes about 16 minutes and nearly all of the 8 GB. Until you've run it, `rk prove` ends by saying that it counts on that. The library is the same on every Mac, and it was proved here. `rk compare` needs it done, since it runs a program that Rattle builds only when everything is proved. You can stop `rk library` and go on later: each step that is done stays done.

## Whose compiler that is

Anthropic gives the compiler as source only. `rk setup` gets [a build of it by somebody else](https://github.com/CS21B043/rattle-bench), who isn't connected to us. This is why we use it, and what we do about the risk:

- **Another person built the same file.** [Their build](https://github.com/Decryptu/rattle-prebuilt) is equal, byte for byte. So one builder alone can't have put something in it.
- **`rk setup` takes that file and no other.** It compares the SHA-256, and stops if it isn't `f33002fb…`.
- **It only runs in Docker, with the network off.** It sees a Docker volume of its own, and your app's folder and the kit, which it can't write to.
- **It gives the same answers as one that we built ourselves** from Anthropic's source. With each, the library, the kit and the examples are proved, and the broken copies refused. All 1,554 files of checked logic are the same, but for the stamps that say which build made them, and checksums over those. The two compilers themselves aren't the same file. Ours was built on an Arm Mac and theirs on x86, and a compiler has a stamp of that in it.

The parts of Rattle's source that proofs read come from Anthropic's own repository, at the one commit that this is tested with: `3237c1496bb7566637d2bacf51c67d8c984d4e56`.

## Building it yourself

This takes a few hours, about 25 GB of disk, and Docker with 18 GB of memory and 16 GB of swap. It took 3 h 24 min on an 8-core M2.

```bash
git init -q ~/src/rattle && cd ~/src/rattle
git fetch --depth 1 https://github.com/anthropics/rattle 3237c1496bb7566637d2bacf51c67d8c984d4e56
git checkout -q FETCH_HEAD && cd -
scripts/prove/compiler.sh ~/src/rattle           # hours; ends by itself
rk setup                                         # finds yours, and keeps it
```

Do this before `rk setup` has got the other one. If it has, `docker volume rm rattle-build` takes that away, with all that was proved.

Either way, the compiler is in a Docker volume called `rattle-build`. `docker system prune --volumes` would delete it.

## For work on the kit itself

`scripts/prove.sh` proves the kit and every example, and makes sure that broken copies are refused. `scripts/agree.sh` compares the two builds of every example.

To also check the part that takes contracts out against Rattle's own programs, and the kit's model, build `antt` on the Mac and give both to the gate:

```bash
(cd ~/src/rattle/antt && cargo build --release -p antt)     # fetches its own pinned nightly
scripts/gate.sh ~/src/rattle ~/src/rattle/antt/target/release/antt
```
