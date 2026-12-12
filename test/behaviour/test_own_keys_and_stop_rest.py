# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""Test mode's two output loops (spec 13 S34): keys the program sends come
back as keyboard input, as the keyboard hook would hear them (a Map to
Keyboard binding can start a binding on that key), and Stop puts vJoy 1 at
rest through the same recorded writes as any other output."""

from __future__ import annotations

import time
from collections.abc import Callable

from .harness import Gremlin


def _soon(check: Callable[[], bool], limit_s: float = 3.0) -> bool:
    """True once `check` holds; the key comes back to the program through a
    queue, so it may land a moment after test.send_input answers."""
    end = time.monotonic() + limit_s
    while not check():
        if time.monotonic() > end:
            return False
        time.sleep(0.02)
    return True


def test_a_key_the_program_sends_is_keyboard_input(gremlin: Gremlin) -> None:
    # Stick button 1 sends key 37; the key 37 binding sets vJoy button 2.
    gremlin.load("key_loopback.xml")

    assert not gremlin.button(2)
    gremlin.press(1)
    assert _soon(lambda: gremlin.button(2))
    gremlin.release(1)
    assert _soon(lambda: not gremlin.button(2))
    assert gremlin.presses(2) == 1


def test_stop_rests_vjoy_through_recorded_writes(gremlin: Gremlin) -> None:
    gremlin.load("key_loopback.xml")
    gremlin.press(1)
    gremlin.program.call("test.reset")
    gremlin.program.call("run.stop")

    changes = gremlin.changes()
    kinds = [c["kind"] for c in changes]
    assert kinds, "Stop wrote nothing"
    # Python's VJoy.rest: buttons, then hats, then axes, every control once.
    assert kinds == sorted(kinds, key={"button": 0, "hat": 1, "axis": 2}.get)
    assert {c["kind"] for c in changes} == {"button", "hat", "axis"}
    assert all(c["value"] in (False, [0, 0], 0.0) for c in changes)


def test_reset_clears_what_the_key_loop_wrote(gremlin: Gremlin) -> None:
    # test.reset releases stick button 1, which releases key 37, which lets go
    # of vJoy button 2: that chain is part of the reset's own rest writes, so
    # it is cleared with them and the next test starts from an empty list
    # (spec 13 S36).
    gremlin.load("key_loopback.xml")
    gremlin.press(1)
    assert _soon(lambda: gremlin.button(2))

    gremlin.program.call("test.reset")
    time.sleep(0.3)  # time for a late key to land, were it not waited for
    assert gremlin.changes() == []
    assert not gremlin.button(2)
