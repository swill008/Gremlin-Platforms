# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""Condition on an axis and on a hat, read from a saved profile: it works as
its binding's input type (05 S164), so it checks again on every move or push
and switches lists as soon as its test changes (05 S145).

Axis 1: button 2 down maps to vJoy axis 1, up to vJoy axis 2.
Hat 1: button 3 down maps to vJoy hat 1, up to nothing."""

from __future__ import annotations

from .harness import CENTER, EAST, NORTH, SOUTH, Gremlin


def _writes_since(gremlin: Gremlin, start: int) -> list[dict]:
    return gremlin.changes()[start:]


def test_axis_switches_lists_mid_move(gremlin: Gremlin) -> None:
    gremlin.load("condition_axis_hat.xml")

    gremlin.press(2)
    gremlin.axis_in(1, 0.5)
    assert abs(gremlin.axis(1) - 0.5) < 0.01
    assert abs(gremlin.axis(2)) < 0.01

    # The test turns false while the axis is held: the next move, even one
    # back to the centre, goes to the false list (vJoy axis 2), not to the
    # list the last move took.
    gremlin.release(2)
    start = len(gremlin.changes())
    gremlin.axis_in(1, 0.0)
    axis_writes = [c for c in _writes_since(gremlin, start) if c["kind"] == "axis"]
    assert axis_writes, "the move wrote no axis"
    assert axis_writes[-1]["id"] == 2, axis_writes

    gremlin.axis_in(1, -0.4)
    assert abs(gremlin.axis(2) + 0.4) < 0.01

    # And back again on the following move once the test is true.
    gremlin.press(2)
    gremlin.axis_in(1, 0.25)
    assert abs(gremlin.axis(1) - 0.25) < 0.01
    assert abs(gremlin.axis(2) + 0.4) < 0.01


def test_hat_rechecks_on_every_push(gremlin: Gremlin) -> None:
    gremlin.load("condition_axis_hat.xml")

    gremlin.press(3)
    gremlin.hat_in(1, NORTH)
    assert gremlin.hat(1) == NORTH

    # The test turns false while the hat is held: the next push goes to the
    # (empty) false list, and the true list is centred first.
    gremlin.release(3)
    gremlin.hat_in(1, EAST)
    assert gremlin.hat(1) == CENTER

    # True again: the next push maps once more.
    gremlin.press(3)
    gremlin.hat_in(1, SOUTH)
    assert gremlin.hat(1) == SOUTH
    gremlin.hat_in(1, CENTER)
    assert gremlin.hat(1) == CENTER
