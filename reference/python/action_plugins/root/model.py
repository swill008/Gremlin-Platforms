# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""Root's editor (UI side; registered by gremlin.ui.action_models).

The editor model is Rust (`RootModel` in the Rust UI module, table-driven:
native/crates/ui/src/action_editors/simple.rs); its fields are read from and
written to the action's data by gremlin.ui.rust_action_editors."""

from __future__ import annotations

from gremlin.ui import rust_action_editors


def _qml_path(_rec: object) -> str:
    # No editor of its own: the pane shows a binding's root through
    # qml/RootActionNode.qml, and only children load a qmlPath.
    return ""


rust_action_editors.register_tag(
    "root", {"qml_path": _qml_path, "behavior": lambda rec: rec.binding.behavior}
)

RootModel = rust_action_editors.RustModel("root", "RootModel")

model = RootModel
