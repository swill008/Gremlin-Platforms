# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""Pause and Resume: button 1 pauses, button 2 resumes, button 3 toggles
(from test/action_interaction/test_pause_resume.py).

The state of the pause isn't in the control API's `state`, so it is read
the way a player sees it: button 4 is a plain remap to vJoy button 4, and
while the program is paused it does nothing."""

from __future__ import annotations

from .harness import Gremlin


def _paused(gremlin: Gremlin) -> bool:
    """True when a press of the probe button 4 doesn't reach vJoy."""
    gremlin.press(4)
    reached = gremlin.button(4)
    gremlin.release(4)
    assert not gremlin.button(4)
    return not reached


def test_pause_resume(gremlin: Gremlin) -> None:
    gremlin.load("pause_resume.xml")

    assert not _paused(gremlin)
    gremlin.press(1)
    assert _paused(gremlin)
    gremlin.press(2)
    assert not _paused(gremlin)


def test_pause_resume_repeat(gremlin: Gremlin) -> None:
    gremlin.load("pause_resume.xml")

    assert not _paused(gremlin)
    gremlin.press(1)
    assert _paused(gremlin)
    gremlin.release(1)
    gremlin.press(1)
    assert _paused(gremlin)
    gremlin.press(2)
    assert not _paused(gremlin)


def test_toggle(gremlin: Gremlin) -> None:
    gremlin.load("pause_resume.xml")

    assert not _paused(gremlin)
    for expected in (True, False, True, False):
        gremlin.press(3)
        assert _paused(gremlin) is expected
        gremlin.release(3)
