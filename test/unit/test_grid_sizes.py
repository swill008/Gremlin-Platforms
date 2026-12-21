# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""Device map grid sizes go down to 1 (View > Grid > Size), and a map saved
with a size of 1 or 2 keeps it when it loads (sizes under 4 were dropped)."""

from __future__ import annotations

import pathlib
import re

_QML = pathlib.Path(__file__).parents[2] / "qml" / "DialogDeviceMappingEditor.qml"
_MENU_BAR = _QML.with_name("DeviceMapMenuBar.qml")
# The window's own actions (deviceMap.grid.size among them).
_ACTIONS = _QML.with_name("DeviceMapActionList.qml")


def test_size_menu_starts_at_one() -> None:
    actions = _ACTIONS.read_text(encoding="utf-8")
    bar = _MENU_BAR.read_text(encoding="utf-8")
    menu = bar[bar.index('title: "Size"') :]
    model = re.search(r"model: \[([\d, ]+)\]", menu)
    assert model, "View > Grid > Size has no list of sizes"
    # The item runs the declared deviceMap.grid.size action, whose run sets the size.
    assert '_editorWin.act("grid.size", {size: String(modelData)})' in menu
    assert 'setGridPref("gridSize", Number(args.size))' in actions
    sizes = [int(v) for v in model.group(1).split(",")]
    assert sizes[:3] == [1, 2, 4]


def test_a_saved_size_of_one_loads() -> None:
    qml = _QML.with_name("DeviceMapViewState.qml").read_text(encoding="utf-8")
    assert "if (ui.gridSize >= 1)" in qml
