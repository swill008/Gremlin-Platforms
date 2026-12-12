# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""Dual Axis Deadzone's editor (UI side; registered by
gremlin.ui.action_models)."""

from __future__ import annotations

from typing import TYPE_CHECKING

# The frozen copy of gremlin/ui/axis_pair_view.py, next to this file.
import frozen_axis_pair_view as axis_pair_view
from frozen_axis_pair_view import AxisView
from PySide6 import QtCore

from action_plugins.axis_pair import AxisRef
from action_plugins.dual_axis_deadzone import DualAxisDeadzoneData
from gremlin.ui.action_model import (
    ActionModel,
    SequenceIndex,
)
from gremlin.ui.profile import LabelValueSelectionModel
from test.unit.frozen_input_identifier import InputIdentifier

if TYPE_CHECKING:
    from gremlin.base_classes import AbstractActionData
    from gremlin.ui.profile import InputItemBindingModel


# Smallest gap kept between the inner and outer deadzone.
_MIN_GAP = 0.01


class DualAxisDeadzoneModel(ActionModel):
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
        # The list handed to QML, reused while its entries stay the same.
        self._deadzone_action_list: LabelValueSelectionModel | None = None

    def _qml_path_impl(self) -> str:
        return (
            "file:///"
            + QtCore.QFile(
                "core_plugins:dual_axis_deadzone/DualAxisDeadzoneAction.qml"
            ).fileName()
        )

    def _action_behavior(self) -> str:
        return self._binding_model.get_action_model_by_sidx(
            self._parent_sequence_index.index
        ).actionBehavior

    @QtCore.Slot()
    def newDeadzone(self) -> None:
        # Always a new one ("+"), numbered like Merge Axis (05 Q14).
        action = axis_pair_view.new_instance(self, DualAxisDeadzoneData)
        if action is not None:
            # The new one is the one shown (as picking it from the list).
            self._set_deadzone(str(action.id))

    @QtCore.Property(LabelValueSelectionModel, notify=modelChanged)
    def deadzoneActionList(self) -> LabelValueSelectionModel:
        self._deadzone_action_list = axis_pair_view.pick_list(
            self, DualAxisDeadzoneData, self._deadzone_action_list
        )
        return self._deadzone_action_list

    def _get_axis(self, idx: int) -> InputIdentifier:
        return self._axis_views[idx].show(
            self._data.axis1 if idx == 1 else self._data.axis2
        )

    def _set_axis(self, idx: int, value: InputIdentifier) -> None:
        # A copy: the page's current input changes after this.
        name = "axis1" if idx == 1 else "axis2"
        if value != getattr(self._data, name):
            setattr(self._data, name, AxisRef.of(value))
            self.modelChanged.emit()

    def _get_deadzone(self) -> str:
        return str(self._data.id)

    def _set_deadzone(self, uuid_str: str) -> None:
        axis_pair_view.switch_instance(self, uuid_str, ("axis1", "axis2"))

    @QtCore.Property(float, notify=modelChanged)
    def innerDeadzone(self) -> float:
        return self._data.inner_deadzone

    @innerDeadzone.setter
    def innerDeadzone(self, value: float) -> None:
        # Keep inner at least _MIN_GAP below outer; take the nearest allowed
        # value instead of ignoring the edit.
        value = min(value, round(self._data.outer_deadzone - _MIN_GAP, 4))
        if value != self._data.inner_deadzone:
            self._data.inner_deadzone = value
        self.modelChanged.emit()

    @QtCore.Property(str, notify=modelChanged)
    def label(self) -> str:
        return self._data.label

    @label.setter
    def label(self, label: str) -> None:
        if label != self._data.label:
            self._data.label = label
            self.modelChanged.emit()

    @QtCore.Property(float, notify=modelChanged)
    def outerDeadzone(self) -> float:
        return self._data.outer_deadzone

    @outerDeadzone.setter
    def outerDeadzone(self, value: float) -> None:
        value = max(value, round(self._data.inner_deadzone + _MIN_GAP, 4))
        if value != self._data.outer_deadzone:
            self._data.outer_deadzone = value
        self.modelChanged.emit()

    axis1 = QtCore.Property(
        QtCore.QObject,
        fget=lambda c: DualAxisDeadzoneModel._get_axis(c, 1),
        fset=lambda c, x: DualAxisDeadzoneModel._set_axis(c, 1, x),
        notify=modelChanged,
    )

    axis2 = QtCore.Property(
        QtCore.QObject,
        fget=lambda c: DualAxisDeadzoneModel._get_axis(c, 2),
        fset=lambda c, x: DualAxisDeadzoneModel._set_axis(c, 2, x),
        notify=modelChanged,
    )

    deadzone = QtCore.Property(
        str, fget=_get_deadzone, fset=_set_deadzone, notify=modelChanged
    )


model = DualAxisDeadzoneModel
