# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""Play Sound's editor (UI side; registered by gremlin.ui.action_models).

The editor model is Rust (`PlaySoundModel` in the Rust UI module, table-driven:
native/crates/ui/src/action_editors/simple.rs); its fields are read from and
written to the action's data by gremlin.ui.rust_action_editors."""

from __future__ import annotations

from PySide6 import QtCore

from gremlin.ui import rust_action_editors


def _qml_path(_rec: object) -> str:
    return (
        "file:///"
        + QtCore.QFile("core_plugins:play_sound/PlaySoundAction.qml").fileName()
    )


rust_action_editors.register_tag("play-sound", {"qml_path": _qml_path})

PlaySoundModel = rust_action_editors.RustModel("play-sound", "PlaySoundModel")

model = PlaySoundModel
