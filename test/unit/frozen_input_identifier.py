# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""A frozen copy of the Python `InputIdentifier` from before it became a Rust
object (gremlin/ui/device.py at 2679c069): the reference the Rust object is compared with
(test_input_identifier_label_raises.py). Not used by the program."""

from __future__ import annotations

import uuid

from PySide6 import QtCore

import dill
from gremlin.error import GremlinError
from gremlin.modules import hardware
from gremlin.signal import signal
from gremlin.types import InputType, ScanCode

OQO = QtCore.QObject | None


class InputIdentifier(QtCore.QObject):
    """Stores the identifier of a single input item."""

    changed = QtCore.Signal()

    def __init__(
        self,
        device_guid: uuid.UUID | None = None,
        input_type: InputType | None = None,
        input_id: int | ScanCode | None = None,
        parent: OQO = None,
    ) -> None:
        super().__init__(parent)

        self.device_guid = device_guid
        self.input_type = input_type
        self.input_id = input_id
        # The label carries the device's shown name (D-01-OWNER-NOTICES)
        # and Options > Input names (D-05-UPSTREAM-B2): both send this notice.
        signal.deviceNamesChanged.connect(self.changed)

    @QtCore.Property(str, notify=changed)
    def label(self) -> str:
        if self.isValid:
            from gremlin import osc_persist
            from gremlin.osc import OSC_DEVICE_UUID

            if self.device_guid == OSC_DEVICE_UUID:
                return osc_persist.osc_label(self.input_type, int(self.input_id))
            if self.device_guid == dill.UUID_LogicalDevice:
                dev_name = "Logical Device"
            elif self.device_guid == dill.UUID_Keyboard:
                dev_name = "Keyboard"
            else:
                # The one shown name (alias, twin name, vJoy number; GL-124).
                from gremlin.device_aliases import shown_name

                dev_name = shown_name(self.device_guid)
            # The one input naming (02 S10, D-05-UPSTREAM-B2).
            from gremlin import references

            control = references.input_label(
                self.input_type, self.input_id, self.device_guid
            )
            return f"{dev_name} - {control}"
        else:
            return "No input"

    @QtCore.Property(bool, notify=changed)
    def isValid(self) -> bool:
        return (
            self.device_guid is not None
            and self.input_type is not None
            and self.input_id is not None
        )

    @property
    def linear_index(self) -> int:
        """Returns the linear index of the input item.

        The linear index is computed based on the device information and
        the input type and id.

        Returns:
            The linear index of the input item
        """
        if not self.isValid:
            raise GremlinError("Cannot compute linear index of invalid input")

        from gremlin import osc_persist
        from gremlin.osc import OSC_DEVICE_UUID

        if self.device_guid == OSC_DEVICE_UUID:
            return osc_persist.osc_linear_index(self.input_id)

        device_info = hardware.device_info(self.device_guid)
        match self.input_type:
            case InputType.JoystickAxis:
                for i, axis in enumerate(device_info.axis_map):
                    if axis.axis_index == self.input_id:
                        return i
                raise GremlinError("Invalid axis id for device")
            case InputType.JoystickButton:
                return device_info.axis_count + (self.input_id - 1)
            case InputType.JoystickHat:
                return (
                    device_info.axis_count
                    + device_info.button_count
                    + (self.input_id - 1)
                )
            case _:
                raise GremlinError("Invalid input type for device")

    def __eq__(self, other: InputIdentifier) -> bool:
        return (
            self.device_guid == other.device_guid
            and self.input_type == other.input_type
            and self.input_id == other.input_id
        )

