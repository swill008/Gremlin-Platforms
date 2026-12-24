# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""The What's New banner and the Condition form's comparator picker (W2-SYNC C cleanup 12, 13).

The Qt Quick Test runner cannot load ConditionAction.qml (it needs the program's
ConditionModel and the compact controls), so its picker rule is read from the
source; the banner's intro is shown by test/qml/gremlin_style/tst_whats_new_banner.qml.

Spec: none (test-only).
"""

from __future__ import annotations

import pathlib

_ROOT = pathlib.Path(__file__).resolve().parents[2]


def _text(path: str) -> str:
    return (_ROOT / path).read_text(encoding="utf-8-sig")


def test_the_comparator_picker_shows_only_when_there_is_a_choice() -> None:
    """A typed box has one kind: no picker (an untyped box offers range, pressed, direction)."""
    form = _text("action_plugins/condition/ConditionAction.qml")
    start = form.index('objectName: "condition" + index + "ComparatorKind"')
    head = form[start : start + 200]
    assert "visible: modelData.comparatorKinds.length > 1" in head


def test_the_banner_commands_read_visible_not_shown() -> None:
    """main.whatsNewBanner.open and .dismiss are on offer while the banner IS visible: a
    banner held back by the update window is not (CHECK-SYNC-SHELL nit 6)."""
    commands = _text("qml/main_commands.js")
    for name in ("open", "dismiss"):
        row = commands[commands.index(f'id: "main.whatsNewBanner.{name}"') :]
        row = row[: row.index("run:")]
        assert "_whatsNewBanner.visible" in row
        assert "shown" not in row.replace("is not showing", "")


def test_the_banner_plays_its_intro_when_it_shows() -> None:
    banner = _text("qml/WhatsNewBanner.qml")
    play = banner[banner.index("function _playIn()") :]
    play = play[: play.index("}")]
    assert "!visible" in play and "!shown" not in play
