#!/usr/bin/env python3
"""Checks that the Rattle in docs/GUIDE.md is what examples/spending really has, line for line."""
import pathlib, re, sys
root = pathlib.Path(__file__).parent.parent
source = (root / "examples/spending/src/lib.rt").read_text()
blocks = re.findall(r"^```rattle\n(.*?)^```", (root / "docs/GUIDE.md").read_text(), re.M | re.S)
missing = [b for b in blocks if b not in source]
for block in missing:
    print("not in examples/spending:\n" + block)
print(f"{len(blocks)} pieces of code, {len(missing)} out of date")
sys.exit(bool(missing) or not blocks)
