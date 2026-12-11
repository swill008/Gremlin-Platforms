# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""A button's release goes where its press went, even after a mode change
(from test/action_interaction/test_button_auto_release.py).

Button 1 switches between the modes Default and Other; button 2 maps to
vJoy button 1 in Default and vJoy button 2 in Other."""

from __future__ import annotations

from .harness import Gremlin


def _check(gremlin: Gremlin, mode: str, buttons: list[int]) -> None:
    assert gremlin.mode() == mode
    assert sorted(gremlin.buttons()) == buttons


def test_simple(gremlin: Gremlin) -> None:
    gremlin.load("button_auto_release.xml")
    _check(gremlin, "Default", [])

    gremlin.press(1)
    _check(gremlin, "Other", [])

    gremlin.press(2)
    _check(gremlin, "Other", [2])
    gremlin.release(2)
    _check(gremlin, "Other", [])

    gremlin.press(2)
    _check(gremlin, "Other", [2])

    # Back to Default while button 2 is held (button 1 pressed again, as
    # the old test does): vJoy button 2 stays down until its release.
    gremlin.press(1)
    _check(gremlin, "Default", [2])

    gremlin.release(2)
    _check(gremlin, "Default", [])
