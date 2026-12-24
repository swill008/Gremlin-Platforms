# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""01 S272, 16 S148: Open on a "Loop without a Wait box" line in Health opens the Binding
Flow Editor at that control; every other line keeps opening its binding page. A source check
of qml/DialogHealth.qml (SHELL writes Main.openBindingFlowEditor; E2E opens it for real).

Fails on old code: Open always called goToSearchRow."""

from __future__ import annotations

import re
from pathlib import Path

_QML = Path(__file__).resolve().parents[2] / "qml" / "DialogHealth.qml"


def _open_function() -> str:
    text = _QML.read_text(encoding="utf-8")
    start = text.index("    function open(index) {")
    return text[start : text.index("    function tell(", start)]


def test_open_on_a_loop_line_calls_open_binding_flow_editor() -> None:
    body = _open_function()
    call = re.search(r"main\.openBindingFlowEditor\((.*?)\)\s*return", body, re.S)
    assert call, "Open on a loop line must call Main.openBindingFlowEditor"
    arguments = [a.strip() for a in re.split(r",\s*\n", call.group(1))]
    assert len(arguments) == 3, "device, control, mode"
    assert "device_guid" in arguments[0]
    assert "input_type" in arguments[1] and "input_id" in arguments[1]
    assert "mode" in arguments[2]
    assert "_isLoopLine(index)" in body[: call.start()]


def test_other_lines_still_open_their_binding_page() -> None:
    body = _open_function()
    assert body.index("openBindingFlowEditor") < body.index("main.goToSearchRow(row)")


def test_change_target_is_not_offered_on_a_loop_line() -> None:
    text = _QML.read_text(encoding="utf-8")
    action = text[text.index('id: "health.changeTarget"') :][:400]
    assert "_isLoopLine" in action
