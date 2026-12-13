# SPDX-License-Identifier: GPL-3.0-only
"""`gremlin.user_script.JoystickDecorator` for user scripts: the class of
gremlin/user_script.py. The host runs this in the `gremlin.user_script` module; `_input_callback`
and `_system_error` are the host's (Rust) functions there."""

import functools as _functools
import uuid as _uuid


class JoystickDecorator:
    """Creates customized decorators for physical joystick devices."""

    def __init__(self, name: str, device_guid: str, mode: str) -> None:
        """Creates a new instance with customized decorators.

        Args:
            name: name of the device
            device_guid: the device's guid in the system
            mode: the mode in which the decorated functions should be active
        """
        self.name = name
        self.mode = mode

        # Convert string-based GUID to the actual GUID object
        try:
            self.device_guid = _uuid.UUID(device_guid)
        except ValueError:
            _system_error(f"Invalid guid value '{device_guid}' received.")
            self.device_guid = _uuid.UUID(int=0)

        # Create decorators for the different input types
        self.axis = _functools.partial(
            _input_callback,
            device_guid=self.device_guid,
            input_type=InputType.JoystickAxis,
            mode=self.mode,
        )
        self.button = _functools.partial(
            _input_callback,
            device_guid=self.device_guid,
            input_type=InputType.JoystickButton,
            mode=self.mode,
        )
        self.hat = _functools.partial(
            _input_callback,
            device_guid=self.device_guid,
            input_type=InputType.JoystickHat,
            mode=self.mode,
        )
