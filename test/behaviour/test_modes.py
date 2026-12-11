# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""Change Mode: switch, cycle, previous, temporary, with and without
inheritance; the mode is read from the control API's state
(from test/action_interaction/test_modes.py)."""

from __future__ import annotations

from .harness import EAST, NORTH, Gremlin


def test_simple(gremlin: Gremlin) -> None:
    gremlin.load("modes.xml")
    assert gremlin.mode() == "Default"

    # Switch modes directly.
    gremlin.tap(1)
    assert gremlin.mode() == "Parent"
    gremlin.tap(1)
    assert gremlin.mode() == "Child 1"
    gremlin.tap(2)

    # Back up by unwinding, which uses inheritance.
    assert gremlin.mode() == "Parent"
    gremlin.tap(2)
    assert gremlin.mode() == "Default"

    # No action in a mode without a parent.
    gremlin.tap(2)
    assert gremlin.mode() == "Default"


def test_cycling(gremlin: Gremlin) -> None:
    gremlin.load("modes.xml")
    gremlin.tap(1)
    assert gremlin.mode() == "Parent"

    sequence = ["Child 1", "Child Child 1", "Child 2", "Parent"]
    for i in range(10):
        gremlin.tap(3)
        assert gremlin.mode() == sequence[i % len(sequence)]


def test_previous(gremlin: Gremlin) -> None:
    gremlin.load("modes.xml")
    gremlin.tap(1)
    assert gremlin.mode() == "Parent"

    gremlin.tap_hat(1, NORTH)
    assert gremlin.mode() == "Child 2"
    for _ in range(4):
        gremlin.tap_hat(1, EAST)
        assert gremlin.mode() == "Parent"
        gremlin.tap_hat(1, EAST)
        assert gremlin.mode() == "Child 2"


def test_temporary_inheritance(gremlin: Gremlin) -> None:
    gremlin.load("modes.xml")
    gremlin.tap(1)
    assert gremlin.mode() == "Parent"

    gremlin.press(4)
    assert gremlin.mode() == "Child Child 1"
    gremlin.release(4)
    assert gremlin.mode() == "Parent"


def test_temporary_no_inheritance(gremlin: Gremlin) -> None:
    gremlin.load("modes.xml")

    gremlin.press(2)
    assert gremlin.mode() == "Independant"
    gremlin.release(2)
    assert gremlin.mode() == "Default"


def test_temporary_tricky(gremlin: Gremlin) -> None:
    gremlin.load("modes.xml")

    gremlin.press(3)
    assert gremlin.mode() == "Parent"
    gremlin.tap(1)
    assert gremlin.mode() == "Child 1"
    gremlin.tap(2)
    assert gremlin.mode() == "Parent"
    gremlin.release(3)
    assert gremlin.mode() == "Default"
