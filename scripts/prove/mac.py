#!/usr/bin/env python3
"""mac.py CHECKOUT SHARED APP OUT: proves the app in the folder APP right on the Mac, with the compiler that was built in
CHECKOUT, a copy of Open Rattle's repository. This is an experiment. `rk prove` starts it when OPEN_RATTLE is set, and
reads what it prints.

These are the steps of steps.sh and apps.sh, without Docker, and without the verdict: an app's proof relies on what
Rattle's library promises. SHARED keeps what every app needs, and OUT keeps what this app needs. A step is skipped while
its inputs, its command and the compiler stay the same."""
import contextlib, fcntl, hashlib, os, re, shutil, subprocess, sys, time
from pathlib import Path

CHECKOUT, SHARED, APP, OUT = (Path(it).resolve() for it in sys.argv[1:5])
REPO = Path(__file__).resolve().parents[2]
RATTLE = CHECKOUT / "build/rattle"
SOURCE = CHECKOUT / "rattle"
sys.path.insert(0, str(SOURCE / "bootstrap/macos"))
import generate_sources, prove_macos  # Open Rattle's own: which logic there is, and how to hash it.

LIBRARY = ["core", "os", "access", "heap", "global", "alloc", "std"]
DEPS = {"core": [], "os": ["core"], "access": ["core", "os"], "heap": ["core", "access", "os"], "global": ["core"],
        "alloc": ["core", "global"], "std": ["core", "access", "alloc", "global", "heap", "os"],
        "rattleview": ["core", "std"], "myapp": ["core", "std", "rattleview"], "uses": ["core", "std", "rattleview", "myapp"]}
DEPTH = {"core": 2, "os": 1, "access": 0, "heap": 4, "alloc": 6, "std": 9}
OF_APP = ("myapp", "uses")
THREADS = str(min(os.cpu_count() or 4, 8))


def folder(crate):
    if crate in LIBRARY:
        return SOURCE / "library" / crate
    return REPO / "crates/rattleview" if crate == "rattleview" else OUT / f"{crate}.crate"


def made(crate, kind):
    return (OUT if crate in OF_APP else SHARED) / f"{crate}.{kind}"


def root(crate):
    return next(file for file in (folder(crate) / "src/lib.rt", folder(crate) / "src/main.rt") if file.exists())


def below(crate):
    """Every crate under this one, each after its own dependencies."""
    found = []
    for it in DEPS[crate]:
        found += [other for other in [*below(it), it] if other not in found]
    return found


def digest(path):
    """What an input is. A step's output has a key, which says all that it was made from."""
    key = Path(f"{path}.key")
    if key.exists():
        return key.read_bytes()
    found = hashlib.sha256()
    for file in sorted(it for it in path.rglob("*") if it.is_file()) if path.is_dir() else [path]:
        found.update(f"{file}\0".encode() + hashlib.sha256(file.read_bytes()).digest())
    return found.digest()


def compiler():
    return repr([(it.stat().st_size, it.stat().st_mtime_ns) for it in (RATTLE, CHECKOUT / "build/libantt_facade.dylib")])


def remove(path):
    shutil.rmtree(path) if path.is_dir() else path.unlink(missing_ok=True)


def run(output, inputs, words):
    words, start = [str(it) for it in words], time.time()
    key = hashlib.sha256(repr([compiler(), words, [digest(it) for it in inputs]]).encode()).hexdigest()
    kept, cache = Path(f"{output}.key"), Path(f"{output}.cache")
    if output.exists() and kept.exists() and kept.read_text() == key:
        return
    # Nothing of an earlier run may be left: only this one counts.
    for it in (kept, output, cache):
        remove(it)
    if words[0] == "logic":
        output.mkdir()
    done = subprocess.run([str(RATTLE), words[0], "--output", str(output), *words[1:]], cwd=SOURCE, stdout=subprocess.PIPE, stderr=subprocess.STDOUT)
    if done.returncode:
        print(done.stdout.decode(errors="replace"))
        print(f"FAILED {output.name} after {time.time() - start:.0f} s")
        sys.exit(1)
    remove(cache)
    kept.write_text(key)
    print(f"  {output.name}: {time.time() - start:.0f} s", flush=True)


def logic():
    """Checks Rattle's logic, and gives the words that say where it is."""
    found = [(name, at) for name, at in prove_macos.collect_logic_libraries() if name != "RattleLinuxHost"]
    hashes, text = SHARED / "crate.hashes", "".join(generate_sources.hash_library(name, at) for name, at in found)
    if not hashes.exists() or hashes.read_text() != text:
        hashes.write_text(text)
    words = ["--logic-hashes", hashes] + [word for name, at in found for word in ("--logic", f"{name}={at}")]
    run(SHARED / "logic", [hashes], ["logic", "--crate-name", "logic", "--threads", THREADS, *words])
    return words


def names(crate):
    return ["--crate-name", crate] + (["--library-crates", crate] if crate in LIBRARY else [])


def interfaces(crate):
    return [word for it in DEPS[crate] for word in ("--interface", made(it, "rti"), "--codegen-interface", made(it, "rtc"))]


