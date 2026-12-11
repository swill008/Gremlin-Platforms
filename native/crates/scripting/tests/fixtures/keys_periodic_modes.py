# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""Host test script: keyboard and periodic callbacks, and the mode functions."""

from gremlin import types
from gremlin.user_script import cycle_modes, keyboard, periodic, previous_mode, switch_mode

log: list = []


@keyboard("a", "Default")
def on_a(event: types.Event, keyboard: object) -> None:
    """Records the event and asks for a mode switch."""
    log.append(("a", event.is_pressed, keyboard.is_pressed("a")))
    switch_mode("Combat")


@periodic(0.5)
def tick(vjoy: object) -> None:
    """Asks for the previous mode and a cycle."""
    log.append("tick")
    previous_mode()
    cycle_modes(["A", "B"])


@periodic(0)
def too_fast() -> None:
    """Its interval is raised to the shortest."""
    log.append("fast")
