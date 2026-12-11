# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""Host test script: gremlin.clock and gremlin.macro as scripts use them."""

import gremlin.clock as clock
from gremlin.macro import (
    CountRepeat,
    HoldRepeat,
    JoystickAction,
    Macro,
    MacroManager,
    MouseMotionAction,
    VJoyAction,
)
from gremlin.types import HatDirection, InputType
from gremlin.user_script import periodic

seen: list = []


@periodic(1.0)
def nap() -> None:
    """Reads the clock, sleeps on it and reads it again."""
    seen.append(("before", clock.now(), clock.monotonic()))
    clock.sleep(2.5)
    seen.append(("after", clock.now(), clock.monotonic()))
    seen.append(
        ("elapsed", round(seen[-1][1] - seen[-2][1], 3), round(seen[-1][2] - seen[-2][2], 3))
    )


@periodic(1.0)
def negative() -> None:
    """A negative sleep is an error."""
    clock.sleep(-1)


@periodic(1.0)
def run_macros() -> None:
    """Builds a macro from every step class and runs, toggles and stops it."""
    m = Macro()
    m.is_exclusive = True
    m.tap("a")
    m.press("b")
    m.release("b")
    m.pause(0.25)
    m.add_action(
        JoystickAction("00000000-0000-0000-0000-0000000000aa", InputType.JoystickButton, 3, True)
    )
    m.add_action(
        JoystickAction("00000000-0000-0000-0000-0000000000aa", InputType.JoystickAxis, 1, 0.5)
    )
    m.add_action(VJoyAction(2, InputType.JoystickHat, 1, HatDirection.North))
    m.add_action(VJoyAction(2, InputType.JoystickHat, 2, (1, -1)))
    m.add_action(MouseMotionAction(3.9, -2))
    m.repeat = CountRepeat(3, 0.2)
    manager = MacroManager()
    manager.default_delay = 0.05
    manager.run_macro(m)
    m.repeat = HoldRepeat()
    manager.toggle_macro(m)
    manager.stop_macro(m)
    seen.append(m.id)
    seen.append(len(m.sequence))


@periodic(1.0)
def bad_key() -> None:
    """A step with a key that is neither a name nor a key object."""
    Macro().tap(5)
