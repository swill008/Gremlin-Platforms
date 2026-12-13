# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

# gremlin.types for scripts (stage G first step): only what the first
# callbacks need. Run by the host inside a module it creates.

import enum as _enum
import typing as _t


class InputType(_enum.Enum):
    Keyboard = 1
    JoystickAxis = 2
    JoystickButton = 3
    JoystickHat = 4
    Mouse = 5
    VirtualButton = 6
    Invalid = 7


class HatDirection(_enum.Enum):
    Center = (0, 0)
    North = (0, 1)
    NorthEast = (1, 1)
    East = (1, 0)
    SouthEast = (1, -1)
    South = (0, -1)
    SouthWest = (-1, -1)
    West = (-1, 0)
    NorthWest = (-1, 1)


class Event:
    def __init__(
        self,
        event_type: InputType,
        identifier: int,
        device_guid: _t.Any,  # noqa: ANN401
        mode: str,
        value: float | HatDirection | None = None,
        is_pressed: bool | None = None,
        raw_value: float | bool | HatDirection | None = None,
        synthetic: bool = False,
        osc_address: str | None = None,
        ld_chain: tuple = (),
    ) -> None:
        self.event_type = event_type
        self.identifier = identifier
        self.device_guid = device_guid
        self.mode = mode
        self.value = value
        self.is_pressed = is_pressed
        self.raw_value = raw_value
        self.synthetic = synthetic
        self.osc_address = osc_address
        self.ld_chain = ld_chain


def _lookup_error(text: str) -> Exception:
    import gremlin.error

    return gremlin.error.GremlinError(text)


class MouseButton(_enum.Enum):
    """Enumeration of all possible mouse buttons."""

    Left = 1
    Right = 2
    Middle = 3
    Forward = 4
    Back = 5
    WheelUp = 10
    WheelDown = 11

    @staticmethod
    def to_string(value: "MouseButton") -> str:
        try:
            return _MouseButton_to_string_lookup[value]
        except KeyError:
            raise _lookup_error("Invalid type in lookup")

    @staticmethod
    def to_enum(value: str) -> "MouseButton":
        try:
            return _MouseButton_to_enum_lookup[value]
        except KeyError:
            raise _lookup_error("Invalid type in lookup")


_MouseButton_to_string_lookup = {
    MouseButton.Left: "Left",
    MouseButton.Right: "Right",
    MouseButton.Middle: "Middle",
    MouseButton.Forward: "Forward",
    MouseButton.Back: "Back",
    MouseButton.WheelUp: "Wheel Up",
    MouseButton.WheelDown: "Wheel Down",
}
_MouseButton_to_enum_lookup = {
    "Left": MouseButton.Left,
    "Right": MouseButton.Right,
    "Middle": MouseButton.Middle,
    "Forward": MouseButton.Forward,
    "Back": MouseButton.Back,
    "Wheel Up": MouseButton.WheelUp,
    "Wheel Down": MouseButton.WheelDown,
}


class AxisMode(_enum.Enum):
    Absolute = 1
    Relative = 2

    @staticmethod
    def to_string(value: "AxisMode") -> str:
        try:
            return _AxisMode_to_string_lookup[value]
        except KeyError:
            raise _lookup_error("Invalid AxisMode in lookup")

    @staticmethod
    def to_enum(value: str) -> "AxisMode":
        try:
            return _AxisMode_to_enum_lookup[value.lower()]
        except KeyError:
            raise _lookup_error("Invalid AxisMode in lookup")


_AxisMode_to_string_lookup = {
    AxisMode.Absolute: "absolute",
    AxisMode.Relative: "relative",
}
_AxisMode_to_enum_lookup = {
    "absolute": AxisMode.Absolute,
    "relative": AxisMode.Relative,
}