def files(option, crate, *places):
    """The options for the .antt files in some of the crate's folders. Each has a name that starts with the given text."""
    return [word for place, prefix in places for file in sorted((folder(crate) / place).rglob("*.antt"))
            for word in (option, f"{prefix}{file.relative_to(folder(crate) / place)}={file}")]


def common(crate, words):
    read = [it for it in below(crate) if it in LIBRARY or it in DEPS[crate]]
    options = ["--threads", THREADS, *words, "--checked-logic", SHARED / "logic", "--untracked"]
    options += ["--max-type-depth", DEPTH[crate]] if crate in DEPTH else []
    options += interfaces(crate) + [word for it in read for word in ("--contracts", made(it, "contracts"))]
    return options, [SHARED / "logic", *(made(it, "rti") for it in DEPS[crate]), *(made(it, "contracts") for it in read)]


def interface(crate):
    # A proof reads a program as x86-64 Linux does, with this compiler too.
    run(made(crate, "rti"), [folder(crate) / "src", *(made(it, "rti") for it in DEPS[crate])],
        ["interface", *names(crate), "--target", "x86_64-linux", "--codegen-output", made(crate, "rtc"), *interfaces(crate), root(crate)])


def contracts(crate, words):
    options, inputs = common(crate, words)
    specs = files("--antt", crate, ("specs", ""), ("lemmas", "Lemmas/"), ("proofs/Impls", "../proofs/Impls/"))
    impls = folder(crate) / "proofs/Impls.antt"
    specs += ["--antt", f"../proofs/Impls.antt={impls}"] if impls.exists() else []
    run(made(crate, "contracts"), [folder(crate), *inputs],
        ["contracts", "--crate-name", crate, "--library-crates", ",".join(it for it in [*below(crate), crate] if it in LIBRARY), *options, *specs, root(crate)])


def theorem(crate, words):
    options, inputs = common(crate, words)
    is_program = crate == "uses"
    if not is_program:
        options += ["--contracts", made(crate, "contracts")]
        inputs.append(made(crate, "contracts"))
    run(made(crate, "theorem"), [folder(crate), *inputs], ["theorem", *names(crate), *options, *files("--antt", crate, ("proofs", "")), root(crate)])


def typing(crate, words):
    read = [word for it in below(crate) for word in ("--contracts", made(it, "contracts"))]
    run(made(crate, "typing"), [SHARED / "logic", made(crate, "theorem"), *(made(it, "contracts") for it in below(crate))],
        ["typing", *names(crate), "--threads", THREADS, *words, "--checked-logic", SHARED / "logic", *read, made(crate, "theorem")])


def prove(crate, words):
    interface(crate)
    contracts(crate, words)
    theorem(crate, words)
    typing(crate, words)


@contextlib.contextmanager
def lock(file):
    try:
        opened = open(file, "a")
    except PermissionError:
        # In a coding agent's sandbox, what is shared can only be read, which is enough once it's all made.
        opened = open(file)
    with opened as it:
        fcntl.flock(it, fcntl.LOCK_EX)
        yield it


def prepare():
    """What every app needs: the logic, what Rattle's library promises, and the kit, which is proved here."""
    words = logic()
    for crate in LIBRARY:
        interface(crate)
    for crate in LIBRARY:
        contracts(crate, words)
    prove("rattleview", words)
    return words


def main():
    SHARED.mkdir(parents=True, exist_ok=True)
    OUT.mkdir(parents=True, exist_ok=True)
    with lock(OUT / "lock"), lock(SHARED / "lock") as shared:
        words = prepare()
        # Other apps may be proved meanwhile, but nothing shared changes.
        fcntl.flock(shared, fcntl.LOCK_SH)
        # Rattle takes a foreign function's contract on trust. Only a verdict says so, and this has none.
        for file in sorted(it for it in (APP / "src").rglob("*") if it.suffix in (".rt", ".rs")):
            for number, line in enumerate(file.read_text(errors="replace").splitlines(), 1):
                # A line that is only a `//` comment doesn't count, unless a `*/` or a `"` in it could end what it is in.
                if re.search(r"(?<![\w])extern(?![\w])", line) and not (line.lstrip().startswith("//") and "*/" not in line and '"' not in line):
                    print(f"error: `extern` brings in foreign code, and an app can't have any:\n{file}:{number}:{line}")
                    sys.exit(1)
        for crate in OF_APP:
            remove(folder(crate))
            (folder(crate) / "proofs").mkdir(parents=True)
            # The default tactic, unless the app brings its own.
            shutil.copy(REPO / "scripts/prove/main.antt", folder(crate) / "proofs/Lib.antt")
        (folder("uses") / "src").mkdir()
        shutil.copy(REPO / "scripts/prove/main.rt", folder("uses") / "src/main.rt")
        for it in ("src", "proofs", "specs", "lemmas"):
            if (APP / it).is_dir():
                shutil.copytree(APP / it, folder("myapp") / it, dirs_exist_ok=True)
        prove("myapp", words)
        # A trait can't say that its methods end, so this program, whose `main` is total, needs each app's to.
        interface("uses")
        theorem("uses", words)
    print("PROVED EARLY")


try:
    main()
except (PermissionError, FileNotFoundError) as problem:
    if not str(problem.filename).startswith(str(SHARED)):
        raise
    print(f"{problem}\nONCE OUTSIDE")
    sys.exit(1)
