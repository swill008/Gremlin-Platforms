# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

from __future__ import annotations

import logging
from collections.abc import Iterable
from typing import (
    TYPE_CHECKING,
    List,
    cast,
    override,
)
from xml.etree import ElementTree

from PySide6 import QtCore

from action_plugins.common import RelativeAxisLoop
from gremlin import (
    device_initialization,
    error,
    references,
    signal,
    util,
)
from gremlin.base_classes import (
    AbstractActionData,
    AbstractFunctor,
    UserFeedback,
    Value,
)
from gremlin.modules import output
from gremlin.profile import Library
from gremlin.types import (
    ActionProperty,
    AxisMode,
    Event,
    HatDirection,
    InputType,
    PropertyType,
)
from gremlin.ui.action_model import (
    ActionModel,
    SequenceIndex,
)

if TYPE_CHECKING:
    from gremlin.ui.profile import InputItemBindingModel


class MapToVjoyFunctor(RelativeAxisLoop, AbstractFunctor):
    """Executes a map to vjoy action when called."""

    _loop_name = "vJoy relative axis"
    _loop_errors = (error.VJoyError,)

    def __init__(self, action: MapToVjoyData) -> None:
        super().__init__(action)

        self.needs_auto_release = False  # self._check_for_auto_release(action)
        self._init_relative()
        # The last button write turned the output on, and the ending event
        # in another mode may let it go (06 S38).
        self._release_on_end = False

    def _is_button(self) -> bool:
        return self.data.vjoy_input_type in (
            InputType.JoystickButton,
            InputType.Keyboard,
        )

    @override
    def waits_for_end(self) -> bool:
        """True while the output is held: a button on (an inverted one after
        its release) or a hat off centre (06 S38)."""
        data = self.data
        if self._is_button():
            return bool(self._release_on_end) and bool(
                output.vjoy_value(data.vjoy_device_id, "button", data.vjoy_input_id)
            )
        if data.vjoy_input_type == InputType.JoystickHat:
            return output.vjoy_value(
                data.vjoy_device_id, "hat", data.vjoy_input_id
            ) not in (HatDirection.Center, HatDirection.Center.value)
        return False

    @override
    def __call__(
        self,
        event: Event,
        value: Value,
        properties: list[ActionProperty] = [],
    ) -> None:
        # An inverted button ends on a press (06 S38).
        if not self._should_execute(
            value, inverted=self._is_button() and self.data.button_inverted
        ):
            return

        vjoy_id = self.data.vjoy_device_id
        input_id = self.data.vjoy_input_id
        try:
            if self.data.vjoy_input_type == InputType.JoystickAxis:
                if self.data.axis_mode == AxisMode.Absolute:
                    output.write_vjoy(vjoy_id, "axis", input_id, value.current)
                else:
                    self._relative_input(
                        event.value, value.current, self.data.axis_scaling
                    )

            elif self.data.vjoy_input_type in [
                InputType.JoystickButton,
                InputType.Keyboard,
            ]:
                is_pressed = value.current
                if self.data.button_inverted:
                    is_pressed = not is_pressed
                sent = output.write_vjoy(vjoy_id, "button", input_id, is_pressed)
                if sent:
                    self._release_on_end = (
                        is_pressed
                        and ActionProperty.DisableAutoRelease not in properties
                    )

            elif self.data.vjoy_input_type == InputType.JoystickHat:
                output.write_vjoy(vjoy_id, "hat", input_id, value.current)
        except error.VJoyError as e:
            # Once per output and error: this runs on every input while vJoy
            # is failing.
            from gremlin.log_once import log_once

            log_once(
                "event",
                ("map-to-vjoy", self.data.vjoy_device_id, str(e)),
                logging.ERROR,
                f"Failed to execute {self.data.name} action due to vJoy error: {e}.",
            )

    def _relative_read(self) -> float:
        data = self.data
        return output.vjoy_value(data.vjoy_device_id, "axis", data.vjoy_input_id)

    def _relative_write(self, value: float) -> bool:
        # Blocked by the output module: nothing to drive.
        return bool(
            output.write_vjoy(
                self.data.vjoy_device_id, "axis", self.data.vjoy_input_id, value
            )
        )

    def _relative_ok(self) -> bool:
        # Gremlin held the vJoy device and lost it. One not opened yet is
        # fine: the loop's first write opens it (05 S83).
        return not output.vjoy_lost(self.data.vjoy_device_id)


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


# The vJoy kind a new Map to vJoy sends, by its input's kind.
_KIND_OF_BEHAVIOR = {
    InputType.JoystickAxis: InputType.JoystickAxis,
    InputType.JoystickButton: InputType.JoystickButton,
    InputType.JoystickHat: InputType.JoystickHat,
    InputType.Keyboard: InputType.JoystickButton,
}


