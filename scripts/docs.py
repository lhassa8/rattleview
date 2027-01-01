#!/usr/bin/env python3
"""Checks that the docs agree with the code: the Rattle in them is what the examples really have, line for line, the
reference names all that an app can use, and every link leads to a file."""
import pathlib, re, sys
root = pathlib.Path(__file__).parent.parent
kit = root / "crates/rattleview/src"
bad = []

source = "".join(p.read_text() for p in sorted(root.glob("examples/*/src/*.rt"))) + (root / "crates/rk/src/new.rt").read_text()
blocks = 0
for doc in ("docs/GUIDE.md", "docs/REFERENCE.md", "README.md"):
    for block in re.findall(r"^```rattle\n(.*?)^```", (root / doc).read_text(), re.M | re.S):
        blocks += 1
        if block not in source:
            bad.append(f"{doc} has code that no example has:\n{block}")

reference = (root / "docs/REFERENCE.md").read_text()
names = 0
def need(name, where, what=None):
    global names
    names += 1
    if not re.search(rf"(?<![\w]){re.escape(name)}(?![\w])", reference):
        bad.append(f"docs/REFERENCE.md doesn't name {what or name}, of {where}")
exported = re.findall(r"^pub use crate::(app|check|draw|json|lines|time|view|web)::(?:\{([^}]*)\}|(\w+));", (kit / "lib.rt").read_text(), re.M)
for module, several, one in exported:
    text = (kit / f"{module}.rt").read_text()
    for name in (several or one).split(", "):
        if name in ("Node", "Show", "Shape", "Line", "Item", "Sorted"):        # What the functions make. An app has no need of their names.
            continue
        need(name, module)
        enum = re.search(rf"^pub enum {name} \{{\n(.*?)^\}}", text, re.M | re.S)
        for variant, fields in re.findall(r"^    (\w+)(?: \{([^}]*)\})?,", enum.group(1), re.M) if enum else []:
            need(variant, name)
            whole = f"{variant} {{ " + ", ".join(f.split(":")[0].strip() for f in fields.split(",") if f.strip()) + " }"
            if fields:
                names += 1
                if whole not in reference:
                    bad.append(f"docs/REFERENCE.md has {name}::{variant} without its fields: {whole}")
for method in re.findall(r"^    pub fn (\w+)\(", (kit / "json.rt").read_text(), re.M):
    need(method, "Json")
for module, of in (("view", "View"), ("web", "Fetch")):
    for method in re.findall(r"^    pub fn (\w+)\(", (kit / f"{module}.rt").read_text(), re.M):
        if method != "nodes":        # For the shell.
            need(f".{method}", of, f"the method `{method}`")
for method in re.findall(r"^    fn (\w+)\(", re.search(r"^pub trait App.*?^\}", (kit / "app.rt").read_text(), re.M | re.S).group(0), re.M):
    need(f"fn {method}", "App")

links = 0
for doc in [p for p in root.glob("*.md")] + [p for p in root.glob("docs/**/*.md")] + [root / "crates/rk/src/agents.md"]:
    for link in re.findall(r"\]\(([^)#]+)(?:#[^)]*)?\)|(?:href|src)=\"([^\"#]+)\"", doc.read_text()):
        link = link[0] or link[1]
        if "://" not in link:
            links += 1
            if not (doc.parent / link).exists():
                bad.append(f"{doc.relative_to(root)} links to {link}, which isn't there")

print("\n".join(bad + [f"{blocks} pieces of code, {names} names, {links} links, {len(bad)} wrong"]))
sys.exit(bool(bad) or not (blocks and names and links))
