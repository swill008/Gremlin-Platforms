# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""Apply the program-map fragment files (claude/program-map/fragments/).

Each agent writes its map lines (sections 2, 3, 4, 5, 10, 11) as a fragment
file on its own branch instead of editing the pages, so branches never
conflict on the pages. After the merge, the one map owner runs this tool: it
puts every entry at the end of its section on its page, deletes the applied
fragment files, and recounts S and Q. The format is in
claude/program-map/fragments/README.md.

Usage: python -I tools/apply_map_fragments.py [--check] [repo]
  --check  list what would be done; write and delete nothing
Nothing is written unless every entry is accepted. A page or section that
is not found, or an entry that appears twice (in the fragments, or already
in that section of the page), stops the run with an error and exit code 1.
Page line endings (LF or CRLF) are kept."""

from __future__ import annotations

import importlib.util
import re
import sys
from pathlib import Path

_SECTIONS = ("2", "3", "4", "5", "10", "11")


class FragmentError(Exception):
    """A fragment that cannot be applied."""


def _fragment_dir(repo: Path) -> Path:
    return repo / "claude" / "program-map" / "fragments"


def _parse(path: Path) -> list[tuple[str, str, str, str]]:
    """The (source, page, section, entry) blocks of one fragment file."""
    text = path.read_text(encoding="utf-8").replace("\r\n", "\n")
    blocks = [b for b in re.split(r"\n\s*\n", text.strip("\n")) if b.strip()]
    out = []
    for n, block in enumerate(blocks, 1):
        where = f"{path.name} block {n}"
        lines = block.split("\n")
        if len(lines) < 3:
            raise FragmentError(f"{where}: needs a page line, a section line and an entry")
        page = re.fullmatch(r"page:\s*(\d{1,2})", lines[0].strip())
        section = re.fullmatch(r"section:\s*(\d{1,2})", lines[1].strip())
        if not page or not section:
            raise FragmentError(f"{where}: first lines must be 'page: NN' and 'section: N'")
        if section.group(1) not in _SECTIONS:
            raise FragmentError(
                f"{where}: section {section.group(1)} is not one of {', '.join(_SECTIONS)}"
            )
        entry = "\n".join(line.rstrip() for line in lines[2:]).strip("\n")
        out.append((where, page.group(1).zfill(2), section.group(1), entry))
    return out


def _section_span(lines: list[str], section: str) -> tuple[int, int] | None:
    """(heading index, index after the section's last non-blank line)."""
    heading = re.compile(rf"^## {section}\.(\s|$)")
    start = next((i for i, line in enumerate(lines) if heading.match(line)), None)
    if start is None:
        return None
    end = len(lines)
    for i in range(start + 1, len(lines)):
        if lines[i].startswith("## "):
            end = i
            break
    while end - 1 > start and not lines[end - 1].strip():
        end -= 1
    return start, end


def plan(repo: Path) -> tuple[list[Path], dict[Path, str], list[str]]:
    """(fragment files, new text per page, report lines). Raises FragmentError."""
    folder = _fragment_dir(repo)
    files = sorted(p for p in folder.glob("*.md") if p.name.lower() != "readme.md")
    entries: list[tuple[str, str, str, str]] = []
    seen: dict[tuple[str, str, str], str] = {}
    for path in files:
        for where, page, section, entry in _parse(path):
            key = (page, section, " ".join(entry.split()))
            if key in seen:
                raise FragmentError(f"{where}: duplicate of the entry in {seen[key]}")
            seen[key] = where
            entries.append((where, page, section, entry))
    pages: dict[str, Path] = {}
    texts: dict[Path, str] = {}
    report: list[str] = []
    for where, page, section, entry in entries:
        if page not in pages:
            found = sorted((repo / "claude" / "program-map").glob(f"{page}-*.md"))
            if len(found) != 1:
                raise FragmentError(f"{where}: no single page {page}-*.md found")
            pages[page] = found[0]
            texts[found[0]] = found[0].read_bytes().decode("utf-8")
        path = pages[page]
        text = texts[path]
        crlf = text.count("\r\n") * 2 > text.count("\n")
        eol = "\r" if crlf else ""
        lines = text.split("\n")
        span = _section_span(lines, section)
        if span is None:
            raise FragmentError(f"{where}: page {page} has no section {section}")
        start, end = span
        flat = " ".join(entry.split())
        for line in lines[start:end]:
            if flat and " ".join(line.split()) == flat:
                raise FragmentError(f"{where}: already in section {section} of {path.name}")
        new = [line + eol for line in entry.split("\n")]
        lines[end:end] = new
        texts[path] = "\n".join(lines)
        report.append(
            f"{where}: page {page} section {section}, line {end + 1}, {len(new)} line(s)"
        )
    return files, texts, report


def _load_counter():
    path = Path(__file__).resolve().parent / "count_s_q.py"
    spec = importlib.util.spec_from_file_location("count_s_q", path)
    assert spec and spec.loader
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


def main(argv: list[str]) -> int:
    if "--help" in argv or "-h" in argv:
        print(__doc__)
        return 0
    args = [a for a in argv if not a.startswith("--")]
    unknown = [a for a in argv if a.startswith("--") and a != "--check"]
    if unknown:
        print(f"unknown option: {unknown[0]}", file=sys.stderr)
        return 2
    repo = Path(args[0]) if args else Path(__file__).resolve().parents[1]
    check = "--check" in argv
    try:
        files, texts, report = plan(repo)
    except FragmentError as err:
        print(f"refused: {err}", file=sys.stderr)
        return 1
    if not files:
        print("no fragment files to apply.")
        return 0
    for line in report:
        print(("would apply " if check else "applied ") + line)
    if check:
        print(f"{len(report)} entr(ies) in {len(files)} fragment file(s); nothing written.")
        return 0
    for path, text in texts.items():
        path.write_bytes(text.encode("utf-8"))
    for path in files:
        path.unlink()
    print(f"{len(report)} entr(ies) applied, {len(files)} fragment file(s) deleted.")
    for line in _load_counter().report(repo):
        print(line)
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
