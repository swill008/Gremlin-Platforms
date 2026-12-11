# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""The editor of an action of a type this program doesn't have
(gremlin.unknown_action): a note, nothing to edit (04 Q7)."""

from __future__ import annotations

from PySide6 import QtCore

from gremlin.ui.action_model import ActionModel
from gremlin.unknown_action import unknown_note


class UnknownActionModel(ActionModel):
    """Editor of an unknown action: a note, nothing to edit."""

    def _qml_path_impl(self) -> str:
        return "file:///" + QtCore.QFile("qml:UnknownAction.qml").fileName()

    def _action_behavior(self) -> str:
        parent = self._binding_model.get_action_model_by_sidx(
            self._parent_sequence_index.index
        )
        return str(getattr(parent, "actionBehavior"))

    def _get_note(self) -> str:
        return unknown_note(str(getattr(self._data, "tag", "")))

    note = QtCore.Property(str, fget=_get_note, constant=True)
