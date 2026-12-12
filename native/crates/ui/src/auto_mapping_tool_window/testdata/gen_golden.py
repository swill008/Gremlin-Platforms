# -*- coding: utf-8; -*-
# SPDX-License-Identifier: GPL-3.0-only
"""Writes golden.json: what the real Python list model (the frozen copy of
gremlin/ui/auto_mapping_tool_modules.py `_SlugListModel`) gives for fake rows.

Run from the repo root with the Poetry Python and a temporary USERPROFILE:
    python native/crates/ui/src/auto_mapping_tool_window/testdata/gen_golden.py
"""

from __future__ import annotations

import importlib.util
import json
import os
import pathlib
import sys

from PySide6 import QtCore

HERE = pathlib.Path(__file__).resolve().parent
ROOT = HERE.parents[5]
sys.path.insert(0, str(ROOT))

app = QtCore.QCoreApplication.instance() or QtCore.QCoreApplication([])
spec = importlib.util.spec_from_file_location(
    "frozen_auto_mapping_tool_modules", HERE / "frozen_auto_mapping_tool_modules.py"
)
assert spec and spec.loader
frozen = importlib.util.module_from_spec(spec)
spec.loader.exec_module(frozen)

# Rows as input_modules() / output_modules() build them (every key present).
FULL = {
    "slug": "s",
    "dir": "d",
    "name": "n",
    "path": "p",
    "doc": {},
    "claim": {},
    "guid": "",
    "boundName": "",
    "isDest": False,
    "vjoyId": 0,
}


def row(**kw: object) -> dict:
    return {**FULL, **kw}


CASES = {
    "empty": [],
    "inputs": [
        row(name="Alpha Stick", slug="alpha-stick", guid="AB-CD"),
        row(name="Beta \u00e9 Pedals", slug="beta-pedals", guid=""),
        row(name="Gamma", slug="gamma", guid=None),
    ],
    "outputs": [
        row(name="vJoy Device 1", slug="vjoy-1", vjoyId=1, isDest=True),
        row(name="vJoy Device 2", slug="vjoy-2", vjoyId=2, isDest=True),
        row(name="vJoy Device 16", slug="vjoy-16", vjoyId=16, isDest=True),
    ],
    "missing_keys": [
        {"name": "No extras", "slug": "no-extras"},
        {"name": "Zero id", "slug": "zero", "guid": "G", "vjoyId": 0},
        {"name": "None id", "slug": "none", "guid": "G", "vjoyId": None},
    ],
}

ROLES = [0, 1, 0x100, 0x101, 0x102, 0x103, 0x104, 0x105, -1]


def cell(value: object) -> object:
    return value if value is None or isinstance(value, (str, int)) else str(value)


def dump(rows: list[dict]) -> dict:
    model = frozen._SlugListModel(lambda: rows)
    counts: list[int] = []
    model.countChanged.connect(lambda: counts.append(model.count))
    model.reload()
    out = {
        "rows": rows,
        "role_names": {
            str(k): bytes(v).decode() for k, v in sorted(model.roleNames().items())
        },
        "row_count": model.rowCount(),
        "count": model.count,
        "count_changes": counts,
        "data": [],
    }
    for r in range(-1, len(rows) + 1):
        index = model.index(r, 0) if r >= 0 else QtCore.QModelIndex()
        out["data"].append(
            {
                "row": r,
                "roles": {str(role): cell(model.data(index, role)) for role in ROLES},
            }
        )
    return out


golden = {name: dump(rows) for name, rows in CASES.items()}
(HERE / "golden.json").write_text(
    json.dumps(golden, indent=1, ensure_ascii=True, sort_keys=True) + "\n",
    encoding="utf-8",
)
print("golden.json written:", {k: v["row_count"] for k, v in golden.items()})
sys.stdout.flush()
# The list models hold the event listener, which would keep the process open.
os._exit(0)
