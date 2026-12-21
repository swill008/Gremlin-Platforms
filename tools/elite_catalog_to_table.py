# SPDX-License-Identifier: GPL-3.0-only
"""Turns EliteIntel's ActionCatalog.json into the Elite plugin's commands table.

    python tools/elite_catalog_to_table.py ActionCatalog.json \
        [-o plugins/elite-dangerous/data/commands.json] \
        [--additions tools/elite_catalog_additions.json]

Input: docs/02-features/bindforge/reference-data/ActionCatalog.json of
SudoKrondor/EliteIntel (GPL-3.0, like this program; its data comes from ED:Bindings by
ghorsey, MIT, see licenses/edbindings.txt). This script downloads nothing.

Layout read: {"sections": [{"area": "General Controls", "categories": [
    {"category": "Interface Mode", "actions": [{"name": ..., "xmlElement": ...}]}]}]}
`xmlElement` is the command's name in the .binds file, `name` the shown name. Areas and
groups keep the catalogue's order; a command's order is its place in its group, 1-based.
An unknown area or a command id seen twice stops the script (exit 2).

The catalogue predates some commands of the current game. Those are listed in
tools/elite_catalog_additions.json ({"additions": [{"id", "area", "group", "after", "name"}]}):
each is put after the command `after` (same area and group) and the order numbers of the
group are made again, so a new run keeps them. A missing anchor or a repeated id stops the
script (exit 2).

Output: the table in plugins/elite-dangerous/data/commands.json's format:
    {"format": 1, "about": ..., "groupOrder": {area: [group, ...]}, "commands": [
        {"id", "area", "group", "order", "name"}]}
"""

import argparse
import json
import re
import sys
from pathlib import Path

AREAS = {"general": "general", "ship": "ship", "srv": "srv", "onfoot": "on-foot"}


def area_id(text: object) -> str | None:
    key = re.sub(r"[^a-z]", "", str(text).lower()).removesuffix("controls")
    return AREAS.get(key)


def fail(message: str) -> None:
    print(message, file=sys.stderr)
    raise SystemExit(2)


def convert(data: dict[str, object]) -> dict[str, object]:
    group_order: dict[str, list[str]] = {a: [] for a in AREAS.values()}
    commands: list[dict[str, object]] = []
    seen: set[str] = set()
    sections = data.get("sections")
    if not isinstance(sections, list):
        fail("ActionCatalog.json: no sections list")
    for section in sections:
        area = area_id(section.get("area"))
        if area is None:
            fail(f"unknown area {section.get('area')!r}")
        for category in section.get("categories", []):
            group = str(category["category"])
            if group not in group_order[area]:
                group_order[area].append(group)
            for order, action in enumerate(category.get("actions", []), start=1):
                cid = str(action["xmlElement"])
                if cid in seen:
                    fail(f"command {cid} is listed twice")
                seen.add(cid)
                commands.append(
                    {
                        "id": cid,
                        "area": area,
                        "group": group,
                        "order": order,
                        "name": str(action["name"]),
                    }
                )
    return {
        "format": 1,
        "about": (
            "Elite Dangerous commands: id -> area, group, order, shown name. "
            "Made by tools/elite_catalog_to_table.py from EliteIntel's "
            "ActionCatalog.json (GPL-3.0, generated "
            f"{data.get('generatedDate', '?')}), whose data comes from ED:Bindings "
            "by ghorsey (MIT, licenses/edbindings.txt), plus the commands in "
            "tools/elite_catalog_additions.json."
        ),
        "groupOrder": group_order,
        "commands": commands,
    }


def add_additions(table: dict[str, object], additions: list[dict[str, object]]) -> None:
    """Puts each addition after its anchor and numbers every group again from 1."""
    commands: list[dict[str, object]] = table["commands"]  # type: ignore[assignment]
    for add in additions:
        cid = str(add["id"])
        if any(c["id"] == cid for c in commands):
            fail(f"addition {cid} is already in the table")
        at = next(
            (
                i
                for i, c in enumerate(commands)
                if c["id"] == add["after"] and c["area"] == add["area"] and c["group"] == add["group"]
            ),
            None,
        )
        if at is None:
            fail(f"addition {cid}: no command {add['after']} in {add['area']} / {add['group']}")
        commands.insert(
            at + 1,
            {"id": cid, "area": add["area"], "group": add["group"], "order": 0, "name": add["name"]},
        )
    count: dict[tuple[object, object], int] = {}
    for c in commands:
        key = (c["area"], c["group"])
        count[key] = count.get(key, 0) + 1
        c["order"] = count[key]


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("catalog", type=Path, help="the ActionCatalog.json file")
    parser.add_argument(
        "-o",
        "--output",
        type=Path,
        default=Path("plugins/elite-dangerous/data/commands.json"),
    )
    parser.add_argument(
        "--additions",
        type=Path,
        default=Path(__file__).with_name("elite_catalog_additions.json"),
        help="commands the catalogue lacks (default: tools/elite_catalog_additions.json)",
    )
    args = parser.parse_args()
    table = convert(json.loads(args.catalog.read_text(encoding="utf-8")))
    add_additions(table, json.loads(args.additions.read_text(encoding="utf-8"))["additions"])
    lines = [
        "{",
        f' "format": {table["format"]},',
        f' "about": {json.dumps(table["about"])},',
        f' "groupOrder": {json.dumps(table["groupOrder"])},',
        ' "commands": [',
        ",\n".join("  " + json.dumps(c) for c in table["commands"]),
        " ]",
        "}",
        "",
    ]
    args.output.write_text("\n".join(lines), encoding="utf-8")
    print(f"{len(table['commands'])} commands written to {args.output}")


if __name__ == "__main__":
    main()
