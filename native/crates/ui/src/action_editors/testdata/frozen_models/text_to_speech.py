# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""Text to Speech's editor (UI side; registered by gremlin.ui.action_models)."""

from __future__ import annotations

from typing import (
    TYPE_CHECKING,
)

from PySide6 import QtCore

from gremlin.base_classes import (
    AbstractActionData,
)
from gremlin.ui.action_model import (
    ActionModel,
    SequenceIndex,
)

if TYPE_CHECKING:
    from gremlin.ui.profile import InputItemBindingModel


class TextToSpeechModel(ActionModel):
    textChanged = QtCore.Signal()
    queueModeChanged = QtCore.Signal()
    playbackRateChanged = QtCore.Signal()
    playbackVolumeChanged = QtCore.Signal()
    playbackPitchChanged = QtCore.Signal()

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
            + QtCore.QFile(
                "core_plugins:text_to_speech/TextToSpeechAction.qml"
            ).fileName()
        )

    def _action_behavior(self) -> str:
        return self._binding_model.get_action_model_by_sidx(
            self._parent_sequence_index.index
        ).actionBehavior

    def _get_text(self) -> str:
        return self._data.text

    def _set_text(self, value: str) -> None:
        if value != self._data.text:
            self._data.text = value
            self.textChanged.emit()

    def _get_queue_mode(self) -> str:
        return self._data.queue_mode

    def _set_queue_mode(self, value: str) -> None:
        if value != self._data.queue_mode:
            self._data.queue_mode = value
            self.queueModeChanged.emit()

    def _get_playback_rate(self) -> float:
        return self._data.playback_rate

    def _set_playback_rate(self, value: float) -> None:
        if value != self._data.playback_rate:
            self._data.playback_rate = value
            self.playbackRateChanged.emit()

    def _get_playback_volume(self) -> float:
        return self._data.playback_volume

    def _set_playback_volume(self, value: float) -> None:
        if value != self._data.playback_volume:
            self._data.playback_volume = value
            self.playbackVolumeChanged.emit()

    def _get_playback_pitch(self) -> float:
        return self._data.playback_pitch

    def _set_playback_pitch(self, value: float) -> None:
        if value != self._data.playback_pitch:
            self._data.playback_pitch = value
            self.playbackPitchChanged.emit()

    text = QtCore.Property(str, fget=_get_text, fset=_set_text, notify=textChanged)

    queueMode = QtCore.Property(
        str,
        fget=_get_queue_mode,
        fset=_set_queue_mode,
        notify=queueModeChanged,
    )

    playbackRate = QtCore.Property(
        float,
        fget=_get_playback_rate,
        fset=_set_playback_rate,
        notify=playbackRateChanged,
    )

    playbackVolume = QtCore.Property(
        float,
        fget=_get_playback_volume,
        fset=_set_playback_volume,
        notify=playbackVolumeChanged,
    )

    playbackPitch = QtCore.Property(
        float,
        fget=_get_playback_pitch,
        fset=_set_playback_pitch,
        notify=playbackPitchChanged,
    )


model = TextToSpeechModel
