# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""Plain remaps: buttons, axes and hats follow their input
(from test/action_interaction/test_basics.py)."""

from __future__ import annotations

import pytest

from .harness import NORTH_WEST, SOUTH_EAST, Gremlin


def test_simple(gremlin: Gremlin) -> None:
    gremlin.load("remap_basic.xml")

    gremlin.press(1)
    assert gremlin.button(1)
    gremlin.release(1)
    assert not gremlin.button(1)

    gremlin.axis_in(1, 0.5)
    assert gremlin.axis(1) == pytest.approx(0.5, abs=0.001)
    gremlin.axis_in(1, -0.5)
    assert gremlin.axis(1) == pytest.approx(-0.5, abs=0.001)

    gremlin.hat_in(1, NORTH_WEST)
    assert gremlin.hat(1) == NORTH_WEST
    gremlin.hat_in(1, SOUTH_EAST)
    assert gremlin.hat(1) == SOUTH_EAST


def test_tap_releases_the_output(gremlin: Gremlin) -> None:
    """The untimed half of test_button_advanced: after a tap the output is
    up (the held-for-2-s half is timed: second wave)."""
    gremlin.load("remap_basic.xml")

    gremlin.tap(1)
    assert not gremlin.button(1)


def test_remap_inverse(gremlin: Gremlin) -> None:
    gremlin.load("remap_invert.xml")

    gremlin.press(1)
    assert not gremlin.button(1)
    gremlin.release(1)
    assert gremlin.button(1)
