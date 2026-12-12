# -*- coding: utf-8; -*-
# SPDX-License-Identifier: GPL-3.0-only

"""Test helper: what tests read of a Response Curve editor that is not a Qt
property of the Rust model (native/crates/ui/src/action_editor_models.rs).
The editor itself (`ResponseCurveModel(...)`, `.detached(data, parent)`)
reads like the old Python model through gremlin.ui.rust_action_editors.
RustEditor: Qt properties, slots and signals by name, `action_data`."""

from __future__ import annotations

from PySide6 import QtCore

from gremlin import rust_ui
from gremlin.ui.rust_action_editors import RustEditor, editor_of


def widget_size(editor: RustEditor) -> int:
    """The editor's `widget_size` (the Python model's attribute)."""
    return int(rust_ui.load().rc_widget_size(editor.handle))


def editor(qobject: QtCore.QObject | None) -> RustEditor | None:
    """The editor behind a model QObject a Qt property gave (the Sensitivity
    window's normalCurveEditor ...), read like the old Python model."""
    return editor_of(qobject)
