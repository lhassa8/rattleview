#!/usr/bin/env python3
"""Checks the eraser against Rattle's own test programs.

    scripts/corpus.py RATTLE_CHECKOUT/rattle

Each program that has an expected output and needs only std is erased, built
by rustc for this Mac, and run in a sandbox (no network, writes only to a
temporary folder). Its output has to be Rattle's. A program that rustc
refuses is reported, and isn't wrong: the eraser is meant to refuse what it
can't carry over. A program that prints something else is a failure.

It also erases every other .rt file, which must not fail.
"""
import concurrent.futures as futures
import os
import re
import subprocess
import sys
import tempfile
from pathlib import Path

REPO = Path(__file__).resolve().parent.parent
SANDBOX = '(version 1)(allow default)(deny network*)(deny file-write*)(allow file-write* (subpath "{0}") (literal "/dev/null"))'


def programs(root):
    """(folder, root file, expected output, whether it panics, edition, crate name)"""
    for build in sorted(root.glob("tests/**/BUILD.bazel")):
        text = build.read_text()
        for rule in re.findall(r"^program_test\(.*?^\)", text, re.S | re.M):
            output = re.search(r'output = "([^"]+)"', rule)
            mains = [build.parent / "src" / f for f in ("main.rt", "main.rs")]
            main = next((m for m in mains if m.is_file()), None)
            deps = re.findall(r'"(//[^"]+|:[^"]+)"', rule)
            if output and main and not re.search(r"\b(args|arguments|input|stdin|srcs|crate_root|env|test|data)\s*=", rule) and all("//library/" in d for d in deps):
                expected = build.parent / output[1]
                edition = re.search(r'crate_edition = "(\d+)"', rule)
                name = re.search(r'name = "(\w+)', rule)
                if expected.is_file():
                    yield build.parent, main, expected.read_bytes(), "PANICKED" in rule, edition[1] if edition else "2024", name[1]


def run(eraser, work, item):
    folder, main, expected, panics, edition, name = item
    out = Path(tempfile.mkdtemp(dir=work))
    done = subprocess.run([eraser, main, out / "main.rs"], capture_output=True, text=True)
    if done.returncode:
        return folder, "not erased", done.stderr.strip().splitlines()[-1]
    built = subprocess.run(
        ["rustc", f"--edition={edition}", "--crate-name", name, "-Coverflow-checks=on", "-Awarnings", "-o", out / "app", out / "main.rs"],
        capture_output=True, text=True, cwd=out)
    if built.returncode:
        errors = [l for l in built.stderr.splitlines() if l.startswith("error")]
        return folder, "refused", errors[0] if errors else "?"
    # A program that works on files is told where.
    files = out / "files"
    files.mkdir()
    args = [files] if "env::args" in main.read_text() else []
    try:
        ran = subprocess.run(["sandbox-exec", "-p", SANDBOX.format(os.path.realpath(out)), out / "app", *args], capture_output=True, timeout=20, cwd=out, stdin=subprocess.DEVNULL)
    except subprocess.TimeoutExpired:
        return folder, "WRONG", "still running after 20 s"
    if ran.stdout != expected:
        return folder, "WRONG", "other output"
    if (ran.returncode == 101) != panics:
        return folder, "WRONG", f"status {ran.returncode}"
    return folder, "same", ""


def erases(eraser, work, file):
    # A lone file: its modules are files of their own, erased in their turn.
    text = file.read_text()
    alone = Path(tempfile.mkdtemp(dir=work)) / "main.rt"
    alone.write_text(re.sub(r"^(\s*(pub(\(.*?\))? )?)mod (\w+);", r"\1use x as _;", text, flags=re.M))
    done = subprocess.run([eraser, alone, alone.with_suffix(".rs")], capture_output=True, text=True)
    return file, done.stderr.strip()


def main():
    root = Path(sys.argv[1]).resolve()
    subprocess.run(["cargo", "build", "-q", "--release", "-p", "rattle-erase"], cwd=REPO, check=True)
    eraser = REPO / "target/release/rattle-erase"
    with tempfile.TemporaryDirectory() as work, futures.ThreadPoolExecutor(6) as pool:
        results = list(pool.map(lambda p: run(eraser, work, p), programs(root)))
        files = [f for d in ("tests/programs", "tests/first_programs", "examples", "library") for f in sorted((root / d).rglob("*.rt"))]
        unread = [(f, e) for f, e in pool.map(lambda f: erases(eraser, work, f), files) if e]
    for folder, result, why in results:
        if result != "same":
            print(f"  {result:10} {folder.relative_to(root)}: {why}")
    count = lambda r: sum(1 for x in results if x[1] == r)
    print(f"programs: {len(results)}, same output: {count('same')}, refused by rustc: {count('refused')}, not erased: {count('not erased')}, wrong: {count('WRONG')}")
    for file, error in unread[:20]:
        print(f"  not erased {file.relative_to(root)}: {error.splitlines()[-1]}")
    print(f"files erased: {len(files) - len(unread)} of {len(files)}")
    if not results or not files:
        print(f"no Rattle programs in {root}")
    sys.exit(1 if count("WRONG") or unread or not results or not files else 0)


main()
