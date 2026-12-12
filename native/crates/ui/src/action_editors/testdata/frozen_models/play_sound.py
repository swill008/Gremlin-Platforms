# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""Play Sound's editor (UI side; registered by gremlin.ui.action_models)."""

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


class PlaySoundModel(ActionModel):
    soundFilenameChanged = QtCore.Signal()
    soundVolumeChanged = QtCore.Signal()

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
            + QtCore.QFile("core_plugins:play_sound/PlaySoundAction.qml").fileName()
        )

    def _action_behavior(self) -> str:
        return self._binding_model.get_action_model_by_sidx(
            self._parent_sequence_index.index
        ).actionBehavior

    def _get_sound_filename(self) -> str:
        return self._data.sound_filename

    def _set_sound_filename(self, value: str) -> None:
        if str(value) != self._data.sound_filename:
            self._data.sound_filename = str(value)
            self.soundFilenameChanged.emit()

    def _get_sound_volume(self) -> int:
        return self._data.sound_volume

    def _set_sound_volume(self, value: int) -> None:
        if value != self._data.sound_volume:
            self._data.sound_volume = value
            self.soundVolumeChanged.emit()

    soundFilename = QtCore.Property(
        str,
        fget=_get_sound_filename,
        fset=_set_sound_filename,
        notify=soundFilenameChanged,
    )

    soundVolume = QtCore.Property(
        int, fget=_get_sound_volume, fset=_set_sound_volume, notify=soundVolumeChanged
    )


model = PlaySoundModel
