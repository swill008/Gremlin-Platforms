# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""Dual Axis Deadzone's editor (UI side; registered by
gremlin.ui.action_models).

The editor model is Rust (`DualAxisDeadzoneModel` in the Rust UI module; the
rules are in native/crates/ui/src/action_editors/axis_pair.rs and simple.rs).
This is the data's side: what the axis pair editors share
(gremlin/ui/axis_pair_view.py)."""

from __future__ import annotations

from PySide6 import QtCore

from action_plugins.dual_axis_deadzone import DualAxisDeadzoneData
from gremlin.ui import axis_pair_view, rust_action_editors
from gremlin.ui.rust_action_editors import _Record


def _qml_path(_rec: _Record) -> str:
    return (
        "file:///"
        + QtCore.QFile(
            "core_plugins:dual_axis_deadzone/DualAxisDeadzoneAction.qml"
        ).fileName()
    )


rust_action_editors.register_tag(
    "dual-axis-deadzone",
    {
        "qml_path": _qml_path,
        **axis_pair_view.calls(DualAxisDeadzoneData, ("axis1", "axis2")),
    },
)

model = rust_action_editors.RustModel("dual-axis-deadzone", "DualAxisDeadzoneModel")
