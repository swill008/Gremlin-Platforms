# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""Hat Buttons' editor (UI side; registered by gremlin.ui.action_models)."""

from __future__ import annotations

import logging
from typing import TYPE_CHECKING

from PySide6 import QtCore

from gremlin.ui.action_model import (
    ActionModel,
    SequenceIndex,
)

if TYPE_CHECKING:
    from gremlin.base_classes import AbstractActionData
    from gremlin.ui.profile import InputItemBindingModel


class HatButtonsModel(ActionModel):
    # Signal emitted when the description variable's content changes
    changed = QtCore.Signal()

    name_lookup = {
        (4, 0): "North",
        (4, 1): "East",
        (4, 2): "South",
        (4, 3): "West",
        (8, 0): "North",
        (8, 1): "North-East",
        (8, 2): "East",
        (8, 3): "South-East",
        (8, 4): "South",
        (8, 5): "South-West",
        (8, 6): "West",
        (8, 7): "North-West",
    }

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
            + QtCore.QFile("core_plugins:hat_buttons/HatButtonsAction.qml").fileName()
        )

    def _action_behavior(self) -> str:
        return "button"

    @QtCore.Slot(int, result=str)
    def buttonName(self, index: int) -> str:
        key = (self._data.button_count, index)
        if key not in HatButtonsModel.name_lookup:
            logging.getLogger("system").warning(
                f"Invalid button name lookup in HatButtons: {key}"
            )
        return HatButtonsModel.name_lookup[key]

    def _get_button_count(self) -> int:
        return self._data.button_count

    def _set_button_count(self, count: int) -> None:
        if self._data.button_count != count:
            self._data.set_button_count(count)
            self.changed.emit()

    @QtCore.Slot(int, result=int)
    def actionsDroppedBy(self, count: int) -> int:
        return self._data.actions_dropped_by(count)

    buttonCount = QtCore.Property(
        type=int, fget=_get_button_count, fset=_set_button_count, notify=changed
    )


model = HatButtonsModel
