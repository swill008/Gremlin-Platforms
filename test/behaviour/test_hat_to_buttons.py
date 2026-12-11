# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""Hat as Buttons (4 buttons): stick hat 1's directions press vJoy buttons
(from test/action_interaction/test_hat_to_buttons.py)."""

from __future__ import annotations

from .harness import CENTER, EAST, NORTH, SOUTH, WEST, Gremlin


def test_basic(gremlin: Gremlin) -> None:
    gremlin.load("hat_to_buttons.xml")

    gremlin.hat_in(1, NORTH)
    assert gremlin.button(1)
    gremlin.hat_in(1, CENTER)
    assert not gremlin.button(1)

    gremlin.hat_in(1, EAST)
    assert gremlin.button(2)
    gremlin.hat_in(1, CENTER)
    assert not gremlin.button(2)

    # West has no action: no output button goes down (the original checks
    # that no event is sent at all).
    gremlin.hat_in(1, WEST)
    assert gremlin.buttons() == []


def test_transition(gremlin: Gremlin) -> None:
    gremlin.load("hat_to_buttons.xml")

    gremlin.hat_in(1, NORTH)
    assert gremlin.button(1)
    gremlin.hat_in(1, EAST)
    assert not gremlin.button(1)
    assert gremlin.button(2)
    gremlin.hat_in(1, CENTER)
    assert not gremlin.button(1)
    assert not gremlin.button(2)


def test_transition_multiple(gremlin: Gremlin) -> None:
    gremlin.load("hat_to_buttons.xml")

    gremlin.hat_in(1, NORTH)
    assert gremlin.button(1)
    gremlin.hat_in(1, SOUTH)
    assert gremlin.button(1)
    gremlin.hat_in(1, EAST)
    assert not gremlin.button(1)
    assert gremlin.button(2)
