# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""The main window is made hidden (01 S79, S194; START-FLASH, user 2026-12-22
"approved as recommended"): Main.qml's root window has `visible: false`, so Qt
never shows it at its automatic place before the saved place is restored; the
start shows it once (start_steps.rs `show_main_window`), and nothing in
Main.qml shows it. Fails on the old code (`visible: true`).
"""

from __future__ import annotations

import pathlib
import re

_ROOT = pathlib.Path(__file__).resolve().parents[2]
_MAIN = (_ROOT / "qml" / "Main.qml").read_text(encoding="utf-8")


def _root_window_body() -> str:
    """The root ApplicationWindow's own lines (depth 1), child objects left out."""
    start = _MAIN.index("ApplicationWindow {")
    depth = 0
    own: list[str] = []
    for line in _MAIN[start:].splitlines():
        if depth == 1:
            own.append(line)
        depth += line.count("{") - line.count("}")
        if depth == 0 and own:
            break
    return "\n".join(own)


def test_the_root_window_is_made_hidden() -> None:
    body = _root_window_body()
    visible = re.findall(r"^\s*visible\s*:\s*(\S+)", body, re.MULTILINE)
    assert visible == ["false"], visible


def test_main_qml_never_shows_its_window_itself() -> None:
    for call in ("_root.show()", "_root.showNormal()", "_root.showMaximized()",
                 "_root.visible = true"):
        assert call not in _MAIN, call
    # The place is still restored while the window is hidden, as Main.qml loads.
    assert "_windowPlacement.restore(_root)" in _MAIN
