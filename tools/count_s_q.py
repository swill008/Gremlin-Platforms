# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""Count the unique S and Q ids per program-map page and compare them with
the table in claude/program-map/README.md.

S is a statement id on a line of section 8 ("- S12 ...", also "**S12" and
"~~S12" for struck ones); Q is a question id in section 9. Letter suffixes
(S40a) count as their own id; an id that appears twice counts once. This is
the recount rule of the README ("every count recounted from the pages").

Usage: python -I tools/count_s_q.py [--update-readme] [repo]
  no flag          print the counts and any README table cell that differs
  --update-readme  rewrite the S and Q cells of the table (and the Total
                   row) to the counted values, keeping the file's line
                   endings; the Gaps and Review columns are never touched
The repo defaults to the folder above tools/."""

from __future__ import annotations

import re
import sys
from pathlib import Path

_S_LINE = re.compile(r"^\s*-\s+(?:\*\*|~~)*S(\d+[a-z]?)\b")
_Q_LINE = re.compile(r"^\s*-\s+(?:\*\*|~~)*Q(\d+[a-z]?)\b")
_HEADING = re.compile(r"^##\s+(\d+)\b")
_ROW = re.compile(r"^\|\s*\[(\d\d)-[^\]]*\]")
_TOTAL = re.compile(r"^\|\s*\*\*Total\*\*")


def _map_dir(repo: Path) -> Path:
    return repo / "claude" / "program-map"


def count_page(text: str) -> tuple[int, int]:
    """The unique S and Q ids of one page's text."""
    section = None
    s_ids: set[str] = set()
    q_ids: set[str] = set()
    for line in text.splitlines():
        head = _HEADING.match(line)
        if head:
            section = int(head.group(1))
            continue
        if section == 8:
            found = _S_LINE.match(line)
            if found:
                s_ids.add(found.group(1))
        elif section == 9:
            found = _Q_LINE.match(line)
            if found:
                q_ids.add(found.group(1))
    return len(s_ids), len(q_ids)


def count(repo: Path) -> dict[str, tuple[int, int]]:
    """Page number ("01") to (S, Q), for every NN-*.md page."""
    counts: dict[str, tuple[int, int]] = {}
    for page in sorted(_map_dir(repo).glob("[0-9][0-9]-*.md")):
        counts[page.name[:2]] = count_page(page.read_text(encoding="utf-8"))
    return counts


def _cells(line: str) -> list[str] | None:
    """The cells of a table row split on "|", or None when it is not the
    expected eight parts (empty, six cells, empty)."""
    parts = line.rstrip("\r\n").split("|")
    return parts if len(parts) == 8 else None


def _plain(cell: str) -> int | None:
    digits = cell.strip().strip("*")
    return int(digits) if digits.isdigit() else None


def readme_differences(repo: Path, counts: dict[str, tuple[int, int]]) -> list[str]:
    """Human-readable lines for each README table cell that differs."""
    readme = _map_dir(repo) / "README.md"
    if not readme.is_file():
        return []
    out: list[str] = []
    total_s = sum(s for s, _ in counts.values())
    total_q = sum(q for _, q in counts.values())
    for line in readme.read_text(encoding="utf-8").splitlines():
        cells = _cells(line)
        if cells is None:
            continue
        row = _ROW.match(line)
        if row and row.group(1) in counts:
            s, q = counts[row.group(1)]
            name = row.group(1)
        elif _TOTAL.match(line):
            s, q, name = total_s, total_q, "Total"
        else:
            continue
        for label, want, cell in (("S", s, cells[3]), ("Q", q, cells[4])):
            have = _plain(cell)
            if have is not None and have != want:
                out.append(f"{name} {label}: table {have}, counted {want}")
    return out


def update_readme(repo: Path, counts: dict[str, tuple[int, int]]) -> int:
    """Rewrite the S and Q cells; returns how many cells changed."""
    readme = _map_dir(repo) / "README.md"
    raw = readme.read_bytes().decode("utf-8")
    total_s = sum(s for s, _ in counts.values())
    total_q = sum(q for _, q in counts.values())
    changed = 0
    lines = raw.split("\n")
    for i, line in enumerate(lines):
        tail = "\r" if line.endswith("\r") else ""
        cells = _cells(line)
        if cells is None:
            continue
        row = _ROW.match(line)
        if row and row.group(1) in counts:
            s, q = counts[row.group(1)]
            bold = False
        elif _TOTAL.match(line):
            s, q, bold = total_s, total_q, True
        else:
            continue
        for slot, want in ((3, s), (4, q)):
            have = _plain(cells[slot])
            if have is None or have == want:
                continue
            cells[slot] = f" **{want}** " if bold else f" {want} "
            changed += 1
        lines[i] = "|".join(cells).rstrip("\r") + tail
    if changed:
        readme.write_bytes("\n".join(lines).encode("utf-8"))
    return changed


def report(repo: Path) -> list[str]:
    """The lines the recount prints, for this tool and apply_map_fragments."""
    counts = count(repo)
    out = [f"{page} S {s:4d}  Q {q:3d}" for page, (s, q) in counts.items()]
    out.append(
        f"Total S {sum(s for s, _ in counts.values())}  "
        f"Q {sum(q for _, q in counts.values())}"
    )
    diffs = readme_differences(repo, counts)
    if diffs:
        out.append("README table differs (run with --update-readme, or fix by hand):")
        out.extend(f"  {d}" for d in diffs)
    else:
        out.append("README table S and Q cells match.")
    return out


def main(argv: list[str]) -> int:
    if "--help" in argv or "-h" in argv:
        print(__doc__)
        return 0
    args = [a for a in argv if not a.startswith("--")]
    unknown = [a for a in argv if a.startswith("--") and a != "--update-readme"]
    if unknown:
        print(f"unknown option: {unknown[0]}", file=sys.stderr)
        return 2
    repo = Path(args[0]) if args else Path(__file__).resolve().parents[1]
    if "--update-readme" in argv:
        changed = update_readme(repo, count(repo))
        print(f"README table: {changed} cell(s) changed.")
    for line in report(repo):
        print(line)
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
