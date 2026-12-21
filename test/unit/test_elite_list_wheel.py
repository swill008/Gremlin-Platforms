# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""Every scrolling list in the Elite window has a ListWheel (15-plugins S44).

The mouse wheel over a list must scroll only that list, never the window behind
it (user 2026-12-20: "the conflicts tab, the mouse still affects the scroll").
One shared piece, ui/ListWheel.qml, does it; the control API cannot send a
wheel, so this is a static guard: each ListView/Flickable/ScrollView in
plugins/elite-dangerous/ui/*.qml must have its own `ListWheel {` in the same
file, or carry a `ListWheel-exempt: <reason>` comment on its line."""

from __future__ import annotations

import re
from pathlib import Path

UI = Path(__file__).resolve().parents[2] / "plugins" / "elite-dangerous" / "ui"
SCROLLER = re.compile(r"^\s*(ListView|Flickable|ScrollView)\s*\{")


def _scrollers(path: Path) -> tuple[list[str], int]:
    lines = path.read_text(encoding="utf-8").splitlines()
    need = [
        f"{path.name}:{n + 1}"
        for n, line in enumerate(lines)
        if SCROLLER.match(line) and "ListWheel-exempt:" not in line
    ]
    have = sum(1 for line in lines if re.match(r"^\s*ListWheel\s*\{", line))
    return need, have


def test_listwheel_piece_exists_and_accepts_every_event():
    text = (UI / "ListWheel.qml").read_text(encoding="utf-8")
    assert "WheelHandler" in text and "ev.accepted = true" in text
    assert "Math.min(hi" in text and "originY" in text  # clamped, never leaks


def test_every_scrolling_list_in_the_elite_window_has_a_list_wheel():
    missing = []
    for path in sorted(UI.glob("*.qml")):
        if path.name == "ListWheel.qml":
            continue
        need, have = _scrollers(path)
        if len(need) > have:
            missing.append(f"{path.name}: {len(need)} scrolling views {need}, {have} ListWheel")
    assert not missing, "scrolling views without a ListWheel (S44): " + "; ".join(missing)
