# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""A ListView `section.delegate` handler must defer its work.

Qt deletes a section delegate the moment the view's sections change, so a
signal handler inside it that changes the model (or anything the sections
depend on) destroys the object whose handler is still running, and Qt aborts
with qFatal "Object destroyed while one of its QML signal handlers is in
progress" (the Elite window crash, 2026-12-20; proof and rule in
claude/audits/2026-12-20-delegate-handler-crash-scan/README.md).

Rule: every signal handler (onClicked, onPressed, onToggled, Keys.on...Pressed,
...) inside a `section.delegate` component that calls anything must do it
through `Qt.callLater(...)`. Static scan of the .qml files; no Qt."""

from __future__ import annotations

import re
from pathlib import Path

import pytest

ROOT = Path(__file__).resolve().parents[2]
QML_DIRS = ("qml", "theme", "action_plugins", "plugins")

RULE = (
    "a handler inside a ListView section.delegate must not change the model "
    "directly (Qt deletes section delegates at once, qFatal 'Object destroyed "
    "while one of its QML signal handlers is in progress'); defer it with "
    "Qt.callLater(...). See claude/audits/2026-12-20-delegate-handler-crash-scan"
)

_HANDLER = re.compile(r"(?<![\w.])((?:Keys\.)?on[A-Z]\w*)\s*:")
_CALL = re.compile(r"[A-Za-z_][\w.]*\s*\(")


def _qml_files() -> list[Path]:
    out: list[Path] = []
    for d in QML_DIRS:
        base = ROOT / d
        if base.is_dir():
            out.extend(sorted(base.rglob("*.qml")))
    return out


def _blank_comments_and_strings(text: str) -> str:
    """Same length as `text`; comments and string contents become spaces
    (newlines kept), so braces and offsets in them cannot confuse the scan."""
    out = list(text)
    i, n = 0, len(text)
    while i < n:
        c = text[i]
        if text.startswith("//", i):
            while i < n and text[i] != "\n":
                out[i] = " "
                i += 1
        elif text.startswith("/*", i):
            end = text.find("*/", i + 2)
            end = n if end < 0 else end + 2
            for k in range(i, end):
                if text[k] != "\n":
                    out[k] = " "
            i = end
        elif c in "\"'`":
            j = i + 1
            while j < n and text[j] != c and text[j] != "\n":
                j += 2 if text[j] == "\\" else 1
            for k in range(i + 1, min(j, n)):
                out[k] = " "
            i = j + 1
        else:
            i += 1
    return "".join(out)


def _match_brace(text: str, open_at: int) -> int:
    depth = 0
    for i in range(open_at, len(text)):
        if text[i] == "{":
            depth += 1
        elif text[i] == "}":
            depth -= 1
            if depth == 0:
                return i
    return len(text)


def _handler_body(text: str, start: int, limit: int) -> tuple[int, int]:
    """Span of the handler's code after its colon: a `{...}` block (also after
    `function (args)`), else the rest of the line."""
    m = re.compile(r"\s*(?:function\s*\w*\s*\([^)]*\)\s*)?").match(text, start, limit)
    s = m.end() if m else start
    if s < limit and text[s] == "{":
        return s, _match_brace(text, s) + 1
    eol = text.find("\n", s)
    return s, limit if eol < 0 or eol > limit else eol


def check_file(path: Path) -> list[str]:
    """Rule violations in one .qml file, as 'file:line: handler ...' strings."""
    raw = path.read_text(encoding="utf-8", errors="replace")
    text = _blank_comments_and_strings(raw)
    bad: list[str] = []
    for sd in re.finditer(r"\bsection\.delegate\s*:", text):
        brace = text.find("{", sd.end())
        if brace < 0:
            continue
        end = _match_brace(text, brace)
        for h in _HANDLER.finditer(text, brace, end):
            s, e = _handler_body(text, h.end(), end)
            body = text[s:e]
            if _CALL.search(body) and "Qt.callLater(" not in body:
                line = raw.count("\n", 0, h.start()) + 1
                bad.append(
                    f"{path}:{line}: handler {h.group(1)} in a section.delegate "
                    f"calls without Qt.callLater. Rule: {RULE}"
                )
    return bad


def test_scan_finds_the_known_section_delegates() -> None:
    """The scan is not vacuous: the three known section delegates are seen."""
    found = {
        p.name
        for p in _qml_files()
        if "section.delegate" in p.read_text(encoding="utf-8", errors="replace")
    }
    # The Elite commands list and the Library list (to-do 224 moved them out of
    # the Elite Main.qml and WindowDeviceLibrary.qml).
    assert {"CommandList.qml", "DialogHistory.qml", "LibraryListPane.qml"} <= found


def test_checker_flags_an_undeferred_handler(tmp_path: Path) -> None:
    f = tmp_path / "Bad.qml"
    f.write_text(
        "ListView {\n section.delegate: Rectangle {\n  MouseArea {\n"
        "   onClicked: function (m) {\n    if (m.x) { _root.toggle(1) }\n"
        "   }\n  }\n }\n}\n",
        encoding="utf-8",
    )
    assert len(check_file(f)) == 1
    g = tmp_path / "Good.qml"
    g.write_text(
        "ListView {\n section.delegate: Rectangle {\n"
        "  Keys.onSpacePressed: Qt.callLater(_root.toggle, 1)\n }\n}\n",
        encoding="utf-8",
    )
    assert check_file(g) == []


@pytest.mark.parametrize(
    "path", _qml_files(), ids=lambda p: p.relative_to(ROOT).as_posix()
)  # noqa: E501
def test_section_delegate_handlers_defer(path: Path) -> None:
    bad = check_file(path)
    assert not bad, "\n".join(bad)
