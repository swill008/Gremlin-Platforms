# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""Map to Keyboard: a button sends keys, read from the keyboard events the
program sent (test.read_outputs, `keyboard`: scan_code, extended, pressed)
(from test/action_interaction/test_map_to_keyboard.py; its commented-out
timing benchmark isn't ported)."""

from __future__ import annotations

from .harness import Gremlin

# Scan codes in the profile (the keys the old test named).
K = (37, False)
RIGHT_SHIFT = (54, True)
M = (50, False)
O = (24, False)  # noqa: E741


def _keys(gremlin: Gremlin) -> list[tuple[int, bool, bool]]:
    return [
        (e["scan_code"], e["extended"], e["pressed"])
        for e in gremlin.outputs()["keyboard"]
    ]


def _held(gremlin: Gremlin) -> set[tuple[int, bool]]:
    """The keys that are down now, from the events in order."""
    down: set[tuple[int, bool]] = set()
    for code, extended, pressed in _keys(gremlin):
        (down.add if pressed else down.discard)((code, extended))
    return down


def test_single_key(gremlin: Gremlin) -> None:
    gremlin.load("map_to_keyboard.xml")

    assert _held(gremlin) == set()
    gremlin.press(1)
    assert _held(gremlin) == {K}
    gremlin.release(1)
    assert _held(gremlin) == set()
    assert _keys(gremlin) == [(*K, True), (*K, False)]


def test_key_combination(gremlin: Gremlin) -> None:
    gremlin.load("map_to_keyboard.xml")

    gremlin.press(2)
    assert _held(gremlin) == {RIGHT_SHIFT, M}
    # Modifiers go down first and come up last.
    keys = _keys(gremlin)
    assert [k[2] for k in keys] == [True, True]
    assert keys[0][:2] == RIGHT_SHIFT

    gremlin.release(2)
    assert _held(gremlin) == set()
    keys = _keys(gremlin)
    assert [k[2] for k in keys] == [True, True, False, False]
    assert keys[-1][:2] == RIGHT_SHIFT


def test_sequential(gremlin: Gremlin) -> None:
    gremlin.load("map_to_keyboard.xml")

    assert _held(gremlin) == set()
    for expected in ({O}, set(), {O}, set()):
        gremlin.tap(3)
        assert _held(gremlin) == expected
