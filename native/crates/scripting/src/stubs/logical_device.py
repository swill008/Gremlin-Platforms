# SPDX-License-Identifier: GPL-3.0-only
"""`gremlin.logical_device` for user scripts: the control an
`LogicalDeviceVariable.value` gives.

The class of gremlin/logical_device.py without the rows' owner: `LogicalRows.Input` and its
`Axis`, `Button` and `Hat` with the fields and names of the control as it was when the
variable was asked (the host fills them from the Logical Device). Changing a control is
done on the Logical Device page, not from a script."""

import collections

from gremlin.types import HatDirection, InputType

# `InputType.to_string` of the three types a control has.
_WORD = {
    InputType.JoystickAxis: "axis",
    InputType.JoystickButton: "button",
    InputType.JoystickHat: "hat",
}


class LogicalRows:
    class Input:
        Identifier = collections.namedtuple("Identifier", ["type", "id"])

        def __init__(self, label, id, uid, user_label="", group="", hide_system=False):
            self._label = label
            self._id = id
            self._uid = uid
            self._user_label = user_label
            self._group = group
            self._hide_system = hide_system

        @property
        def uid(self):
            return self._uid

        @property
        def user_label(self):
            return self._user_label

        @property
        def group(self):
            return self._group

        @property
        def hide_system(self):
            return self._hide_system

        @property
        def label(self):
            return self._label

        @property
        def system_name(self):
            kind = _WORD[self.type].capitalize()
            return f"{kind} {self.id}"

        @property
        def second_name(self):
            text = (self.user_label or "").strip()
            if text and text != self.system_name:
                return text
            return ""

        @property
        def row_title(self):
            second = self.second_name
            if second and self.hide_system:
                return second
            if second:
                return f"{self.system_name}   {second}"
            return self.system_name

        @property
        def choice_label(self):
            second = self.second_name
            if second and self.hide_system:
                return second
            if second:
                return f"{self.system_name} \u2014 {second}"
            return self.system_name

        def key(self):
            return f"{_WORD[self.type]}:{self.id}"

        @property
        def id(self):
            return self._id

        @property
        def type(self):
            return self._input_type()

        @property
        def identifier(self):
            return self.Identifier(self.type, self.id)

    class Axis(Input):
        def __init__(self, label, id, uid, value=0.0, **names):
            super().__init__(label, id, uid, **names)
            self._value = value

        def _input_type(self):
            return InputType.JoystickAxis

        @property
        def value(self):
            return self._value

    class Button(Input):
        def __init__(self, label, id, uid, value=False, **names):
            super().__init__(label, id, uid, **names)
            self._value = value

        def _input_type(self):
            return InputType.JoystickButton

        @property
        def is_pressed(self):
            return self._value

    class Hat(Input):
        def __init__(self, label, id, uid, value=HatDirection.Center, **names):
            super().__init__(label, id, uid, **names)
            self._value = value

        def _input_type(self):
            return InputType.JoystickHat

        @property
        def direction(self):
            return self._value


LogicalDevice = LogicalRows
