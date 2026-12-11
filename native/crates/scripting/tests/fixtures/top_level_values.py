# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""Host test script: top-level code reads the saved values of its variables."""

from gremlin import types, user_script

mode = user_script.ModeVariable("Mode", "The mode", True)
button = user_script.PhysicalInputVariable(
    "Button", "A stick button", False, [types.InputType.JoystickButton]
)
flag = user_script.BoolVariable("Flag", "A bool", True, False)
gain = user_script.FloatVariable("Gain", "A float", True, 0.5, -2.0, 2.0)
count = user_script.IntegerVariable("Count", "An integer", True, 3, 0, 10)
label = user_script.StringVariable("Label", "A string", True, "hi")
choice = user_script.SelectionVariable("Choice", "One of", True, ["a", "b"], 0)
target = user_script.VirtualInputVariable(
    "Target", "A vJoy output", False, [types.InputType.JoystickButton]
)
logical = user_script.LogicalDeviceVariable(
    "Logical", "A control", True, [types.InputType.JoystickButton]
)
osc_in = user_script.OscInputVariable("Osc", "An address", True)
key = user_script.KeyboardVariable("Key", "A key", True)

# What the top-level code sees, before any callback runs.
at_load = {
    "mode": mode.value,
    "button": (str(button.device_guid), button.input_type.name, button.input_id),
    "flag": flag.value,
    "gain": gain.value,
    "count": count.value,
    "label": label.value,
    "choice": choice.value,
    "target": (target.vjoy_id, target.input_type.name, target.input_id),
    "logical": logical.uid,
    "osc": osc_in.uid,
    "key": None if key.value is None else (key.value.name, key.value.scan_code, key.value.is_extended),
}


@button.decorator(mode)
def on_button(event: types.Event) -> None:
    """Does nothing; the binding is what the test reads."""
