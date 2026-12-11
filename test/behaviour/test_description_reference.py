# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""Description and Reference.

Description is a note on a binding: it sends nothing and changes no other
action's output (05, Description). Reference is a placeholder the editor
turns into the picked action, so a saved profile never holds one (05 S60,
S61, S99, Q3: its `_to_xml` writes nothing); what it makes is a library
action used by two inputs. That is the part tested here: one action, two
inputs (05 S60, S62)."""

from __future__ import annotations

from .harness import Gremlin

PROFILE = "amore_description_reference.xml"


def test_description_next_to_a_map_changes_no_output(gremlin: Gremlin) -> None:
    gremlin.load(PROFILE)
    gremlin.press(1)
    assert gremlin.buttons() == [1]
    gremlin.release(1)
    assert gremlin.buttons() == []


def test_description_next_to_an_axis_map_changes_no_output(gremlin: Gremlin) -> None:
    gremlin.load(PROFILE)
    gremlin.axis_in(1, 0.5)
    assert abs(gremlin.axis(1) - 0.5) < 0.01


def test_description_alone_sends_nothing(gremlin: Gremlin) -> None:
    # Button 4 holds only a Description (the same one button 1 has).
    gremlin.load(PROFILE)
    gremlin.press(4)
    assert gremlin.buttons() == []
    assert gremlin.axis(1) == 0.0
    gremlin.release(4)


def test_one_action_on_two_inputs_works_from_both(gremlin: Gremlin) -> None:
    # Buttons 2 and 3 both use the one library action (what Reference >
    # Share makes): each sends vJoy button 5.
    gremlin.load(PROFILE)
    gremlin.press(2)
    assert gremlin.button(5)
    gremlin.release(2)
    assert not gremlin.button(5)
    gremlin.press(3)
    assert gremlin.button(5)
    gremlin.release(3)
    assert not gremlin.button(5)
