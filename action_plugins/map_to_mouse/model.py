# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""Map to Mouse's editor (UI side; registered by gremlin.ui.action_models).

The editor model is Rust (`MapToMouseModel` in the Rust UI module, table-driven:
native/crates/ui/src/action_editors/simple.rs); its fields are read from and
written to the action's data by gremlin.ui.rust_action_editors."""

from __future__ import annotations

from typing import Any

from PySide6 import QtCore

from gremlin.types import MouseButton
from gremlin.ui import rust_action_editors


def _button_names(_rec: object, events: list[dict[str, Any]]) -> list[str]:
    """The recorded events (the listener's plain maps) as the names of their
    mouse buttons, which the editor's rules take."""
    return [MouseButton(event["identifier"][0]).name for event in events]


def _qml_path(_rec: object) -> str:
    return (
        "file:///"
        + QtCore.QFile("core_plugins:map_to_mouse/MapToMouseAction.qml").fileName()
    )


rust_action_editors.register_tag(
    "map-to-mouse", {"qml_path": _qml_path, "buttonNames": _button_names}
)

MapToMouseModel = rust_action_editors.RustModel("map-to-mouse", "MapToMouseModel")

model = MapToMouseModel
