# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""Map to Keyboard's editor (UI side; registered by gremlin.ui.action_models).

The editor model is Rust (`MapToKeyboardModel` in the Rust UI module; the rules
are in native/crates/ui/src/action_editors/map_to_keyboard.rs). This is the
data's side: the keys the action holds, the key table's answer for a recorded
scan code, and writing the new keys."""

from __future__ import annotations

from PySide6 import QtCore

from action_plugins.map_to_keyboard import MapToKeyboardData
from gremlin import keyboard
from gremlin.ui import rust_action_editors
from gremlin.ui.rust_action_editors import _Record


def _data(rec: _Record) -> MapToKeyboardData:
    data = rec.data
    assert isinstance(data, MapToKeyboardData)
    return data


def _keys(rec: _Record) -> list[str]:
    return [key.name for key in _data(rec).keys]


def _key_of(code: list) -> keyboard.Key:
    """The key of a recorded input's (scan code, extended flag; the flag may
    be 0/1, as the listener's plain maps give it)."""
    return keyboard.key_from_code(code[0], bool(code[1]))


def _resolve(rec: _Record, codes: list) -> dict:
    """The keys now held and what the key table makes of each recorded code
    (its name and whether it is a modifier)."""
    resolved = [_key_of(code) for code in codes]
    return {
        "keys": _keys(rec),
        "resolved": [[key.name, key in keyboard.modifier_keys()] for key in resolved],
    }


def _write(rec: _Record, codes: list) -> None:
    """`data.keys = ...`: an assignment, which counts the edit when the keys
    differ."""
    _data(rec).keys = [_key_of(code) for code in codes]


def _qml_path(_rec: _Record) -> str:
    return (
        "file:///"
        + QtCore.QFile(
            "core_plugins:map_to_keyboard/MapToKeyboardAction.qml"
        ).fileName()
    )


rust_action_editors.register_tag(
    "map-to-keyboard",
    {
        "qml_path": _qml_path,
        "kb_keys": _keys,
        "kb_resolve": _resolve,
        "kb_write": _write,
    },
)

model = rust_action_editors.RustModel("map-to-keyboard", "MapToKeyboardModel")
