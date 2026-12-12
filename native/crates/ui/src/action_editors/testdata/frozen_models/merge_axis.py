# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""Merge Axis's editor (UI side; registered by gremlin.ui.action_models)."""

from __future__ import annotations

from typing import TYPE_CHECKING

# The frozen copy of gremlin/ui/axis_pair_view.py, next to this file.
import frozen_axis_pair_view as axis_pair_view
from frozen_axis_pair_view import AxisView
from PySide6 import QtCore

from action_plugins.axis_pair import AxisRef
from action_plugins.merge_axis import MergeAxisData, MergeOperation
from gremlin.ui.action_model import (
    ActionModel,
    SequenceIndex,
)
from gremlin.ui.profile import (
    LabelValueSelectionModel,
    reuse_or_replace_selection_model,
)
from test.unit.frozen_input_identifier import InputIdentifier

if TYPE_CHECKING:
    from gremlin.base_classes import AbstractActionData
    from gremlin.ui.profile import InputItemBindingModel


class MergeAxisModel(ActionModel):
    modelChanged = QtCore.Signal()

    def __init__(
        self,
        data: AbstractActionData,
        binding_model: InputItemBindingModel,
        action_index: SequenceIndex,
        parent_index: SequenceIndex,
        parent: QtCore.QObject,
    ) -> None:
        super().__init__(data, binding_model, action_index, parent_index, parent)
        self._axis_views = {1: AxisView(self), 2: AxisView(self)}
        # The lists handed to QML, reused while their entries stay the same.
        self._operation_list: LabelValueSelectionModel | None = None
        self._merge_action_list: LabelValueSelectionModel | None = None

    def _qml_path_impl(self) -> str:
        return (
            "file:///"
            + QtCore.QFile("core_plugins:merge_axis/MergeAxisAction.qml").fileName()
        )

    def _action_behavior(self) -> str:
        return self._binding_model.get_action_model_by_sidx(
            self._parent_sequence_index.index
        ).actionBehavior

    @QtCore.Property(LabelValueSelectionModel, notify=modelChanged)
    def operationList(self) -> LabelValueSelectionModel:
        """Returns the list of all valid operation names.

        Returns:
            List of valid operation names
        """
        # Shown as words, in alphabetical order; the values are the stored names.
        operations = sorted(MergeOperation, key=MergeOperation.to_display)
        labels = [MergeOperation.to_display(o) for o in operations]
        values = [MergeOperation.to_string(o) for o in operations]
        self._operation_list = reuse_or_replace_selection_model(
            self._operation_list, labels, values, self
        )
        return self._operation_list

    @QtCore.Property(LabelValueSelectionModel, notify=modelChanged)
    def mergeActionList(self) -> LabelValueSelectionModel:
        self._merge_action_list = axis_pair_view.pick_list(
            self, MergeAxisData, self._merge_action_list
        )
        return self._merge_action_list

    def _get_label(self) -> str:
        return self._data.label

    def _set_label(self, label: str) -> None:
        if label != self._data.label:
            self._data.label = label
            self.modelChanged.emit()

    def _get_merge_action(self) -> str:
        """Returns the UUID of the merge action being configured.

        Returns:
            string representation of an action UUID
        """
        return str(self._data.id)

    def _set_merge_action(self, uuid_str: str) -> None:
        """Shows the merge action with that id (string UUID) here."""
        axis_pair_view.switch_instance(self, uuid_str, ("axis_in1", "axis_in2"))

    def _get_axis(self, idx: int) -> InputIdentifier:
        return self._axis_views[idx].show(
            self._data.axis_in1 if idx == 1 else self._data.axis_in2
        )

    def _set_axis(self, idx: int, value: InputIdentifier) -> None:
        # A copy: the page's current input changes after this.
        name = "axis_in1" if idx == 1 else "axis_in2"
        if value != getattr(self._data, name):
            setattr(self._data, name, AxisRef.of(value))
            self.modelChanged.emit()

    def _get_operation(self) -> str:
        return MergeOperation.to_string(self._data.operation)

    def _set_operation(self, value: str) -> None:
        operation = MergeOperation.to_enum(value)
        if operation != self._data.operation:
            self._data.operation = operation
            self.modelChanged.emit()

    @QtCore.Slot()
    def newMergeAxis(self) -> None:
        # Always a new one ("+"), added by the library.
        action = axis_pair_view.new_instance(self, MergeAxisData)
        if action is not None:
            # The new one is the one shown (as picking it from the list).
            self._set_merge_action(str(action.id))

    label = QtCore.Property(str, fget=_get_label, fset=_set_label, notify=modelChanged)

    mergeAction = QtCore.Property(
        str, fget=_get_merge_action, fset=_set_merge_action, notify=modelChanged
    )

    firstAxis = QtCore.Property(
        QtCore.QObject,
        fget=lambda c: MergeAxisModel._get_axis(c, 1),
        fset=lambda c, x: MergeAxisModel._set_axis(c, 1, x),
        notify=modelChanged,
    )

    secondAxis = QtCore.Property(
        QtCore.QObject,
        fget=lambda c: MergeAxisModel._get_axis(c, 2),
        fset=lambda c, x: MergeAxisModel._set_axis(c, 2, x),
        notify=modelChanged,
    )

    operation = QtCore.Property(
        str, fget=_get_operation, fset=_set_operation, notify=modelChanged
    )


model = MergeAxisModel
