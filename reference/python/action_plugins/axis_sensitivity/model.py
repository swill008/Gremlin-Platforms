# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""Axis Sensitivity's editor (UI side; registered by gremlin.ui.action_models).

The editor model is Rust (`AxisSensitivityModel` in the Rust UI module, table-driven:
native/crates/ui/src/action_editors/simple.rs); its fields are read from and
written to the action's data by gremlin.ui.rust_action_editors."""

from __future__ import annotations

from PySide6 import QtCore

from gremlin.ui import rust_action_editors

# Points of graphValues, x = -1..1 (the Sensitivity window draws as many).
GRAPH_SAMPLES = 101


def _qml_path(_rec: object) -> str:
    return (
        "file:///"
        + QtCore.QFile(
            "core_plugins:axis_sensitivity/AxisSensitivityAction.qml"
        ).fileName()
    )


rust_action_editors.register_tag("axis-sensitivity", {"qml_path": _qml_path})

AxisSensitivityModel = rust_action_editors.RustModel(
    "axis-sensitivity", "AxisSensitivityModel"
)

model = AxisSensitivityModel
