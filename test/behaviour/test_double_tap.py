# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""Double Tap: one action for a single tap, another for a double tap
(from test/action_interaction/test_double_tap.py).

The profile's own 0.1 s double-tap time is used: the program's clock only
moves when the test steps it, so two quick taps stay a double tap however
busy the PC is (the old suite raised it to 1 s for that). The old
"double-tap timer ran out" count is read as program time stepped past the
double-tap time."""

from __future__ import annotations

from .harness import Gremlin
from .timed import watch

THRESHOLD_MS = 100
EXCLUSIVE = 1  # Test Stick button 1
COMBINED = 2  # Test Stick button 2


def test_exclusive_single(gremlin: Gremlin) -> None:
    gremlin.load("double_tap.xml")

    # A tap: the single action pulses once the double-tap time is out.
    gremlin.tap(EXCLUSIVE)
    assert gremlin.buttons() == []
    assert watch(gremlin, THRESHOLD_MS * 3) == [[], [1], []]

    # Held past the double-tap time: pressed then, released with the button.
    gremlin.press(EXCLUSIVE)
    assert watch(gremlin, THRESHOLD_MS + 50) == [[], [1]]
    gremlin.release(EXCLUSIVE)
    assert gremlin.buttons() == []

    # Nothing more comes.
    assert watch(gremlin, 500) == [[]]


def test_exclusive_double(gremlin: Gremlin) -> None:
    gremlin.load("double_tap.xml")

    gremlin.tap(EXCLUSIVE)
    gremlin.step(20)
    # The second press: the double action follows the button.
    gremlin.press(EXCLUSIVE)
    assert gremlin.buttons() == [2]
    gremlin.release(EXCLUSIVE)
    assert gremlin.buttons() == []
    # No single action once the double-tap time is out.
    assert watch(gremlin, THRESHOLD_MS * 3) == [[]]


def test_combined_single(gremlin: Gremlin) -> None:
    gremlin.load("double_tap.xml")

    # A tap: the single action follows the button.
    gremlin.press(COMBINED)
    assert gremlin.buttons() == [1]
    gremlin.release(COMBINED)
    assert gremlin.buttons() == []

    # The double-tap time runs out: nothing more.
    assert watch(gremlin, THRESHOLD_MS + 50) == [[]]

    # Held past the double-tap time.
    gremlin.press(COMBINED)
    assert watch(gremlin, THRESHOLD_MS + 50) == [[1]]
    gremlin.release(COMBINED)
    assert gremlin.buttons() == []

    # Nothing more comes.
    assert watch(gremlin, 500) == [[]]


def test_combined_double(gremlin: Gremlin) -> None:
    gremlin.load("double_tap.xml")

    gremlin.press(COMBINED)
    assert gremlin.buttons() == [1]
    gremlin.release(COMBINED)
    assert gremlin.buttons() == []
    gremlin.step(20)
    # The second press: the single action again, and the double one.
    gremlin.press(COMBINED)
    assert gremlin.buttons() == [1, 2]
    gremlin.release(COMBINED)
    # Both released with the button (the old suite: OUT 1 then OUT 2
    # released), and nothing more.
    assert gremlin.buttons() == []
    assert watch(gremlin, THRESHOLD_MS * 3) == [[]]
