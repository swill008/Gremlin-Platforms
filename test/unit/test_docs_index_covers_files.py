# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""The documents index (claude/README.md) stays honest. Every Markdown
file under claude/ is named in it (directly, or through a folder named
with a trailing slash), every repo path it names exists, and the root
README.md, AGENTS.md and .claude/CLAUDE.md all point to it. Pure file
reading; no Qt. Each folder that has its own README (claude/plans/,
claude/audits/, claude/program-map/) names every Markdown file directly in
it there; files in its subfolders are left to that subfolder's README."""

from __future__ import annotations

import re
from pathlib import Path

_ROOT = Path(__file__).resolve().parents[2]
_INDEX_REL = "claude/README.md"
_INDEX = _ROOT / "claude" / "README.md"
_TICKED = re.compile(r"`([^`\n]+)`")
_PREFIXES = ("claude/", "qml/", "release-notes/", ".claude/", "reference/")
_ROOT_FILE = re.compile(r"^[\w.-]+\.(md|txt|toml|json|yml|yaml)$")
_OWN_README_FOLDERS = ("claude/plans", "claude/audits", "claude/program-map")


def _named() -> list[str]:
    text = _INDEX.read_text(encoding="utf-8")
    return [t.strip() for t in _TICKED.findall(text)]


def _is_repo_path(name: str) -> bool:
    if " " in name or "*" in name or "<" in name or "{" in name:
        return False
    return name.startswith(_PREFIXES) or bool(_ROOT_FILE.match(name))


def test_every_claude_document_is_listed() -> None:
    assert _INDEX.is_file(), f"{_INDEX_REL} is missing"
    names = _named()
    files = {n for n in names if not n.endswith("/")}
    folders = [n for n in names if n.endswith("/")]
    files.add(_INDEX_REL)
    missing = []
    for doc in sorted((_ROOT / "claude").rglob("*.md")):
        rel = doc.relative_to(_ROOT).as_posix()
        if rel in files or any(rel.startswith(f) for f in folders):
            continue
        missing.append(rel)
    assert not missing, (
        f"{len(missing)} document(s) under claude/ are not listed in "
        f"{_INDEX_REL}: add it to claude/README.md (name the file, or its "
        "folder with a trailing slash):\n  " + "\n  ".join(missing)
    )


def test_every_file_in_a_folder_with_its_own_readme_is_listed_there() -> None:
    missing = []
    for folder in _OWN_README_FOLDERS:
        base = _ROOT / folder
        readme = base / "README.md"
        assert readme.is_file(), f"{folder}/README.md is missing"
        text = readme.read_text(encoding="utf-8")
        for doc in sorted(base.glob("*.md")):
            if doc.name == "README.md":
                continue
            name = re.escape(doc.name)
            if not re.search(rf"(?<![\w.-]){name}(?![\w.-])", text):
                missing.append(f"{folder}/{doc.name}")
    assert not missing, (
        f"{len(missing)} document(s) are not named in the README of their "
        "folder: add each file to that folder's README.md:\n  "
        + "\n  ".join(missing)
    )


def test_every_listed_path_exists() -> None:
    assert _INDEX.is_file(), f"{_INDEX_REL} is missing"
    stale = sorted({
        n for n in _named()
        if _is_repo_path(n) and not (_ROOT / n.rstrip("/")).exists()
    })
    assert not stale, (
        f"{len(stale)} path(s) named in {_INDEX_REL} do not exist "
        "(remove or fix the entry):\n  " + "\n  ".join(stale)
    )


def test_index_is_linked_from_the_entry_documents() -> None:
    entries = ("README.md", "AGENTS.md", ".claude/CLAUDE.md")
    unlinked = [
        e for e in entries
        if _INDEX_REL not in (_ROOT / e).read_text(encoding="utf-8")
    ]
    assert not unlinked, (
        f"These documents must mention `{_INDEX_REL}`: " + ", ".join(unlinked)
    )
