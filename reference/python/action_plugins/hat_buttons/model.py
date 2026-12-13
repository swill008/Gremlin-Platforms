# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""Hat Buttons's editor (UI side; registered by gremlin.ui.action_models).

The editor model is Rust (`HatButtonsModel` in the Rust UI module, table-driven:
native/crates/ui/src/action_editors/simple.rs); its fields are read from and
written to the action's data by gremlin.ui.rust_action_editors."""

from __future__ import annotations

from typing import Any

from PySide6 import QtCore

from gremlin.ui import rust_action_editors


def _set_button_count(rec: Any, count: int) -> bool:  # noqa: ANN401
    """`buttonCount = count`: the data changes its directions with it."""
    if rec.data.button_count == count:
        return False
    rec.data.set_button_count(count)
    return True


def _qml_path(_rec: object) -> str:
    return (
        "file:///"
        + QtCore.QFile("core_plugins:hat_buttons/HatButtonsAction.qml").fileName()
    )


rust_action_editors.register_tag(
    "hat-buttons",
    {
        "qml_path": _qml_path,
        "behavior": lambda _rec: "button",
        "actionsDroppedBy": lambda rec, count: rec.data.actions_dropped_by(count),
        "setButtonCount": _set_button_count,
    },
)

HatButtonsModel = rust_action_editors.RustModel("hat-buttons", "HatButtonsModel")

model = HatButtonsModel
