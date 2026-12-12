# -*- coding: utf-8; -*-
# SPDX-License-Identifier: GPL-3.0-only

"""Builds test/golden_files/folder_memory_expected.json: what the Python program's
`gremlin/ui/folder_memory.py` answers (normpath, `_local_path`, `remember`,
`last_folder` over real folders) for the Rust rules
(native/crates/ui/src/folder_memory.rs, MAIN-HOSTS) to match.

Update the file ONLY when the behaviour changes on purpose (spec change):

    poetry run python test/golden_files/make_folder_memory_expected.py

Run with a temporary USERPROFILE (set here); it opens no window.
"""

from __future__ import annotations

import json
import os
import shutil
import sys
import tempfile
from pathlib import Path
from typing import Any

ROOT = Path(__file__).resolve().parents[2]
os.environ["USERPROFILE"] = tempfile.mkdtemp(prefix="folder_memory_")
sys.path.insert(0, str(ROOT))

import gremlin.windows_event_hook  # noqa: E402

# No keyboard or mouse hook, ever (as test/conftest.py).
gremlin.windows_event_hook.enabled = False

from gremlin.ui import folder_memory  # noqa: E402

OUT = ROOT / "test" / "golden_files" / "folder_memory_expected.json"


def main() -> None:
    root = Path(tempfile.mkdtemp(prefix="folder_memory_fs_"))
    (root / "Profiles" / "Sub").mkdir(parents=True)
    (root / "Profiles" / "p.xml").write_text("x", encoding="utf-8")
    t = str(root)

    def put(p: str) -> str:
        return p.replace("{T}", t).replace("{TU}", t.replace("\\", "/"))

    def take(p: str) -> str:
        return p.replace(t, "{T}")

    normpaths = [
        "",
        ".",
        "a/b/../c",
        "C:/x/./y",
        "..\\a",
        "C:\\a\\..\\..\\b",
        "\\\\s\\sh\\x",
    ]
    out: dict[str, Any] = {
        "normpath": [
            {"in": p, "out": os.path.normpath(p) if p else "."} for p in normpaths
        ]
    }
    urls = [
        "",
        "   ",
        "file:///{TU}/Profiles/p.xml",
        "file:///{TU}/Profiles/new.xml",
        "{T}\\Profiles\\Sub",
        "https://example.com/x.xml",
        "{TU}/Profiles/./Sub/../p.xml",
    ]
    out["local_path"] = [
        {"in": u, "out": take(folder_memory._local_path(put(u)))} for u in urls
    ]
    cfg = folder_memory.ensure()
    writes = 0
    real_set = cfg.set

    def counting_set(*args: object) -> None:
        nonlocal writes
        writes += 1
        real_set(*args)  # type: ignore[arg-type]

    cfg.set = counting_set  # type: ignore[method-assign]
    steps: list[dict[str, Any]] = []

    def stored() -> dict[str, str]:
        value = folder_memory.ensure().value("global", "internal", "last-folders")
        return {k: take(v) for k, v in dict(value).items()}

    def step(op: str, kind: str, url: str = "", path: str = "") -> None:
        entry: dict[str, Any] = {"op": op, "kind": kind, "url": url, "path": path}
        if op == "remember":
            entry["out"] = folder_memory.remember(kind, put(url))
        elif op == "last":
            entry["out"] = take(folder_memory.last_folder(kind))
        else:
            shutil.rmtree(put(path))
        entry["stored"] = stored()
        steps.append(entry)

    step("last", "profile")
    step("remember", "profile", "file:///{TU}/Profiles/p.xml")
    step("last", "profile")
    step("remember", "profile", "file:///{TU}/Profiles/p.xml")
    step("remember", "script", "{T}\\Profiles\\Sub")
    step("remember", "nonsense", "{T}\\Profiles")
    step("remember", "export", "https://example.com/x")
    step("remember", "log", "{T}\\Missing\\x.txt")
    step("last", "nonsense")
    step("remove", "", path="{T}\\Profiles\\Sub")
    step("last", "script")
    step("last", "profile")
    out["steps"] = steps
    out["writes"] = writes
    shutil.rmtree(root)
    OUT.write_text(json.dumps(out, indent=1) + "\n", encoding="utf-8")
    print(f"wrote {OUT}")


if __name__ == "__main__":
    main()
    sys.stdout.flush()
    # The program's import starts threads that would keep the process alive.
    os._exit(0)
