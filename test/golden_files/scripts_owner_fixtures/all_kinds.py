# SPDX-License-Identifier: GPL-3.0-only

"""Fixture of the scripts owner golden: one variable of every kind (declares only; it
never sends input or touches a device)."""

from gremlin import types, user_script

flag = user_script.BoolVariable("Flag", "A bool", True, False)
gain = user_script.FloatVariable("Gain", "A float", True, 0.5, -2.0, 2.0)
count = user_script.IntegerVariable("Count", "An integer", True, 3, 0, 10)
label = user_script.StringVariable("Label", "A string", True, "hi")
choice = user_script.SelectionVariable("Choice", "One of", True, ["a", "b", "c"], 1)
mode = user_script.ModeVariable("Mode", "The mode", True)
key = user_script.KeyboardVariable("Key", "A key", True)
logical = user_script.LogicalDeviceVariable(
    "Logical",
    "A control of the Logical Device",
    True,
    [types.InputType.JoystickAxis, types.InputType.JoystickButton],
)
osc_in = user_script.OscInputVariable(
    "Osc",
    "An OSC address",
    True,
    [types.InputType.JoystickAxis, types.InputType.JoystickButton],
)
stick = user_script.PhysicalInputVariable(
    "Stick",
    "An input of a device",
    True,
    [types.InputType.JoystickAxis, types.InputType.JoystickButton],
)
out = user_script.VirtualInputVariable(
    "Out",
    "An output of vJoy",
    True,
    [types.InputType.JoystickButton, types.InputType.JoystickAxis],
)
