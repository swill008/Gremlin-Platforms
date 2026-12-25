# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""Trial 9 check A3 (8b 17, FL 57, 57B): a Tempo or a Double Tap shared by two
controls never leaves a vJoy button held after overlapping presses, and a press
that reaches an on-press Tempo twice lets go of its long button at that control's
next release. Spec: 06 S191 (held vJoy buttons count their sources; a reset holds
what it sends until that control's next release, D-06-RESET-HOLDS, question 19 a),
16 S198 (one memory for each box, two controls share it).

The fixture is `profiles/shared_tempo.xml`, HAND-MADE for this check from the
repo's own `tempo.xml` and `double_tap.xml` (the converter's test files hold only old
version 16 shapes, which the converter splits into one copy for each place, and no
version 17 file with a shared box). It has no user data and is version 17, so the
converter never runs on it: Stick buttons 1 and 2 both connect to one on-press Tempo
(short vJoy 1, long vJoy 2); button 3 connects TWICE to another on-press Tempo (short
vJoy 3, long vJoy 4); buttons 5 and 6 share a combined Double Tap (vJoy 5 and 6);
buttons 7 and 8 share an exclusive one (vJoy 7 and 8). The test first asserts the file
loaded unchanged (the same boxes and the same connections after a save), then runs
the program's clock (`test.step_clock`, no waiting) and reads vJoy 1.

