# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""Chain: each press runs the next step; a pause longer than the timeout
starts again from the first (from test/action_interaction/test_chain.py).

Chain reads the program's clock (gremlin.clock), so the pauses are
test.step_clock steps, not waits: the profile's own 0.2 s timeout works
here, and the "no early timeout" check needs no larger one."""

from __future__ import annotations

from .harness import Gremlin


def _step_presses(gremlin: Gremlin, button: int) -> None:
    """Button 1 pressed and released: vJoy `button` follows it."""
    gremlin.press(1)
    assert gremlin.buttons() == [button]
    gremlin.release(1)
    assert gremlin.buttons() == []


def test_cycling_wrap_around(gremlin: Gremlin) -> None:
    gremlin.load("chain.xml")

    for button in (1, 2, 3, 1):
        _step_presses(gremlin, button)
    # Nothing else is sent afterwards.
    assert gremlin.buttons() == []


def test_no_early_timeout(gremlin: Gremlin) -> None:
    gremlin.load("chain.xml")

    _step_presses(gremlin, 1)
    gremlin.step(150)  # under the 0.2 s timeout
    _step_presses(gremlin, 2)


def test_timeout_reset(gremlin: Gremlin) -> None:
    gremlin.load("chain.xml")

    _step_presses(gremlin, 1)
    gremlin.step(300)  # past the 0.2 s timeout
    _step_presses(gremlin, 1)
