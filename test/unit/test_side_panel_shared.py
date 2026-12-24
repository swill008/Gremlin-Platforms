# -*- coding: utf-8; -*-
# SPDX-License-Identifier: GPL-3.0-only

"""16 section 5 (Stage 1 contract question 5 a): the side panel and the shortcuts
window are shared, not copied. `qml/SidePanel.qml` is not worded for one editor,
the Device Mapping Editor still uses it as before, and the Binding Flow Editor
uses the same panel (no second copy). These read QML source; the panel's own
behaviour is `side_panel_smoke.py`. Fails today: the panel's header comment says it
is the Device Mapping Editor's and no other file uses it.
"""

from __future__ import annotations

import pathlib
import re

QML = pathlib.Path(__file__).resolve().parents[2] / "qml"
FLOW_EDITOR_FILES = sorted(
    p for p in QML.glob("*.qml") if re.match(r"(Window|Dialog)?(Binding)?Flow", p.name)
)


def test_side_panel_is_not_worded_for_one_editor() -> None:
    head = "\n".join(
        (QML / "SidePanel.qml").read_text(encoding="utf-8").splitlines()[:12]
    )
    assert "Device Mapping Editor" not in head


def test_the_device_mapping_editor_still_uses_the_shared_panel() -> None:
    for name in ("DeviceMapChipsSide.qml", "DeviceMapLayersSide.qml"):
        assert "SidePanel {" in (QML / name).read_text(encoding="utf-8"), name


def test_the_flow_editor_uses_the_shared_panel_not_a_copy() -> None:
    assert FLOW_EDITOR_FILES, "no qml/*Flow*.qml: the Binding Flow Editor is not there"
    text = "\n".join(p.read_text(encoding="utf-8") for p in FLOW_EDITOR_FILES)
    assert "SidePanel {" in text
    copies = [
        p.name for p in QML.glob("*Panel*.qml") if "Flow" in p.name and "Side" in p.name
    ]
    assert copies == [], copies
