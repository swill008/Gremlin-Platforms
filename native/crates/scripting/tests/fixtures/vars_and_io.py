# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""Host test script: variables of every type, and a callback that asks for vjoy, joy and keyboard."""

from gremlin import types, user_script

mode = user_script.ModeVariable("Mode", "The mode", True)
button = user_script.PhysicalInputVariable(
    "Button", "A stick button", False, [types.InputType.JoystickButton]
)
flag = user_script.BoolVariable("Flag", "A bool", True, initial_value=True)
gain = user_script.FloatVariable("Gain", "A float", True, 0.5, -2.0, 2.0)
count = user_script.IntegerVariable("Count", "An integer", True, 3, 0, 10)
label = user_script.StringVariable("Label", "A string", True, "hi")
choice = user_script.SelectionVariable("Choice", "One of", True, ["a", "b"], 1)
key = user_script.KeyboardVariable("Key", "A key", True)
logical = user_script.LogicalDeviceVariable(
    "Logical", "A control", True, [types.InputType.JoystickButton]
)
osc_in = user_script.OscInputVariable("Osc", "An address", True)
target = user_script.VirtualInputVariable(
    "Target", "A vJoy output", False, [types.InputType.JoystickButton]
)

# Clamping on set, and the choice by name.
gain.value = 9.0
count.value = -4
choice.value = "a"

summary = {
    "gain": gain.value,
    "count": count.value,
    "choice": choice.value,
    "options": choice.options,
    "flag": flag.value,
    "label": label.value,
    "key": key.value,
    "osc": osc_in.value,
    "target": (target.vjoy_id, target.input_id, target.input_type.name),
    "button": (button.name, button.input_id, button.input_type.name, button.value[0]),
    "mode": mode.value,
    "is_abstract": isinstance(flag, user_script.AbstractVariable),
}


@button.decorator(mode)
def on_button(event: types.Event, vjoy: object, joy: object, keyboard: object) -> None:
    """Writes to vJoy from the event, the physical axis and a key."""
    vjoy[2].button(5).is_pressed = bool(event.is_pressed)
    vjoy[2].axis(3).value = joy["00000000-0000-0000-0000-0000000000AA"].axis(1).value
    vjoy[2].hat(1).direction = types.HatDirection.North
    vjoy[2].axis(linear_index=2).value = 0.25
    if keyboard.is_pressed("a"):
        target.remap(True)


@button.decorator(mode)
def only_event(event: types.Event) -> None:
    """Asks for nothing but the event."""
    summary["only_event"] = event.identifier
