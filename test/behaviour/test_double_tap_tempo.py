# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""Double Tap with a Tempo on each side: a tap or a hold, single or double
(from test/action_interaction/test_double_tap_tempo.py).

The thresholds (0.1 s each) run on the program's clock, which the test
steps, so presses, releases and timers come in the same order however busy
the PC is."""

from __future__ import annotations

from .harness import Gremlin
from .timed import watch

TAP_MS = 50
# Between the two taps of a double tap: both inside the 0.1 s threshold.
GAP_MS = 20
HOLD_MS = 300
# Long enough for every timer still waiting (thresholds, pulse release).
AFTER_MS = 1000


def _hold(gremlin: Gremlin, ms: int, seen: list) -> None:
    """Button 1 held for ms; vJoy 1's buttons noted meanwhile into seen."""
    gremlin.press(1)
    seen += watch(gremlin, ms)
    gremlin.release(1)
    seen.append(sorted(gremlin.buttons()))


def _pressed_then_released(gremlin: Gremlin, seen: list, button: int) -> None:
    """button pressed then released, and nothing else, once every timer
    ran."""
    seen += watch(gremlin, AFTER_MS)
    collapsed = [s for i, s in enumerate(seen) if i == 0 or s != seen[i - 1]]
    assert collapsed == [[], [button], []], seen


def test_single_tap_short(gremlin: Gremlin) -> None:
    gremlin.load("double_tap_tempo.xml")
    seen: list[list[int]] = []
    _hold(gremlin, TAP_MS, seen)
    _pressed_then_released(gremlin, seen, 1)


def test_single_tap_long(gremlin: Gremlin) -> None:
    gremlin.load("double_tap_tempo.xml")
    seen: list[list[int]] = []
    _hold(gremlin, HOLD_MS, seen)
    _pressed_then_released(gremlin, seen, 2)


def test_double_tap_short(gremlin: Gremlin) -> None:
    gremlin.load("double_tap_tempo.xml")
    seen: list[list[int]] = []
    _hold(gremlin, TAP_MS, seen)
    seen += watch(gremlin, GAP_MS)
    _hold(gremlin, TAP_MS, seen)
    _pressed_then_released(gremlin, seen, 3)


def test_double_tap_long(gremlin: Gremlin) -> None:
    gremlin.load("double_tap_tempo.xml")
    seen: list[list[int]] = []
    _hold(gremlin, TAP_MS, seen)
    seen += watch(gremlin, GAP_MS)
    _hold(gremlin, HOLD_MS, seen)
    _pressed_then_released(gremlin, seen, 4)
