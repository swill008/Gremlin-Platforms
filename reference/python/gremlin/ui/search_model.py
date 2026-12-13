# -*- coding: utf-8; -*-
# SPDX-License-Identifier: GPL-3.0-only

"""What the Search window still needs from Python (D-01-SEARCH-INDEX, layer 3).
The window's model is Rust's (SearchModel, native/crates/ui search_model.rs;
its rules are search_window.rs). Python keeps the facts only the program has:
how a search row crosses to it (ROW_FIELDS, _qml), the remembered state's
store and the clipboard (Health's Copy as text uses it too). The backend that
answers the model is gremlin.ui.rust_install._SearchBackend."""

from __future__ import annotations

import logging

from PySide6 import QtCore, QtGui

log = logging.getLogger("system")

# The remembered state's name in window_placement's tool-row store.
STATE_NAME = "search"

# The SearchRow fields shown as roles (camelCase), in contract order: (field, role).
ROW_FIELDS = (
    ("source", "source"),
    ("source_name", "sourceName"),
    ("source_path", "sourcePath"),
    ("device_guid", "deviceGuid"),
    ("device_name", "deviceName"),
    ("mode", "mode"),
    ("input_type", "inputType"),
    ("input_id", "inputId"),
    ("input_label", "inputLabel"),
    ("custom_name", "customName"),
    ("action_tag", "actionTag"),
    ("action_name", "actionName"),
    ("text", "text"),
    ("targets", "targets"),
    ("target_keys", "targetKeys"),
    ("role", "role"),
    ("binding_index", "bindingIndex"),
    ("path", "path"),
    ("kinds", "kinds"),
    ("notes", "notes"),
    ("inherited_from", "inheritedFrom"),
)
# Values for fields a row may not carry.
_FIELD_DEFAULTS: dict[str, object] = {"notes": (), "inherited_from": ""}


def _qml(value: object) -> object:
    """A SearchRow value for QML: tuples and sets as lists, enums as values."""
    if isinstance(value, (tuple, list)):
        return [_qml(item) for item in value]
    if isinstance(value, (set, frozenset)):
        return sorted(str(item) for item in value)
    if hasattr(value, "value") and value.__class__.__module__ != "builtins":
        try:
            return _qml(value.value)  # type: ignore[attr-defined]
        except Exception:  # noqa: BLE001 - not an enum after all
            return str(value)
    if value is None or isinstance(value, (bool, int, float, str)):
        return value
    return str(value)


def _set_clipboard(text: str) -> None:
    """Text on the clipboard: only in a GUI application, on its thread
    (the clipboard is a main-thread object). Tests replace this: the real
    clipboard is the user's and setText crashed full runs (conftest's
    _no_real_clipboard)."""
    app = QtGui.QGuiApplication.instance()
    if not isinstance(app, QtGui.QGuiApplication):
        return
    if QtCore.QThread.currentThread() is not app.thread():
        log.warning("Search: Copy as text ignored off the main thread")
        return
    board = QtGui.QGuiApplication.clipboard()
    if board is not None:
        board.setText(text)


def _settings_load() -> dict:
    from gremlin.ui import window_placement

    try:
        return dict(window_placement.tool_row_state(STATE_NAME))
    except Exception:  # noqa: BLE001 - no settings store (early start-up)
        return {}


def _settings_save(state: dict) -> None:
    from gremlin.ui import window_placement

    try:
        window_placement.save_tool_row_state(STATE_NAME, state)
    except Exception:  # noqa: BLE001 - no settings store (early start-up)
        log.debug("Search: could not save its state", exc_info=True)
