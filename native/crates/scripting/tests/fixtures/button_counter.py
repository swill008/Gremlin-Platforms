# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""Host test script: one button callback that records each event it gets."""

from gremlin import types, user_script

mode = user_script.ModeVariable("Mode", "The mode the button works in", True)
button = user_script.PhysicalInputVariable(
    "Button",
    "The stick button to watch",
    is_optional=False,
    valid_types=[types.InputType.JoystickButton],
)

# (identifier, is_pressed) of every event seen.
seen: list[tuple[int, bool]] = []


@button.decorator(mode)
def on_button(event: types.Event) -> None:
    """Records the event."""
    seen.append((event.identifier, bool(event.is_pressed)))