Every test fails on a build before pf9/f57 and f57b: a vJoy button of the shared box
stays held after the last release (`gremlin.buttons()` is not []).
"""

from __future__ import annotations

import pathlib
from xml.etree import ElementTree

import pytest

from .harness import PROFILES, Gremlin
from .timed import watch

NAME = "shared_tempo.xml"
THRESHOLD_MS = 200  # the Tempos' own 0.2 s


def structure(path: pathlib.Path) -> tuple[dict, dict]:
    """The boxes (id: kind and the connections they send along, by point) and the
    inputs (device, input number, mode: the boxes the binding's connections reach)."""
    root = ElementTree.parse(path).getroot()
    boxes = {
        a.get("id", "").lower(): (
            a.get("type"),
            sorted(
                (c.get("point") or "", c.get("to", "").lower())
                for c in a.iter("connect")
            ),
        )
        for a in root.iter("action")
    }
    inputs = {
        (i.findtext("device-id"), i.findtext("input-id"), i.findtext("mode")): sorted(
            c.get("to", "").lower() for c in i.iter("connect")
        )
        for i in root.iter("input")
    }
    return boxes, inputs


def test_the_fixture_loads_unchanged_as_version_17(gremlin: Gremlin) -> None:
    """A3's precondition: the shared boxes stay shared. After the load and a save, the
    file has the same boxes, the same connections, and button 1 and 2 reach the one
    Tempo, button 3 reaches its Tempo twice. Fails if a load split the Tempo into one
    copy for each place (the converter's rule), or dropped the second connection."""
    gremlin.load(NAME)
    assert gremlin.state().get("unsaved") is False, gremlin.state()
    gremlin.program.call("profile.save")
    saved = structure(gremlin.folder / NAME)
    assert saved == structure(PROFILES / NAME)
    boxes, inputs = saved
    stick = "7e570001-0001-7e57-7e57-000000000001"
    first, second, twice = (inputs[(stick, n, "Default")] for n in ("1", "2", "3"))
    assert first == second and len(first) == 1, (first, second)
    assert len(twice) == 2 and twice[0] == twice[1], twice
    kinds = sorted(kind for kind, _ in boxes.values() if kind != "map-to-vjoy")
    assert kinds == ["double-tap", "double-tap", "tempo", "tempo"], kinds


@pytest.mark.parametrize(
    ("first_release", "second_release"), [(1, 2), (2, 1)], ids=["in order", "reversed"]
)
def test_overlapping_presses_of_a_shared_tempo_leave_nothing_held(
    gremlin: Gremlin, first_release: int, second_release: int
) -> None:
    """06 S191, 16 S198, FL 57: press 1, then 2 while 1 is down (the second press resets
    the shared Tempo and sends its long action, vJoy 2, as the Tempo's own test reads
    it), then release both in either order: no vJoy button of the Tempo stays down,
    and none comes later. Fails on a build before f57: vJoy 1 or 2 is still held."""
    gremlin.load(NAME)
    gremlin.press(1)
    assert gremlin.buttons() == [1]
    gremlin.press(2)
    assert sorted(gremlin.buttons()) == [1, 2], gremlin.buttons()  # the reset sent long
    gremlin.release(first_release)
    gremlin.release(second_release)
    assert watch(gremlin, THRESHOLD_MS * 3)[-1] == []
    assert gremlin.buttons() == []
    assert gremlin.presses(1) >= 1 and gremlin.presses(2) >= 1


def test_a_long_press_then_the_other_control_leaves_nothing_held(
    gremlin: Gremlin,
) -> None:
    """06 S191, FL 57: control 1 is held past the threshold (the long action, vJoy 2,
    is down), control 2 presses (a reset), both let go: nothing stays down. Fails on a
    build before f57: the long button, or the short one, stays held."""
    gremlin.load(NAME)
    gremlin.press(1)
    gremlin.step(THRESHOLD_MS + 50)
    assert sorted(gremlin.buttons()) == [1, 2], gremlin.buttons()  # the long press came
    gremlin.press(2)
    gremlin.release(1)
    gremlin.release(2)
    assert watch(gremlin, THRESHOLD_MS * 3)[-1] == []
    assert gremlin.buttons() == []


def test_a_press_reaching_an_on_press_tempo_twice_lets_go_at_the_release(
    gremlin: Gremlin,
) -> None:
    """06 S191 (D-06-RESET-HOLDS, question 19 a), FL 57B: button 3 reaches its on-press
    Tempo by two connections, so the second reach is a reset that sends the long
    action (vJoy 4): short (vJoy 3) and long are down while the button is held, and
    the next release of button 3 lets go of both, with no later press. Fails on a
    build before f57b: the long button stays held after the release."""
    gremlin.load(NAME)
    gremlin.press(3)
    assert sorted(gremlin.buttons()) == [3, 4], gremlin.buttons()
    gremlin.step(THRESHOLD_MS + 50)
    gremlin.release(3)
    assert gremlin.buttons() == []
    assert watch(gremlin, THRESHOLD_MS * 3)[-1] == []
    assert gremlin.presses(4) >= 1


def test_overlapping_presses_of_a_shared_combined_double_tap_leave_nothing_held(
    gremlin: Gremlin,
) -> None:
    """06 S191, FL 57: buttons 5 and 6 share one combined Double Tap; press 5, press 6,
    release 5, release 6: after the double-tap time nothing is held. Fails on a build
    before f57: a vJoy button of the Double Tap (5 or 6) stays down."""
    gremlin.load(NAME)
    gremlin.press(5)
    gremlin.press(6)
    # The combined state has no transition for a press: it resets, sends both points.
    assert sorted(gremlin.buttons()) == [5, 6], gremlin.buttons()
    gremlin.release(5)
    gremlin.release(6)
    assert watch(gremlin, 600)[-1] == []
    assert gremlin.buttons() == []


def test_overlapping_presses_of_a_shared_exclusive_double_tap_leave_nothing_held(
    gremlin: Gremlin,
) -> None:
    """06 S191, FL 57: the same with an exclusive Double Tap (buttons 7 and 8): its
    single and double pulses all end, and nothing stays held after the double-tap
    time. Fails on a build before f57: vJoy 7 or 8 stays down."""
    gremlin.load(NAME)
    gremlin.press(7)
    gremlin.press(8)
    # The second press resets the shared Double Tap: it sends along both points.
    assert sorted(gremlin.buttons()) == [7, 8], gremlin.buttons()
    gremlin.release(7)
    gremlin.release(8)
    states = watch(gremlin, 600)
    assert states[-1] == [] and gremlin.buttons() == [], states
