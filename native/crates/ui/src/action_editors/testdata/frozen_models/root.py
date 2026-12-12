# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""Root's editor (UI side; registered by gremlin.ui.action_models)."""

from __future__ import annotations

from typing import TYPE_CHECKING

from PySide6 import QtCore

from gremlin.ui.action_model import ActionModel

if TYPE_CHECKING:
    from gremlin.base_classes import AbstractActionData
    from gremlin.ui.action_model import SequenceIndex
    from gremlin.ui.profile import InputItemBindingModel


class RootModel(ActionModel):
    def __init__(
        self,
        data: AbstractActionData,
        binding_model: InputItemBindingModel,
        action_index: SequenceIndex,
        parent_index: SequenceIndex,
        parent: QtCore.QObject,
    ) -> None:
        super().__init__(data, binding_model, action_index, parent_index, parent)

    def _qml_path_impl(self) -> str:
        # No editor of its own: the pane shows a binding's root through
        # qml/RootActionNode.qml, and only children load a qmlPath.
        return ""

    def _action_behavior(self) -> str:
        return self._binding_model.behavior


model = RootModel
