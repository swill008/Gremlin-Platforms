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
