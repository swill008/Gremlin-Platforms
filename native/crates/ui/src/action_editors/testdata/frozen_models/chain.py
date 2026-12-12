# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""Chain's editor (UI side; registered by gremlin.ui.action_models)."""

from __future__ import annotations

from typing import TYPE_CHECKING

from PySide6 import QtCore

from gremlin.edits import note_edit
from gremlin.error import GremlinError
from gremlin.ui.action_model import (
    ActionModel,
    SequenceIndex,
)

if TYPE_CHECKING:
    from gremlin.base_classes import AbstractActionData
    from gremlin.ui.profile import InputItemBindingModel


class ChainModel(ActionModel):
    # Signal emitted when the description variable's content changes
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
            "file:///" + QtCore.QFile("core_plugins:chain/ChainAction.qml").fileName()
        )

    @QtCore.Property(int, notify=changed)
    def chainCount(self) -> int:
        return len(self._data.chain_sequences)

    @QtCore.Slot()
    def addSequence(self) -> None:
        self._data.chain_sequences.append([])
        note_edit()
        self.changed.emit()

    @QtCore.Slot(int)
    def removeSequence(self, index: int) -> None:
        if index < 0 or index >= len(self._data.chain_sequences):
            raise GremlinError(f"Index {index} invalid as chain container")

        removed = self._data.chain_sequences.pop(index)
        note_edit()
        # Its actions leave the profile unless another input uses them (the
        # one removal rule, 05 Q12).
        self.library.release(removed)
        self.changed.emit()
        self._binding_model.sync_data()

    def _action_behavior(self) -> str:
        return self._binding_model.get_action_model_by_sidx(
            self._parent_sequence_index.index
        ).actionBehavior

    def _get_timeout(self) -> float:
        return self._data.timeout

    def _set_timeout(self, value: float) -> None:
        if value != self._data.timeout:
            self._data.timeout = value
            self.changed.emit()

    timeout = QtCore.Property(
        type=float, fget=_get_timeout, fset=_set_timeout, notify=changed
    )


model = ChainModel
