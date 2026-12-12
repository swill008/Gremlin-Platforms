# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""Map to Logical Device's editor (UI side; registered by
gremlin.ui.action_models)."""

from __future__ import annotations

from typing import TYPE_CHECKING, cast

from PySide6 import QtCore

from action_plugins.map_to_logical_device import MapToLogicalDeviceData
from gremlin.logical_device import LogicalDevice
from gremlin.modules import output
from gremlin.signal import signal
from gremlin.types import AxisMode, InputType
from gremlin.ui import input_identifier as ident
from gremlin.ui.action_model import (
    ActionModel,
    SequenceIndex,
)

if TYPE_CHECKING:
    from gremlin.base_classes import AbstractActionData
    from gremlin.ui.profile import InputItemBindingModel


class MapToLogicalDeviceModel(ActionModel):
    logicalInputIdentifierChanged = QtCore.Signal()
    axisModeChanged = QtCore.Signal()
    axisScalingChanged = QtCore.Signal()
    buttonInvertedChanged = QtCore.Signal()

    def __init__(
        self,
        data: AbstractActionData,
        binding_model: InputItemBindingModel,
        action_index: SequenceIndex,
        parent_index: SequenceIndex,
        parent: QtCore.QObject,
    ) -> None:
        # Opening an editor changes nothing on the Logical Device: no
        # logicalDeviceModified here (each one rebuilt the Logical page, 05 RB21).
        super().__init__(data, binding_model, action_index, parent_index, parent)
        # Its own object: a list refresh is not an edit of the action
        # (ActionModel reports every property notify as one).
        self._picker = ControlPicker(self)
        self.logicalInputIdentifierChanged.connect(self._picker.refresh)

    def _qml_path_impl(self) -> str:
        return (
            "file:///"
            + QtCore.QFile(
                "core_plugins:map_to_logical_device/MapToLogicalDeviceAction.qml"
            ).fileName()
        )

    def _action_behavior(self) -> str:
        return self._binding_model.get_action_model_by_sidx(
            self._parent_sequence_index.index
        ).actionBehavior

    def _get_logical_input_identifier(self) -> QtCore.QObject:
        return ident.make(
            LogicalDevice().device_guid,
            self._data.logical_input_type,
            self._data.logical_input_id,
            parent=self,
        )

    def _set_logical_input_identifier(self, identifier: QtCore.QObject) -> None:
        new_identifier = ident.make(
            LogicalDevice().device_guid,
            self._data.logical_input_type,
            self._data.logical_input_id,
            parent=self,
        )
        if not ident.same(new_identifier, identifier):
            _guid, new_type, new_id = ident.fields(identifier)
            self._data.logical_input_id = new_id
            self._data.logical_input_type = new_type
            self.logicalInputIdentifierChanged.emit()

    def _get_logical_input_type(self) -> str:
        return InputType.to_string(self._data.logical_input_type)

    def _get_axis_mode(self) -> str:
        return AxisMode.to_string(self._data.axis_mode)

    def _set_axis_mode(self, axis_mode: str) -> None:
        axis_mode_tmp = AxisMode.to_enum(axis_mode)
        if axis_mode_tmp == self._data.axis_mode:
            return
        self._data.axis_mode = axis_mode_tmp
        self.axisModeChanged.emit()

    def _get_axis_scaling(self) -> float:
        return self._data.axis_scaling

    def _set_axis_scaling(self, axis_scaling: float) -> None:
        if axis_scaling == self._data.axis_scaling:
            return
        self._data.axis_scaling = axis_scaling
        self.axisScalingChanged.emit()

    def _get_button_inverted(self) -> bool:
        return self._data.button_inverted

    def _set_button_inverted(self, button_inverted: bool) -> None:
        if button_inverted == self._data.button_inverted:
            return
        self._data.button_inverted = button_inverted
        self.buttonInvertedChanged.emit()

    logicalInputIdentifier = QtCore.Property(
        QtCore.QObject,
        fget=_get_logical_input_identifier,
        fset=_set_logical_input_identifier,
        notify=logicalInputIdentifierChanged,
    )
    logicalInputType = QtCore.Property(
        str, fget=_get_logical_input_type, notify=logicalInputIdentifierChanged
    )
    axisMode = QtCore.Property(
        str, fget=_get_axis_mode, fset=_set_axis_mode, notify=axisModeChanged
    )
    axisScaling = QtCore.Property(
        float, fget=_get_axis_scaling, fset=_set_axis_scaling, notify=axisScalingChanged
    )
    buttonInverted = QtCore.Property(
        bool,
        fget=_get_button_inverted,
        fset=_set_button_inverted,
        notify=buttonInvertedChanged,
    )

    def _get_control_picker(self) -> ControlPicker:
        return self._picker

    controlPicker = QtCore.Property(
        QtCore.QObject, fget=_get_control_picker, constant=True
    )

    def own_control(self) -> tuple[InputType, int] | None:
        """The Logical Device control this action sits on (None: another
        device's input)."""
        item = self._binding_model.input_item_binding.input_item
        if item is None or item.device_id != LogicalDevice().device_guid:
            return None
        if item.input_type is None or not isinstance(item.input_id, int):
            return None
        return (item.input_type, item.input_id)

    def set_target(self, input_type: InputType, input_id: int) -> None:
        """Drive that Logical Device control (as the picker's choice)."""
        self._set_logical_input_identifier(
            ident.make(LogicalDevice().device_guid, input_type, input_id)
        )

    def map_data(self) -> MapToLogicalDeviceData:
        return cast(MapToLogicalDeviceData, self._data)


class ControlPicker(QtCore.QObject):
    """The editor's control list: the controls of the action's type, never
    the one it sits on as a new choice (06 S93). An action loaded with its
    own control as the target shows it selected and marked (S96). Follows
    controls added, removed or renamed."""

    changed = QtCore.Signal()

    SELF_MARK = " (this control: blocked by the loop guard)"

    def __init__(self, owner: MapToLogicalDeviceModel) -> None:
        super().__init__(owner)
        self._owner = owner
        # Choices follow the Logical Device's controls; the ⚠ follows the
        # output layer's can't-be-sent notice (D-05-CANT-SEND-LIVE).
        signal.logicalDeviceModified.connect(self.refresh)
        signal.cantSendChanged.connect(self.refresh)

    @QtCore.Slot()
    def refresh(self) -> None:
        self.changed.emit()

    def _choices(self) -> list[tuple[LogicalDevice.Input, str]]:
        """(control, row text): the own control only while it's the target."""
        own = self._owner.own_control()
        data = self._owner.map_data()
        kind = data.logical_input_type
        rows = []
        for entry in LogicalDevice().inputs_of_type([kind]):
            if (entry.type, entry.id) != own:
                rows.append((entry, entry.choice_label))
            elif entry.id == data.logical_input_id:
                rows.append((entry, entry.choice_label + self.SELF_MARK))
        return rows

    def _get_choices(self) -> list[str]:
        return [label for _, label in self._choices()]

    def _get_index(self) -> int:
        current = self._owner.map_data().logical_input_id
        for index, (entry, _) in enumerate(self._choices()):
            if entry.id == current:
                return index
        return -1

    @QtCore.Slot(int)
    def pick(self, index: int) -> None:
        """The row chosen: the action drives that control."""
        choices = self._choices()
        if not 0 <= index < len(choices):
            return
        entry = choices[index][0]
        self._owner.set_target(entry.type, entry.id)

    def _get_cant_send_text(self) -> str:
        """Why the action can't send ("" when it can): its control was
        deleted (D-05-CANT-SEND-ALL)."""
        return output.logical_cant_send_text(self._owner.map_data()) or ""

    def _get_missing_label(self) -> str:
        data = self._owner.map_data()
        return output.logical_control_label(
            data.logical_input_type, data.logical_input_id
        )

    choices = QtCore.Property(list, fget=_get_choices, notify=changed)
    index = QtCore.Property(int, fget=_get_index, notify=changed)
    cantSendText = QtCore.Property(str, fget=_get_cant_send_text, notify=changed)
    missingLabel = QtCore.Property(str, fget=_get_missing_label, notify=changed)


model = MapToLogicalDeviceModel
