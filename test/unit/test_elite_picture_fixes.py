# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""The Elite window matches the user's approved pictures (15 S15, S50; 2026-12-21).

Static guards on the plugin's QML (the live window is checked by test/parity_ui): the picked
command tab has a blue underline, and the Properties hint says "Elite's file keeps its own name."
"""

from __future__ import annotations

from pathlib import Path

UI = Path(__file__).resolve().parents[2] / "plugins" / "elite-dangerous" / "ui"


def test_the_picked_command_tab_has_a_blue_underline():
    # Fails on the old code: the tab buttons had no background, so no underline.
    text = (UI / "TabRow.qml").read_text(encoding="utf-8")
    assert "eliteTabUnderline" in text
    assert "parent.checked" in text
    assert "color: Style.accent" in text


def test_the_properties_hint_uses_the_pictures_wording():
    # Fails on the old code: "Elite's files keep their own names."
    text = (UI / "KeybindsProperties.qml").read_text(encoding="utf-8")
    assert "Elite's file keeps its own name." in text
    assert "keep their own names" not in text
