# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""Condition: the true or false actions run by the state of another
input (from test/action_interaction/test_condition.py; its Tempo case is
test_condition_tempo.py).

The old test read the Logical Device's buttons in its condition; here the
condition reads the Test Stick's own button 2 (a Joystick condition)."""

from __future__ import annotations

from .harness import Gremlin


def test_basic(gremlin: Gremlin) -> None:
    gremlin.load("condition_untimed.xml")

    # Button 2 is up: the false branch maps to vJoy 2.
    gremlin.press(1)
    assert not gremlin.button(1)
    assert gremlin.button(2)
    gremlin.release(1)

    # Button 2 is down: the true branch maps to vJoy 1.
    gremlin.press(2)
    gremlin.press(1)
    assert gremlin.button(1)
    assert not gremlin.button(2)
    gremlin.release(1)


def test_release_during(gremlin: Gremlin) -> None:
    gremlin.load("condition_untimed.xml")

    gremlin.press(2)
    gremlin.press(1)
    assert gremlin.button(1)
    assert not gremlin.button(2)
    gremlin.release(2)
    # The release follows the press into the true list (05 S145).
    gremlin.release(1)
    assert not gremlin.button(1)
    assert not gremlin.button(2)

    gremlin.press(1)
    assert not gremlin.button(1)
    assert gremlin.button(2)
    gremlin.release(1)
    assert not gremlin.button(1)
    assert not gremlin.button(2)


def test_current_input(gremlin: Gremlin) -> None:
    gremlin.load("condition_untimed.xml")

    gremlin.press(3)
    assert gremlin.button(3)
    # The release follows the press into the true list, whose macro is
    # press-only, so the output stays on (05 S145). The macro runs on its own
    # thread: step the clock past its delays before looking again.
    gremlin.release(3)
    gremlin.step(200)
    assert gremlin.button(3)
