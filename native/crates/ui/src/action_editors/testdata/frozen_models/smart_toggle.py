# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""Smart Toggle's editor (UI side; registered by gremlin.ui.action_models)."""

from __future__ import annotations

from typing import (
    TYPE_CHECKING,
)

from PySide6 import QtCore

from gremlin.base_classes import (
    AbstractActionData,
)
from gremlin.ui.action_model import ActionModel

if TYPE_CHECKING:
    from gremlin.ui.action_model import SequenceIndex
    from gremlin.ui.profile import InputItemBindingModel


class SmartToggleModel(ActionModel):
    changed = QtCore.Signal()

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
        return (
            "file:///"
            + QtCore.QFile("core_plugins:smart_toggle/SmartToggleAction.qml").fileName()
        )

    def _action_behavior(self) -> str:
        return self._binding_model.get_action_model_by_sidx(
            self._parent_sequence_index.index
        ).actionBehavior

    def _get_delay(self) -> float:
        return self._data.delay

    def _set_delay(self, value: float) -> None:
        if self._data.delay != value:
            self._data.delay = value
            self.changed.emit()

    delay = QtCore.Property(float, fget=_get_delay, fset=_set_delay, notify=changed)


model = SmartToggleModel