class MapToVjoyData(AbstractActionData):
    """Action feeding a vJoy device."""

    DEFAULT_SCALING = 1.0

    version = 1
    name = "Map to vJoy"
    tag = "map-to-vjoy"
    icon = "\uf448"

    functor = MapToVjoyFunctor
    model = MapToVjoyModel

    properties = (ActionProperty.ActivateOnBoth,)
    input_types = (
        InputType.JoystickAxis,
        InputType.JoystickButton,
        InputType.JoystickHat,
        InputType.Keyboard,
    )

    @override
    def changes_axis_value(self) -> bool:
        # Relative mode sends a position built up from the value (S153).
        return self.axis_mode == AxisMode.Relative

    def __init__(self, behavior_type: InputType = InputType.JoystickButton) -> None:
        super().__init__(behavior_type)

        # Select an initially valid vJoy input. With no vJoy device (a profile
        # opened on a PC without vJoy) it starts at vJoy 1, input 1, and a
        # loaded action keeps its own values: the profile opens (05 S104).
        devices = device_initialization.output_vjoy_devices()
        vjoy_id = devices[0].vjoy_id if devices else 1
        input_id = 1
        if behavior_type == InputType.JoystickAxis and devices and devices[0].axis_map:
            input_id = devices[0].axis_map[0].axis_index

        # Model variables
        self.vjoy_device_id = vjoy_id
        self.vjoy_input_id = input_id
        self.vjoy_input_type = behavior_type
        self.axis_mode = AxisMode.Absolute
        self.axis_scaling = self.DEFAULT_SCALING
        self.button_inverted = False

    @classmethod
    @override
    def can_create(cls) -> bool:
        return len(device_initialization.output_vjoy_devices()) > 0

    def start_new(self, profile: object, item: object) -> None:
        """Added by the user (Add Action): start on the first claimed output
        not used in the input's mode; all used, the first claimed; none
        claimed, as made (05 S115; "used" as the Auto Mapping Tool, S94/S109)."""
        kinds = [_KIND_OF_BEHAVIOR.get(self.vjoy_input_type, InputType.JoystickButton)]
        used_of = getattr(profile, "vjoy_outputs_used", None)
        mode = getattr(item, "mode", None)
        used: set[tuple[int, InputType, int]] = (
            set(cast("Iterable[tuple[int, InputType, int]]", used_of(mode)))
            if callable(used_of) and mode
            else set()
        )
        start = output.first_claimed_output(kinds, exclude=used)
        if start is None and used:
            start = output.first_claimed_output(kinds)
        if start is None:
            return
        self.vjoy_device_id, self.vjoy_input_type, self.vjoy_input_id = start

    @override
    def references(self) -> Iterable[references.Reference]:
        missing = output.cant_send_text(
            self.vjoy_device_id,
            output.kind_of(self.vjoy_input_type),
            self.vjoy_input_id,
        )
        target = references.vjoy(
            self.vjoy_device_id, self.vjoy_input_type, self.vjoy_input_id
        )
        return (
            references.Reference(
                "sends-output", target, not_found=bool(missing), why=missing or ""
            ),
        )

    @override
    def _from_xml(self, node: ElementTree.Element, library: Library) -> None:
        self._id = util.read_action_id(node)
        self.vjoy_device_id = util.read_property(
            node, "vjoy-device-id", PropertyType.Int
        )
        self.vjoy_input_id = util.read_property(node, "vjoy-input-id", PropertyType.Int)
        self.vjoy_input_type = util.read_property(
            node, "vjoy-input-type", PropertyType.InputType
        )
        if self.vjoy_input_type == InputType.JoystickAxis:
            self.axis_mode = util.read_property(
                node, "axis-mode", PropertyType.AxisMode
            )
            self.axis_scaling = util.read_property(
                node, "axis-scaling", PropertyType.Float
            )
        if self.vjoy_input_type == InputType.JoystickButton:
            self.button_inverted = util.read_property(
                node, "button-inverted", PropertyType.Bool
            )

    @override
    def _to_xml(self) -> ElementTree.Element:
        node = util.create_action_node(MapToVjoyData.tag, self._id)
        node.append(
            util.create_property_node(
                "vjoy-device-id", self.vjoy_device_id, PropertyType.Int
            )
        )
        node.append(
            util.create_property_node(
                "vjoy-input-id", self.vjoy_input_id, PropertyType.Int
            )
        )
        node.append(
            util.create_property_node(
                "vjoy-input-type", self.vjoy_input_type, PropertyType.InputType
            )
        )
        if self.vjoy_input_type == InputType.JoystickAxis:
            node.append(
                util.create_property_node(
                    "axis-mode", self.axis_mode, PropertyType.AxisMode
                )
            )
            node.append(
                util.create_property_node(
                    "axis-scaling", self.axis_scaling, PropertyType.Float
                )
            )
        if self.vjoy_input_type == InputType.JoystickButton:
            node.append(
                util.create_property_node(
                    "button-inverted", self.button_inverted, PropertyType.Bool
                )
            )
        return node

    @override
    def user_feedback(self) -> List[UserFeedback]:
        return []

    @override
    def _valid_selectors(self) -> List[str]:
        return []

    @override
    def _get_container(self, selector: str) -> List[AbstractActionData]:
        raise error.GremlinError(f"{self.name}: has no containers")

    @override
    def _handle_behavior_change(
        self, old_behavior: InputType, new_behavior: InputType
    ) -> None:
        self.vjoy_input_type = new_behavior


create = MapToVjoyData
