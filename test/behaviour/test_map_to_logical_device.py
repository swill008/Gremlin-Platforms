# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""Map to Logical Device: an input drives a Logical Device control, and that
control's own binding sends it on to vJoy 1 (spec 06 S38 the held control and
the inverted button, S92-S94 the loop guard, 05 Map to Logical Device).

The Logical Device's controls live in its own module file, which the
harness's user folder carries (user/Gremlin Platforms/modules/Logical
Device/: axes 1-2, buttons 1-3, hat 1). The second hop (the event the action
sends) is delivered through the program's event queue, so every check waits
for it by stepping the clock in 10 ms steps and reading again."""

from __future__ import annotations

from collections.abc import Callable

from .harness import NORTH, NORTH_EAST, Gremlin

PROFILE = "amore_map_to_logical_device.xml"


def settle(gremlin: Gremlin, done: Callable[[], bool]) -> bool:
    """Steps the clock until done() holds (at most 1 s of program time)."""
    for _ in range(100):
        if done():
            return True
        gremlin.step(10)
    return done()


def test_button_reaches_vjoy_through_the_logical_device(gremlin: Gremlin) -> None:
    gremlin.load(PROFILE)
    gremlin.press(1)
    assert settle(gremlin, lambda: gremlin.button(1))
    gremlin.release(1)
    assert settle(gremlin, lambda: not gremlin.button(1))


def test_axis_reaches_vjoy_through_the_logical_device(gremlin: Gremlin) -> None:
    gremlin.load(PROFILE)
    gremlin.axis_in(1, 0.6)
    assert settle(gremlin, lambda: abs(gremlin.axis(1) - 0.6) < 0.01)
    gremlin.axis_in(1, -0.4)
    assert settle(gremlin, lambda: abs(gremlin.axis(1) + 0.4) < 0.01)


def test_absolute_mode_ignores_the_axis_scaling(gremlin: Gremlin) -> None:
    # Stick axis 2 is mapped Absolute with axis-scaling 0.5: scaling is the
    # Relative mode's speed, so the position goes through as it is (the spec
    # says nothing on this; it pins the program's behaviour).
    gremlin.load(PROFILE)
    gremlin.axis_in(2, 0.8)
    assert settle(gremlin, lambda: abs(gremlin.axis(2) - 0.8) < 0.01), gremlin.axis(2)


def test_hat_reaches_vjoy_through_the_logical_device(gremlin: Gremlin) -> None:
    gremlin.load(PROFILE)
    gremlin.hat_in(1, NORTH_EAST)
    assert settle(gremlin, lambda: gremlin.hat(1) == NORTH_EAST)
    gremlin.hat_in(1, NORTH)
    assert settle(gremlin, lambda: gremlin.hat(1) == NORTH)


def test_inverted_button_is_on_when_the_input_is_up(gremlin: Gremlin) -> None:
    # The press turns the Logical Device button off (it was off), the
    # release turns it on (06 S38: an inverted button ends on a press).
    gremlin.load(PROFILE)
    gremlin.press(2)
    gremlin.step(50)
    assert not gremlin.button(2)
    gremlin.release(2)
    assert settle(gremlin, lambda: gremlin.button(2))
    gremlin.press(2)
    assert settle(gremlin, lambda: not gremlin.button(2))


def test_a_logical_control_with_no_binding_sends_nothing(gremlin: Gremlin) -> None:
    # Stick button 3 drives Logical button 3, which nothing is bound to.
    gremlin.load(PROFILE)
    gremlin.press(3)
    gremlin.step(100)
    assert gremlin.buttons() == []
    gremlin.release(3)
