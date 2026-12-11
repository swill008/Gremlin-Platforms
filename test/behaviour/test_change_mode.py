# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""Change Mode seen from the outputs: which mode's binding answers an
input, Switch to the current mode, Cycle through modes that don't include
the current one, and an activation let go after a mode change (06 S38).
The mode names and stacks themselves are covered by test_modes.py; the mode
is read from the control API's `state`."""

from __future__ import annotations

from .harness import Gremlin

PROFILE = "aother_change_mode.xml"


def test_each_mode_has_its_own_binding_for_an_input(gremlin: Gremlin) -> None:
    gremlin.load(PROFILE)
    assert gremlin.mode() == "Default"

    # Button 3 is vJoy 1 in Default, 2 in Parent, 4 in Other.
    gremlin.tap(3)
    assert gremlin.buttons() == []
    gremlin.press(3)
    assert gremlin.buttons() == [1]
    gremlin.release(3)

    gremlin.tap(1)  # Switch to Parent
    assert gremlin.mode() == "Parent"
    gremlin.press(3)
    assert gremlin.buttons() == [2]
    gremlin.release(3)
    assert gremlin.buttons() == []

    gremlin.tap(4)  # Switch to Default
    assert gremlin.mode() == "Default"
    gremlin.press(3)
    assert gremlin.buttons() == [1]
    gremlin.release(3)

    gremlin.tap(7)  # Switch to Other
    assert gremlin.mode() == "Other"
    gremlin.press(3)
    assert gremlin.buttons() == [4]
    gremlin.release(3)


def test_a_child_mode_inherits_the_parents_bindings(gremlin: Gremlin) -> None:
    gremlin.load(PROFILE)
    gremlin.tap(1)
    gremlin.tap(1)  # Parent -> Child
    assert gremlin.mode() == "Child"

    gremlin.press(3)  # only Parent binds 3
    assert gremlin.buttons() == [2]
    gremlin.release(3)
    gremlin.press(6)  # only Child binds 6
    assert gremlin.buttons() == [3]
    gremlin.release(6)


def test_a_binding_of_a_child_is_not_seen_by_the_parent(gremlin: Gremlin) -> None:
    gremlin.load(PROFILE)
    gremlin.tap(1)
    assert gremlin.mode() == "Parent"

    gremlin.press(6)
    assert gremlin.buttons() == []
    gremlin.release(6)


def test_switch_to_the_current_mode_changes_nothing(gremlin: Gremlin) -> None:
    gremlin.load(PROFILE)
    gremlin.tap(1)
    assert gremlin.mode() == "Parent"

    gremlin.tap(5)  # Switch to Parent while in Parent
    assert gremlin.mode() == "Parent"
    gremlin.tap(4)
    assert gremlin.mode() == "Default"


def test_cycle_starts_at_the_first_mode_when_the_current_is_not_in_it(
    gremlin: Gremlin,
) -> None:
    gremlin.load(PROFILE)
    assert gremlin.mode() == "Default"

    # Default isn't in the cycle (Parent, Other): the first press goes to the
    # first one, then it follows the list and wraps.
    expected = ["Parent", "Other", "Parent", "Other"]
    for name in expected:
        gremlin.tap(2)
        assert gremlin.mode() == name


def test_a_button_held_over_a_mode_change_is_released_in_its_press_mode(
    gremlin: Gremlin,
) -> None:
    gremlin.load(PROFILE)

    # 06 S38: the release goes to the binding of the mode where the press was.
    gremlin.press(3)  # vJoy 1 in Default
    assert gremlin.buttons() == [1]
    gremlin.tap(1)  # to Parent while 3 is held
    assert gremlin.mode() == "Parent"
    gremlin.release(3)
    assert gremlin.buttons() == []


def test_a_change_runs_on_the_press_only(gremlin: Gremlin) -> None:
    gremlin.load(PROFILE)

    gremlin.press(1)
    assert gremlin.mode() == "Parent"
    gremlin.release(1)
    assert gremlin.mode() == "Parent"
