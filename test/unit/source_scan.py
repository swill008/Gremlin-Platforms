# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""Reading Rust, QML and JavaScript source as text for the guard tests.

The guards in test_flow_names.py, test_removed_names.py and
test_no_old_layout_fixtures.py look for words in code. A word inside a comment
must not count (the comments say what was removed), and a `//` inside a string
(a URL) must not start a comment. `mask_comments` blanks the comments and keeps
every string and every line break, so a hit's line number is the file's.
No Qt is needed.
"""

from __future__ import annotations

import re
from collections.abc import Iterator
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]

_NEVER = ("target", "node_modules", ".git")
_RAW_START = re.compile(r'r(#*)"')


def mask_comments(text: str, language: str) -> str:
    """The text with every comment blanked out; language is "rust" or "js" (QML too)."""
    rust = language == "rust"
    out: list[str] = []
    i = 0
    n = len(text)
    while i < n:
        c = text[i]
        two = text[i : i + 2]
        if two == "//":
            end = text.find("\n", i)
            end = n if end < 0 else end
            out.append(" " * (end - i))
            i = end
        elif two == "/*":
            depth = 1
            j = i + 2
            while j < n and depth:
                if rust and text[j : j + 2] == "/*":
                    depth += 1
                    j += 2
                elif text[j : j + 2] == "*/":
                    depth -= 1
                    j += 2
                else:
                    j += 1
            out.append(re.sub(r"[^\n]", " ", text[i:j]))
            i = j
        elif (
            rust
            and c == "r"
            and (m := _RAW_START.match(text, i))
            and (i == 0 or not (text[i - 1].isalnum() or text[i - 1] == "_"))
        ):
            close = '"' + m.group(1)
            end = text.find(close, m.end())
            end = n if end < 0 else end + len(close)
            out.append(text[i:end])
            i = end
        elif c == '"' or (not rust and c in "'`"):
            j = i + 1
            while j < n and text[j] != c:
                j += 2 if text[j] == "\\" else 1
            out.append(text[i : j + 1])
            i = j + 1
        elif rust and c == "'":
            # A character literal ('"', '\n', 'x') or a lifetime ('a).
            m = re.match(r"'(?:\\.[^']*|[^\\'])'", text[i:])
            if m:
                out.append(m.group(0))
                i += len(m.group(0))
            else:
                out.append(c)
                i += 1
        else:
            out.append(c)
            i += 1
    return "".join(out)


def string_literals(masked: str) -> Iterator[tuple[int, str]]:
    """(line, body) of each double-quoted literal in comment-masked source."""
    for m in re.finditer(r'"((?:[^"\\]|\\.)*)"', masked, re.DOTALL):
        yield masked.count("\n", 0, m.start()) + 1, m.group(1)


def line_of(text: str, offset: int) -> int:
    return text.count("\n", 0, offset) + 1


def files(folder: str, *suffixes: str, skip: tuple[str, ...] = ()) -> list[Path]:
    """Source files under a repository folder; `skip` names path parts to leave."""
    base = ROOT / folder
    if not base.is_dir():
        return []
    return sorted(
        p
        for p in base.rglob("*")
        if p.is_file()
        and p.suffix in suffixes
        and not any(
            part in skip or part in _NEVER for part in p.relative_to(ROOT).parts
        )
    )


def read(path: Path) -> str:
    return path.read_text(encoding="utf-8", errors="replace")


def rel(path: Path) -> str:
    return path.relative_to(ROOT).as_posix()
