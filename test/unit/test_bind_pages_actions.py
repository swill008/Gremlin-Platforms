# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""13 S119, S127 (to-do 214, B2 BIND): every acting control of the binding pages and their
parts names its action (`actionId`) or says why it has none (`noAction`, three words or
more). A source scan, no Qt; the full guard is `action_guard.rs`."""

from __future__ import annotations

import re
from collections.abc import Iterator
from pathlib import Path

import pytest

QML = Path(__file__).resolve().parents[2] / "qml"
FILES = """DeviceBindingsPage LogicalPage KeyboardPage OscPage OscAddDialog OscDiscoveryTab
OscFeedbackEditor OscFeedbackSection OscImportDialog OscMonitorPanel OscOutputTab OscServerTab
OscSetupTabs WindowOscMonitor ControlFindBar ControlTree ListAppearancePanel PageAppearance
InputConfiguration InputItemBinding InputItemBindingConfigurationHeader InputListener
FoldingList""".split()
TYPES = (
    "Button|ToolButton|RoundButton|TabButton|IconButton|DangerButton|CheckBox|Switch|RadioButton"
    "|MenuItem|ThemedMenuItem|SmallButton"
)
START = re.compile(rf"(?<![\w.])({TYPES})\s*\{{")
ACT = re.compile(r"\bon(Clicked|Tapped|Pressed|DoubleClicked|Released)\b")
AREA = re.compile(r"(?<![\w.])(MouseArea|TapHandler)\s*\{")


def blocks(
    text: str, start: re.Pattern[str]
) -> Iterator[tuple[str, str, int]]:
    for m in start.finditer(text):
        depth, i = 1, m.end()
        while depth and i < len(text):
            depth += {"{": 1, "}": -1}.get(text[i], 0)
            i += 1
        yield m.group(1), text[m.end() : i - 1], text.count("\n", 0, m.start()) + 1


def own(body: str) -> str:
    """The element's own lines: nested { } blocks removed."""
    out, depth = [], 0
    for ch in body:
        if ch == "{":
            depth += 1
        elif ch == "}":
            depth -= 1
        elif depth == 0:
            out.append(ch)
    return "".join(out)


def named(body: str) -> bool:
    mine = own(body)
    if re.search(r"\bactionId\s*:\s*\S", mine) or re.search(
        r"\bcommand\s*:\s*\S", mine
    ):
        return True
    m = re.search(r'\bnoAction\s*:\s*"([^"]*)"', mine)
    return bool(m and len(m.group(1).split()) >= 3)


@pytest.mark.parametrize("name", FILES)
def test_acting_controls_name_their_action(name: str) -> None:
    text = re.sub(r"//[^\n]*", "", (QML / f"{name}.qml").read_text(encoding="utf-8"))
    missing = []
    for kind, body, line in blocks(text, START):
        if not named(body):
            missing.append(f"{name}.qml:{line} {kind}")
    for kind, body, line in blocks(text, AREA):
        # Inline component definitions name their action at the user.
        if ACT.search(own(body)) and not named(body):
            missing.append(f"{name}.qml:{line} {kind}")
    assert not missing, missing
