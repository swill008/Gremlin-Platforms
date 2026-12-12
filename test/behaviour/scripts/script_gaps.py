# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""User script of the gap tests in test_scripts.py: a saved selection, a hat
callback's direction and macros started from a script, each shown on vJoy 1."""

from gremlin import types, user_script
from gremlin.macro import Macro, MacroManager, VJoyAction

mode = user_script.ModeVariable("Mode", "The mode the inputs work in", True)
choice = user_script.SelectionVariable(
    "Choice", "One of three", True, ["alpha", "beta", "gamma"], 0
)
show_button = user_script.PhysicalInputVariable(
    "Show",
    "Shows the choice on vJoy 1 button 9",
    False,
    [types.InputType.JoystickButton],
)
hat = user_script.PhysicalInputVariable(
    "Hat",
    "Its direction shows on vJoy 1 buttons 10 and 11",
    False,
    [types.InputType.JoystickHat],
)
run_button = user_script.PhysicalInputVariable(
    "Run",
    "Runs a macro that presses vJoy 1 button 12",
    False,
    [types.InputType.JoystickButton],
)
toggle_button = user_script.PhysicalInputVariable(
    "Toggle",
    "Toggles a macro that presses vJoy 1 button 13",
    False,
    [types.InputType.JoystickButton],
)


def _press_macro(button: int) -> Macro:
    macro = Macro()
    macro.add_action(VJoyAction(1, types.InputType.JoystickButton, button, True))
    return macro


run_macro = _press_macro(12)
toggle_macro = _press_macro(13)


@show_button.decorator(mode)
def show(event: types.Event, vjoy: object) -> None:
    """Button 9 is held while the saved choice is the third option."""
    vjoy[1].button(9).is_pressed = bool(event.is_pressed) and choice.value == "gamma"


@hat.decorator(mode)
def hat_moved(event: types.Event, vjoy: object) -> None:
    """Button 10 shows East, button 11 North-West: event.value is the direction."""
    vjoy[1].button(10).is_pressed = event.value == types.HatDirection.East
    vjoy[1].button(11).is_pressed = event.value.value == (-1, 1)


@run_button.decorator(mode)
def run(event: types.Event) -> None:
    """A press runs the macro."""
    if event.is_pressed:
        MacroManager().run_macro(run_macro)


@toggle_button.decorator(mode)
def toggle(event: types.Event) -> None:
    """A press toggles the macro."""
    if event.is_pressed:
        MacroManager().toggle_macro(toggle_macro)
