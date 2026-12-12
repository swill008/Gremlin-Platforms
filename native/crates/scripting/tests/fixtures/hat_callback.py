# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""Host test script: one hat callback that records the value it gets."""

from gremlin import types, user_script

mode = user_script.ModeVariable("Mode", "The mode the hat works in", True)
hat = user_script.PhysicalInputVariable(
    "Hat",
    "The stick hat to watch",
    is_optional=False,
    valid_types=[types.InputType.JoystickHat],
)

# (class name, member name, tuple) of every hat value seen.
seen: list[tuple[str, str, tuple[int, int]]] = []


@hat.decorator(mode)
def on_hat(event: types.Event) -> None:
    """Records the hat direction."""
    seen.append(
        (type(event.value).__name__, event.value.name, event.value.value)
    )
