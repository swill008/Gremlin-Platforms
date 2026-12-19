# SPDX-License-Identifier: GPL-3.0-only
"""Turns EliteIntel's ActionCatalog.json into the Elite plugin's commands table.

    python tools/elite_catalog_to_table.py ActionCatalog.json \
        [-o plugins/elite-dangerous/data/commands.json]

Input: the ActionCatalog.json of SudoKrondor/EliteIntel (GPL-3.0, like this program).
This script downloads nothing: the user's OK is needed first, then the file is saved
by hand.

Expected input (written before the file was seen; check it against the real file and
change FIELD_NAMES below if the names differ). Either a JSON list of records, or an
object holding the list under "actions", "commands" or "catalog". Each record is an
object with:
    id     the command's name in the .binds file, e.g. "LandingGearToggle"
           (looked for under "id", "action", "bindingName", "key", "name")
    area   which keybinds area: General, Ship, SRV or On Foot
           (under "area", "section"; any case; "OnFoot", "on foot" and "Humanoid"
           mean On Foot)
    group  the group of the game's Controls screen, e.g. "Flight Rotation"
           (under "group", "category"; missing = "Other")
    order  the place inside the group, 1-based (under "order", "index", "sortOrder";
           missing = 0)
    name   the shown name in the game (under "displayName", "label", "title", "text";
           missing = the id with spaces put in)

Output: the table in plugins/elite-dangerous/data/commands.json's format:
    {"format": 1, "about": ..., "groupOrder": {area: [group, ...]}, "commands": [
        {"id", "area", "group", "order", "name"}]}
`groupOrder` lists each area's groups in the order they first appear when the records
are sorted by their order. A record with no id or no area stops the script (exit 2)
with its number.
"""

import argparse
import json
import re
import sys
from pathlib import Path

FIELD_NAMES = {
    "id": ("id", "action", "bindingName", "key", "name"),
    "area": ("area", "section"),
    "group": ("group", "category"),
    "order": ("order", "index", "sortOrder"),
    "name": ("displayName", "label", "title", "text"),
}
LIST_KEYS = ("actions", "commands", "catalog")
AREAS = {
    "general": "general",
    "ship": "ship",
    "srv": "srv",
    "buggy": "srv",
    "onfoot": "on-foot",
    "humanoid": "on-foot",
}
FIRST_UPPER_AFTER_LOWER = re.compile(r"(?<=[a-z0-9])(?=[A-Z])|(?<=[A-Z])(?=[A-Z][a-z])")


def pick(record: dict[str, object], field: str) -> object:
    """The first present, non-empty value of a field's possible names."""
    for name in FIELD_NAMES[field]:
        value = record.get(name)
        if value not in (None, ""):
            return value
    return None


def area_id(text: object) -> str | None:
    key = re.sub(r"[^a-z]", "", str(text).lower())
    return AREAS.get(key)


def spaced(identifier: str) -> str:
    return FIRST_UPPER_AFTER_LOWER.sub(" ", identifier.replace("_", " ")).strip()


def convert(data: object) -> dict[str, object]:
    if isinstance(data, dict):
        for key in LIST_KEYS:
            if isinstance(data.get(key), list):
                data = data[key]
                break
    if not isinstance(data, list):
        raise SystemExit(
            "ActionCatalog.json: expected a list of records "
            "(or an object with one under actions/commands/catalog)"
        )
    commands = []
    for number, record in enumerate(data, start=1):
        if not isinstance(record, dict):
            raise SystemExit(f"record {number}: not an object")
        cid = pick(record, "id")
        area_text = pick(record, "area")
        if cid is None or area_text is None:
            print(
                f"record {number}: no id or no area: {json.dumps(record)[:200]}",
                file=sys.stderr,
            )
            raise SystemExit(2)
        area = area_id(area_text)
        if area is None:
            print(f"record {number}: unknown area {area_text!r}", file=sys.stderr)
            raise SystemExit(2)
        try:
            order = int(pick(record, "order") or 0)
        except (TypeError, ValueError):
            order = 0
        commands.append(
            {
                "id": str(cid),
                "area": area,
                "group": str(pick(record, "group") or "Other"),
                "order": max(order, 0),
                "name": str(pick(record, "name") or spaced(str(cid))),
            }
        )
    commands.sort(key=lambda c: (c["area"], c["order"] or 10**9, c["id"]))
    group_order = {"general": [], "ship": [], "srv": [], "on-foot": []}
    for c in commands:
        if c["group"] not in group_order[c["area"]]:
            group_order[c["area"]].append(c["group"])
    return {
        "format": 1,
        "about": (
            "Elite Dangerous commands: id -> area, group, order, shown name. "
            "Made by tools/elite_catalog_to_table.py from EliteIntel's "
            "ActionCatalog.json (GPL-3.0). Order 0 means not known."
        ),
        "groupOrder": group_order,
        "commands": commands,
    }


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("catalog", type=Path, help="the ActionCatalog.json file")
    parser.add_argument(
        "-o",
        "--output",
        type=Path,
        default=Path("plugins/elite-dangerous/data/commands.json"),
    )
    args = parser.parse_args()
    table = convert(json.loads(args.catalog.read_text(encoding="utf-8")))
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
