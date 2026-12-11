# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""Tempo: a short press runs one action, a long one the other
(from test/action_interaction/test_tempo.py).

The profile's own 0.2 s threshold is used: the program's clock only moves
when the test steps it, so a short press stays short however busy the PC
is (the old suite raised it to 1 s for that)."""

from __future__ import annotations

from .harness import Gremlin
from .timed import watch

THRESHOLD_MS = 200


def test_on_press_short(gremlin: Gremlin) -> None:
    gremlin.load("tempo.xml")

    # Button 2, on press: the short action follows the button.
    gremlin.press(2)
    assert gremlin.buttons() == [1]
    gremlin.step(100)
    gremlin.release(2)
    assert gremlin.buttons() == []

    # No long action after the threshold.
    assert watch(gremlin, THRESHOLD_MS * 2) == [[]]


def test_on_press_long(gremlin: Gremlin) -> None:
    gremlin.load("tempo.xml")

    gremlin.press(2)
    assert gremlin.buttons() == [1]
    gremlin.step(150)  # under the threshold
    assert gremlin.buttons() == [1]
    # The long action comes at the threshold, the short one still held.
    assert watch(gremlin, 100) == [[1], [1, 2]]

    gremlin.release(2)
    assert gremlin.buttons() == []
    # Nothing more comes.
    assert watch(gremlin, 500) == [[]]


def test_on_release_short_tap(gremlin: Gremlin) -> None:
    gremlin.load("tempo.xml")

    # Button 1, on release: a tap pulses the short action.
    assert gremlin.buttons() == []
    gremlin.tap(1)
    assert watch(gremlin, THRESHOLD_MS * 2) == [[1], []]


def test_on_release_short_hold(gremlin: Gremlin) -> None:
    gremlin.load("tempo.xml")

    gremlin.press(1)
    gremlin.step(150)  # under the threshold
    assert gremlin.buttons() == []
    gremlin.release(1)
    assert watch(gremlin, THRESHOLD_MS * 2) == [[1], []]


def test_on_release_long(gremlin: Gremlin) -> None:
    gremlin.load("tempo.xml")

    # The long action starts at the threshold, while the button is held.
    gremlin.press(1)
    assert watch(gremlin, 300) == [[], [2]]

    gremlin.release(1)
    assert gremlin.buttons() == []
    assert watch(gremlin, 300) == [[]]


def test_release_out_of_order(gremlin: Gremlin) -> None:
    gremlin.load("tempo.xml")

    # A long hold changes the mode at the threshold; the release then comes
    # in the other mode.
    assert gremlin.mode() == "Default"
    gremlin.press(3)
    gremlin.step(THRESHOLD_MS + 50)
    assert gremlin.mode() == "Second"
    gremlin.release(3)
    assert gremlin.mode() == "Second"

    gremlin.press(3)
    gremlin.step(THRESHOLD_MS + 50)
    assert gremlin.mode() == "Default"
    gremlin.release(3)
    assert gremlin.mode() == "Default"
