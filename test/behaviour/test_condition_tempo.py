# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""A Condition (Test Stick button 4 pressed) in front of a Tempo
(from test/action_interaction/test_condition.py::test_condition_with_tempo).

condition_tempo.xml is the part of the old condition.xml that test uses:
button 2's Condition, its Tempo (on release, threshold 0.5 s) and the two
Map to vJoy actions; the old Logical Device check on input 4 is a Test
Stick check here."""

from __future__ import annotations

from .harness import Gremlin
from .timed import watch

THRESHOLD_MS = 500


def test_condition_with_tempo(gremlin: Gremlin) -> None:
    gremlin.load("condition_tempo.xml")

    # Short press: the short action pulses on release.
    gremlin.press(4)
    gremlin.press(2)
    gremlin.release(2)
    assert watch(gremlin, 200) == [[1], []]

    # Long press: the long action at the threshold.
    gremlin.press(4)
    gremlin.press(2)
    gremlin.step(THRESHOLD_MS - 50)
    assert gremlin.buttons() == []
    gremlin.step(100)
    assert gremlin.buttons() == [2]

    gremlin.release(4)
    gremlin.release(2)
    assert watch(gremlin, 200)[-1] == []
