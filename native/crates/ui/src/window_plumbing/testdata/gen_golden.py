# -*- coding: utf-8; -*-
# SPDX-License-Identifier: GPL-3.0-only
"""Writes golden.json: what the real Python window plumbing rules answered
(frozen copies of the deleted modules in this folder), so the Rust rules
(src/window_plumbing/*.rs) can be compared with them.

Run from the repo root with the Poetry interpreter and a temporary USERPROFILE:
    python native/crates/ui/src/window_plumbing/testdata/gen_golden.py
"""

from __future__ import annotations

import importlib.util
import json
import pathlib
import sys

HERE = pathlib.Path(__file__).resolve().parent
ROOT = HERE.parents[5]
sys.path.insert(0, str(ROOT))

OUT = HERE / "golden.json"


def _frozen(name: str):  # noqa: ANN202
    spec = importlib.util.spec_from_file_location(name, HERE / f"{name}.py")
    module = importlib.util.module_from_spec(spec)  # type: ignore[arg-type]
    spec.loader.exec_module(module)  # type: ignore[union-attr]
    return module


PROGRAM = "Gremlin-Platforms R2 1.0.30"
TITLES = [
    "", " ", "\t\x1c ", "* Flight.xml", "Untitled", "Device Library",
    "Help — Device Mapping Editor", PROGRAM, "Gremlin-Platforms R2",
    f"Flight.xml - {PROGRAM}", "Flight.xml  - Gremlin-Platforms R2 9",
    " - Gremlin-Platforms R2",
    "a - Gremlin-Platforms R2 - b - Gremlin-Platforms R2 x",
    "\u3000Options\u3000", "Gremlin-Platforms R2 1.0.30 ",
    "x\x85 - Gremlin-Platforms R2",
    "gremlin-platforms r2", "Ünïcode ✓",
]


def titles() -> dict:
    wt = _frozen("frozen_window_titles")
    rows = [[t, PROGRAM, wt.format_title(t, PROGRAM)] for t in TITLES]
    rows += [[t, "Other 2", wt.format_title(t, "Other 2")] for t in TITLES]
    return {"program": wt.PROGRAM, "format": rows}


def main() -> None:
    golden = {"titles": titles()}
    text = json.dumps(golden, indent=1, ensure_ascii=False) + "\n"
    OUT.write_text(text, encoding="utf-8")


if __name__ == "__main__":
    main()
