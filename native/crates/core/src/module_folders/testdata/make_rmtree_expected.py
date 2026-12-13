# ruff: noqa
# SPDX-License-Identifier: GPL-3.0-only
"""R9 (J1-E): what `shutil.rmtree` says when it cannot remove a device folder, and what it
leaves behind: the text `store.delete` returns (`str(exc)`).

python make_rmtree_expected.py <output json>
(a temporary folder is used; no program module is imported)."""

import json
import os
import shutil
import stat
import sys
import tempfile
from pathlib import Path

OUT = Path(sys.argv[1])
root = Path(tempfile.mkdtemp(prefix="rmtree-gen-"))


def tree(base):
    found = []
    for dirpath, dirs, files in os.walk(base):
        rel = os.path.relpath(dirpath, base).replace("\\", "/")
        found.append(rel + "/")
        found += [(rel + "/" + f).replace("./", "") for f in files]
    return sorted(found)


def shown(text):
    text = text.replace("\\\\", "/").replace("\\", "/")
    return text.replace(str(root).replace("\\", "/"), "<root>")


CASES = []


def case(name, setup, run, held=None):
    base = root / name
    base.mkdir()
    for rel, data in setup.items():
        target = base / rel
        target.parent.mkdir(parents=True, exist_ok=True)
        target.write_text(data, encoding="utf-8")
    handle = None
    if held:
        handle = open(base / held, "r")
    try:
        try:
            run(base)
            out = ""
        except OSError as exc:
            out = str(exc)
    finally:
        if handle:
            handle.close()
    CASES.append({"name": name, "setup": setup, "readonly": [r for r in READONLY.get(name, [])],
                  "held": held or "", "target": TARGETS.get(name, ""), "result": shown(out), "tree": [shown(t) for t in tree(base)] if base.exists() else None})


READONLY = {}
TARGETS = {"missing": "nope", "a_file": "f.txt"}


def readonly_case(name, setup, ro, run=lambda b: shutil.rmtree(b)):
    base = root / name
    READONLY[name] = ro
    # the read-only flag is set before the run: the Rust test sets it the same way
    def go(b):
        for rel in ro:
            os.chmod(b / rel, stat.S_IREAD)
        run(b)
    case(name, setup, go)


case("clean", {"a.txt": "a", "sub/b.txt": "b", "sub/deeper/c.txt": "c"}, lambda b: shutil.rmtree(b))
readonly_case("readonly_inner", {"a.txt": "a", "pics/ro.png": "x", "z.txt": "z"}, ["pics/ro.png"])
case("locked_inner", {"a.txt": "a", "lock.txt": "l", "z.txt": "z"}, lambda b: shutil.rmtree(b), held="lock.txt")
case("missing", {}, lambda b: shutil.rmtree(b / "nope"))
case("a_file", {"f.txt": "f"}, lambda b: shutil.rmtree(b / "f.txt"))
OUT.write_text(json.dumps(CASES, indent=1), encoding="utf-8")
print("ok", len(CASES), "cases", OUT)
for c in CASES:
    print(c["name"], "->", c["result"])
sys.stdout.flush()
os._exit(0)
