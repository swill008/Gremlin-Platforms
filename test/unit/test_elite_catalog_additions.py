# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""tools/elite_catalog_to_table.py keeps the 19 commands the catalogue lacks (15 S43).

The catalogue itself is not in the repo, so this builds one from the table with the 19
additions taken out, runs the tool's two steps and expects exactly today's table. It failed
on the old tool, which had no additions step: a new run dropped the 19 commands."""

from __future__ import annotations

import importlib.util
import json
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
TABLE = ROOT / "plugins" / "elite-dangerous" / "data" / "commands.json"
ADDITIONS = ROOT / "tools" / "elite_catalog_additions.json"


def _tool():
    spec = importlib.util.spec_from_file_location(
        "elite_catalog_to_table", ROOT / "tools" / "elite_catalog_to_table.py"
    )
    assert spec is not None and spec.loader is not None
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


def _catalogue_without(table: dict, skip: set[str]) -> dict:
    names = {"general": "General Controls", "ship": "Ship Controls", "srv": "SRV Controls",
             "on-foot": "On Foot Controls"}
    sections = []
    for area, groups in table["groupOrder"].items():
        categories = []
        for group in groups:
            actions = [
                {"name": c["name"], "xmlElement": c["id"]}
                for c in table["commands"]
                if c["area"] == area and c["group"] == group and c["id"] not in skip
            ]
            categories.append({"category": group, "actions": actions})
        sections.append({"area": names[area], "categories": categories})
    return {"generatedDate": "2026-05-10", "sections": sections}


def test_a_new_run_keeps_the_commands_the_catalogue_lacks() -> None:
    tool = _tool()
    table = json.loads(TABLE.read_text(encoding="utf-8"))
    additions = json.loads(ADDITIONS.read_text(encoding="utf-8"))["additions"]
    assert len(additions) == 19
    made = tool.convert(_catalogue_without(table, {a["id"] for a in additions}))
    assert len(made["commands"]) == 422
    tool.add_additions(made, additions)
    assert made["commands"] == table["commands"]
    assert made["groupOrder"] == table["groupOrder"]
    assert made["about"] == table["about"]
