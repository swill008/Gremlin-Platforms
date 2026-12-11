# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""Map to vJoy's editor (UI side; registered by gremlin.ui.action_models)."""

from __future__ import annotations

from typing import (
    TYPE_CHECKING,
)

from PySide6 import QtCore

from gremlin import (
    signal,
)
from gremlin.base_classes import (
    AbstractActionData,
)
from gremlin.types import (
    AxisMode,
    InputType,
)
from gremlin.ui.action_model import (
    ActionModel,
    SequenceIndex,
)

if TYPE_CHECKING:
    from gremlin.ui.profile import InputItemBindingModel


class MapToVjoyModel(ActionModel):
    # Signals emitted when properties change
    vjoyDeviceIdChanged = QtCore.Signal()
    vjoyInputIdChanged = QtCore.Signal()
    inputTypeChanged = QtCore.Signal()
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
        super().__init__(data, binding_model, action_index, parent_index, parent)

    def _qml_path_impl(self) -> str:
        return (
            "file:///"
            + QtCore.QFile("core_plugins:map_to_vjoy/MapToVjoyAction.qml").fileName()
        )

    def _action_behavior(self) -> str:
        return self._binding_model.get_action_model_by_sidx(
            self._parent_sequence_index.index
        ).actionBehavior

    def _get_vjoy_device_id(self) -> int:
        return self._data.vjoy_device_id

    def _set_vjoy_device_id(self, vjoy_device_id: int) -> None:
        if vjoy_device_id == self._data.vjoy_device_id:
            return
        self._data.vjoy_device_id = vjoy_device_id
        self.vjoyDeviceIdChanged.emit()
        signal.signal.inputItemChanged.emit(
            self._binding_model.parent().enumeration_index
        )

    def _get_vjoy_input_id(self) -> int:
        return self._data.vjoy_input_id

    def _set_vjoy_input_id(self, vjoy_input_id: int) -> None:
        if vjoy_input_id == self._data.vjoy_input_id:
            return
        self._data.vjoy_input_id = vjoy_input_id
        self.vjoyInputIdChanged.emit()
        signal.signal.inputItemChanged.emit(
            self._binding_model.parent().enumeration_index
        )

    def _get_vjoy_input_type(self) -> str:
        return InputType.to_string(self._data.vjoy_input_type)

    def _set_vjoy_input_type(self, input_type: str) -> None:
        input_type_tmp = InputType.to_enum(input_type)
        if input_type_tmp == self._data.vjoy_input_type:
            return
        self._data.vjoy_input_type = input_type_tmp
        self.inputTypeChanged.emit()
        signal.signal.inputItemChanged.emit(
            self._binding_model.parent().enumeration_index
        )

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

    # Define properties
    vjoyDeviceId = QtCore.Property(
        int,
        fget=_get_vjoy_device_id,
        fset=_set_vjoy_device_id,
        notify=vjoyDeviceIdChanged,
    )
    vjoyInputId = QtCore.Property(
        int, fget=_get_vjoy_input_id, fset=_set_vjoy_input_id, notify=vjoyInputIdChanged
    )
    vjoyInputType = QtCore.Property(
        str,
        fget=_get_vjoy_input_type,
        fset=_set_vjoy_input_type,
        notify=inputTypeChanged,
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


model = MapToVjoyModel
