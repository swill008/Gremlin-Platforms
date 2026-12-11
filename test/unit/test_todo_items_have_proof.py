# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""claude/todo.md holds only proven, valid concerns. Every top-level item
(`N. STATUS (checked YYYY-MM-DD) text`) carries a status and a check date;
OPEN and PARTLY items have a `Proof: ` line in their indented body;
PLANNED, PARKED and HANDS-ON items have a `Kept: ` line saying whose choice
it is. Item numbers are unique, and a count table at the top (if present)
matches the items. Pure file reading; no Qt."""

from __future__ import annotations

import re
from pathlib import Path

_ROOT = Path(__file__).resolve().parents[2]
_TODO = _ROOT / "claude" / "todo.md"

_STATUSES = ("OPEN", "PARTLY", "PLANNED", "PARKED", "HANDS-ON")
_PROOF_STATUSES = ("OPEN", "PARTLY")
_KEPT_STATUSES = ("PLANNED", "PARKED", "HANDS-ON")
_ITEM = re.compile(r"^(\d+)\. ")
_HEAD = re.compile(
    r"^(\d+)\. (OPEN|PARTLY|PLANNED|PARKED|HANDS-ON) "
    r"\(checked \d{4}-\d{2}-\d{2}\) \S"
)
_HINT = "see claude/todo.md format at the top of the file"


def parse_items(text: str) -> list[dict]:
    """Split the text into items: number, status (or None), first line, body."""
    items: list[dict] = []
    current: dict | None = None
    for line in text.splitlines():
        m = _ITEM.match(line)
        if m:
            h = _HEAD.match(line)
            current = {
                "num": int(m.group(1)),
                "status": h.group(2) if h else None,
                "head": line,
                "body": [],
            }
            items.append(current)
        elif line.startswith("    ") and current is not None:
            current["body"].append(line.strip())
        elif line.strip() and not line.startswith(" "):
            current = None  # a non-indented line ends the item
    return items


def check_heads(items: list[dict]) -> list[int]:
    return [i["num"] for i in items if i["status"] is None]


def check_proof(items: list[dict]) -> list[str]:
    bad = []
    for i in items:
        prefix = "Proof: " if i["status"] in _PROOF_STATUSES else "Kept: "
        if i["status"] is None:
            continue
        if not any(b.startswith(prefix) for b in i["body"]):
            bad.append(f"{i['num']} ({i['status']} needs a '{prefix.strip()}' line)")
    return bad


def check_unique(items: list[dict]) -> list[int]:
    seen: set[int] = set()
    dup: list[int] = []
    for i in items:
        if i["num"] in seen and i["num"] not in dup:
            dup.append(i["num"])
        seen.add(i["num"])
    return dup


def check_counts(text: str, items: list[dict]) -> list[str] | None:
    """Mismatches between the count table and the items; None if no table."""
    table: dict[str, int] = {}
    for line in text.splitlines():
        if not line.lstrip().startswith("|"):
            continue
        cells = [c.strip().strip("*`") for c in line.strip().strip("|").split("|")]
        for k, cell in enumerate(cells):
            if cell in _STATUSES:
                for other in cells[k + 1:]:
                    if other.isdigit():
                        table[cell] = int(other)
                        break
                break
    if not table:
        return None
    actual = {s: sum(1 for i in items if i["status"] == s) for s in _STATUSES}
    return [
        f"{s}: table says {table.get(s, 0)}, items have {actual[s]}"
        for s in _STATUSES
        if table.get(s, 0) != actual[s]
    ]


def _real() -> tuple[str, list[dict]]:
    assert _TODO.is_file(), "claude/todo.md is missing"
    text = _TODO.read_text(encoding="utf-8")
    return text, parse_items(text)


def test_every_item_has_a_status_and_check_date() -> None:
    _, items = _real()
    bad = check_heads(items)
    assert not bad, (
        f"{len(bad)} to-do item(s) lack `STATUS (checked YYYY-MM-DD)` "
        f"({_HINT}): " + ", ".join(map(str, bad))
    )


def test_open_items_have_proof_and_kept_items_say_whose_choice() -> None:
    _, items = _real()
    bad = check_proof(items)
    assert not bad, (
        f"{len(bad)} to-do item(s) lack their body line ({_HINT}):\n  "
        + "\n  ".join(bad)
    )


def test_item_numbers_are_unique() -> None:
    _, items = _real()
    dup = check_unique(items)
    assert not dup, (
        f"Duplicate to-do item numbers ({_HINT}): " + ", ".join(map(str, dup))
    )


def test_count_table_matches_the_items() -> None:
    text, items = _real()
    bad = check_counts(text, items)
    if bad is None:
        return  # no count table in the file
    assert not bad, (
        f"The count table does not match the items ({_HINT}):\n  "
        + "\n  ".join(bad)
    )


_VALID = """# To-do

| Status | Count |
|---|---|
| OPEN | 1 |
| PARTLY | 0 |
| PLANNED | 1 |
| PARKED | 0 |
| HANDS-ON | 0 |

1. OPEN (checked 2026-12-11) Something broken.
    - detail
    Proof: test X fails on main.
2. PLANNED (checked 2026-12-11) Later feature.
    Kept: the user's choice, waiting on design.
"""

_INVALID = """# To-do

| Status | Count |
|---|---|
| OPEN | 3 |

1. OPEN (checked 2026-12-11) No proof line here.
    just prose
2. Something with no status.
2. PLANNED (checked 2026-12-11) No kept line.
"""


def test_parser_accepts_valid_sample(tmp_path: Path) -> None:
    f = tmp_path / "todo.md"
    f.write_text(_VALID, encoding="utf-8", newline="\n")
    text = f.read_text(encoding="utf-8")
    items = parse_items(text)
    assert [i["num"] for i in items] == [1, 2]
    assert check_heads(items) == []
    assert check_proof(items) == []
    assert check_unique(items) == []
    assert check_counts(text, items) == []


def test_parser_rejects_invalid_sample(tmp_path: Path) -> None:
    f = tmp_path / "todo.md"
    f.write_text(_INVALID, encoding="utf-8", newline="\n")
    text = f.read_text(encoding="utf-8")
    items = parse_items(text)
    assert check_heads(items) == [2]
    assert len(check_proof(items)) == 2
    assert check_unique(items) == [2]
    assert check_counts(text, items)
