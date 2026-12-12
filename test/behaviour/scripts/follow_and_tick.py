# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""User script of test_scripts.py: one button drives vJoy 1 button 7, another
switches the mode, and a periodic callback flips vJoy 1 button 8."""

from gremlin import types, user_script

mode = user_script.ModeVariable("Mode", "The mode the buttons work in", True)
follow_button = user_script.PhysicalInputVariable(
    "Follow", "Drives vJoy 1 button 7", False, [types.InputType.JoystickButton]
)
switch_button = user_script.PhysicalInputVariable(
    "Switch", "Switches to Second", False, [types.InputType.JoystickButton]
)


@follow_button.decorator(mode)
def follow(event: types.Event, vjoy: object) -> None:
    """Button 7 of vJoy 1 follows the stick button."""
    vjoy[1].button(7).is_pressed = bool(event.is_pressed)


@switch_button.decorator(mode)
def switch(event: types.Event) -> None:
    """A press switches to the mode Second."""
    if event.is_pressed:
        user_script.switch_mode("Second")


@user_script.periodic(0.5)
def tick(vjoy: object) -> None:
    """Flips button 8 of vJoy 1 every half second."""
    vjoy[1].button(8).is_pressed = not vjoy[1].button(8).is_pressed
