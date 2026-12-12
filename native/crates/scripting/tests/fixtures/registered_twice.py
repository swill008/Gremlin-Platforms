# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""Host test script: what registering the same callback twice keeps (Python:
input and keyboard callbacks are all kept, a periodic with the same name replaces)."""

from gremlin import types, user_script
from gremlin.user_script import keyboard, periodic

log: list = []
button = user_script.PhysicalInputVariable(
    "Button", "A stick button", False, [types.InputType.JoystickButton]
)
mode = user_script.ModeVariable("Mode", "The mode", True)


@button.decorator(mode)
@button.decorator(mode)
def on_button(event: types.Event) -> None:
    """Registered twice for the same input and mode."""


@keyboard("a", "Default")
@keyboard("a", "Default")
def on_a(event: types.Event) -> None:
    """Registered twice for the same key and mode."""


@periodic(1.0)
def tick() -> None:
    """Replaced by the later tick."""
    log.append("first")


@periodic(2.0)
def other() -> None:
    """Keeps its place."""
    log.append("other")


@periodic(3.0)
def tick() -> None:
    """The later function with the same name."""
    log.append("second")


@periodic(0.5)
@periodic(4.0)
def stacked() -> None:
    """One function registered twice: the outer one wins."""
    log.append("stacked")
