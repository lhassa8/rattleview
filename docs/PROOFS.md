# Setting up the proofs

`rk prove` and `rk compare` need Rattle's own compiler. It runs only on x86-64 Linux, and Anthropic gives it as source only, so you build it in Docker, once. (Others have put builds of it online. The kit hasn't been tried with one.) Everything else in the kit works without.

**What it takes:** a few hours, about 25 GB of disk while it builds, and Docker with 18 GB of memory and 16 GB of swap (Docker Desktop, Settings, Resources). It took 3 h 24 min on an 8-core M2. A first proof then takes about 12 minutes for Rattle's library. After that an app takes about half a minute in 8 GB, and a second or two if nothing changed.

```bash
git init -q ~/src/rattle && cd ~/src/rattle      # the one commit that this is tested with
git fetch --depth 1 https://github.com/anthropics/rattle 3237c1496bb7566637d2bacf51c67d8c984d4e56
git checkout -q FETCH_HEAD && cd -
scripts/prove/compiler.sh ~/src/rattle           # hours; ends by itself
rk doctor                                        # should now say that the compiler is built
rk prove examples/counter
```

The compiler is then in a Docker volume called `rattle-build`. `docker system prune --volumes` would delete it, and you'd have to build it again.

## For work on the kit itself

`scripts/prove.sh` proves the kit and every example, and makes sure that broken copies are refused. `scripts/agree.sh` compares the two builds of every example.

To also check the part that takes contracts out against Rattle's own programs, and the kit's model, build `antt` on the Mac and give both to the gate:

```bash
(cd ~/src/rattle/antt && cargo build --release -p antt)     # fetches its own pinned nightly
scripts/gate.sh ~/src/rattle ~/src/rattle/antt/target/release/antt
```
