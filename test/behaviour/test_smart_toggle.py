# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""Smart Toggle: a short press toggles, a press held past the delay holds
(from test/action_interaction/test_smart_toggle.py; delay 0.2 s in the
profile)."""

from __future__ import annotations

from .harness import Gremlin
from .timed import watch


def test_short_press(gremlin: Gremlin) -> None:
    gremlin.load("smart_toggle.xml")

    # Tapping the button toggles the output on and off.
    assert gremlin.buttons() == []
    gremlin.press(1)
    assert gremlin.buttons() == [1]
    gremlin.release(1)
    assert gremlin.buttons() == [1]
    gremlin.press(1)
    assert gremlin.buttons() == [1]
    gremlin.release(1)
    assert gremlin.buttons() == []

    # A short hold doesn't trigger the held behaviour: toggled on.
    gremlin.press(1)
    gremlin.step(100)
    gremlin.release(1)
    assert gremlin.buttons() == [1]

    # Nothing more comes.
    assert watch(gremlin, 500) == [[1]]


def test_long_press(gremlin: Gremlin) -> None:
    gremlin.load("smart_toggle.xml")

    # Held and released after the delay: hold instead of toggle.
    assert gremlin.buttons() == []
    gremlin.press(1)
    assert watch(gremlin, 250) == [[1]]
    gremlin.release(1)
    assert gremlin.buttons() == []

    # Nothing more comes.
    assert watch(gremlin, 500) == [[]]
