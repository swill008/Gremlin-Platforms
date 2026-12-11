# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""Description's editor (UI side; registered by gremlin.ui.action_models)."""

from __future__ import annotations

from typing import TYPE_CHECKING

from PySide6 import QtCore

from gremlin.ui.action_model import (
    ActionModel,
    SequenceIndex,
)

if TYPE_CHECKING:
    from gremlin.base_classes import AbstractActionData
    from gremlin.ui.profile import InputItemBindingModel


class DescriptionModel(ActionModel):
    # Signal emitted when the description variable's content changes
    descriptionChanged = QtCore.Signal()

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
            + QtCore.QFile("core_plugins:description/DescriptionAction.qml").fileName()
        )

    def _action_behavior(self) -> str:
        return self._binding_model.get_action_model_by_sidx(
            self._parent_sequence_index.index
        ).actionBehavior

    def _get_description(self) -> str:
        return self._data.description

    def _set_description(self, value: str) -> None:
        if str(value) == self._data.description:
            return
        self._data.description = str(value)
        self.descriptionChanged.emit()

    description = QtCore.Property(
        str, fget=_get_description, fset=_set_description, notify=descriptionChanged
    )


model = DescriptionModel
