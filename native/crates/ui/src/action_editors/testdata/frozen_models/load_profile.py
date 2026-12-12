# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""Load Profile's editor (UI side; registered by gremlin.ui.action_models)."""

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


class LoadProfileModel(ActionModel):
    fileChanged = QtCore.Signal()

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
            + QtCore.QFile("core_plugins:load_profile/LoadProfileAction.qml").fileName()
        )

    def _action_behavior(self) -> str:
        return self._binding_model.get_action_model_by_sidx(
            self._parent_sequence_index.index
        ).actionBehavior

    def _get_profile_filename(self) -> str:
        return self._data.profile_filename

    def _set_profile_filename(self, value: str) -> None:
        if str(value) == self._data.profile_filename:
            return
        self._data.profile_filename = str(value)
        self.fileChanged.emit()

    profile_filename = QtCore.Property(
        str, fget=_get_profile_filename, fset=_set_profile_filename, notify=fileChanged
    )


model = LoadProfileModel
