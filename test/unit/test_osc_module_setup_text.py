# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""OSC's Module Setup has no claim boxes and says where to add inputs (03 S42a), the
Trace tab's hint names OSC (01 S146), and the Home card size limits follow the UI scale
(03 S83).

These read the QML text: the checked pieces are plain declarations."""

from __future__ import annotations

from pathlib import Path

_QML = Path(__file__).resolve().parents[2] / "qml"


def _text(name: str) -> str:
    return (_QML / name).read_text(encoding="utf-8").replace("\r\n", "\n")


def test_the_osc_module_setup_hides_the_claim_boxes() -> None:
    text = _text("DialogConfigureModule.qml")
    box = text[text.index('actionId: "moduleSetup.claim"') - 200 :]
    box = box[: box.index("onClicked")]
    assert "visible: !_driver.isOsc" in box
    command = text[text.index('id: "moduleSetup.claim"') :]
    command = command[: command.index("run: function")]
    assert "!_driver.isOsc" in command


def test_the_osc_module_setup_with_no_inputs_points_to_the_osc_page() -> None:
    text = _text("DialogConfigureModule.qml")
    empty = text[text.index('objectName: "moduleNoControls"') :]
    empty = empty[: empty.index("}")]
    assert empty.index("_driver.isOsc") < empty.index("Press a key to add it.")
    assert '"Add inputs on the OSC page."' in empty


def test_the_trace_hint_names_osc() -> None:
    text = _text("LiveLogTraceList.qml")
    assert "OSC is followed only for the OSC areas that are selected." in text


def test_the_card_size_limits_follow_the_ui_scale() -> None:
    text = _text("StatusCard.qml")
    for name, value in (("minW", 220), ("maxW", 1080), ("minH", 140), ("maxH", 780)):
        assert f"readonly property int {name}: Style.dp({value})" in text
