# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""Macros: their steps, repeats, and exclusive / preemptive macros
(from test/action_interaction/test_macro.py).

The profile's own times are used (default delay 0.05 s between steps,
repeat delays 0.1-0.2 s, the preemptive Pause 0.3 s): the program's clock
only moves when the test steps it (the old suite raised them for load).

Differences from the old test: vJoy 1 axis 1 starts at rest (0) in the
Hat tests, as no call sets an output directly (the old test set it to
0.12 / -0.15 first); "the default delay 0" of the old test_simple is the
profile's 0.05 s, stepped through."""

from __future__ import annotations

from typing import Any

from .harness import EAST, NORTH, SOUTH, WEST, Gremlin
from .timed import watch


def _axis(gremlin: Gremlin, number: int) -> Any:  # noqa: ANN401
    def read() -> float:
        return round(gremlin.axis(number), 2)
    return read


def _changes(first: Any, seen: list[Any]) -> list[Any]:  # noqa: ANN401
    """first, then each state in seen that differs from the one before."""
    out = [first]
    for state in seen:
        if state != out[-1]:
            out.append(state)
    return out


def test_simple(gremlin: Gremlin) -> None:
    gremlin.load("macro.xml")

    def snapshot() -> dict:
        vjoy = gremlin.outputs()["vjoy"]["1"]
        return {
            "hats": {k: list(v) for k, v in vjoy["hats"].items()},
            "buttons": sorted(vjoy["buttons"]),
            "axes": {k: round(v, 2) for k, v in vjoy["axes"].items()},
        }

    before = snapshot()
    gremlin.press(1)
    seen = _changes(before, watch(gremlin, 1000, snapshot))
    # Seven steps, one at a time (default delay between them).
    assert len(seen) == 8, seen
    last = seen[-1]
    assert last["hats"]["1"] == [1, 1]  # north-east
    assert last["hats"]["2"] == [1, 0]  # east
    assert last["buttons"] == [3]
    assert last["axes"]["2"] == 0.7
    assert last["axes"]["3"] == -0.5
    assert last["axes"]["1"] == 0.2  # relative, from 0
    assert last["axes"]["4"] == -0.1  # relative, from 0


def test_repeat(gremlin: Gremlin) -> None:
    gremlin.load("macro.xml")

    def read() -> tuple[list[int], tuple[int, int]]:
        return (sorted(gremlin.buttons()), gremlin.hat(1))

    gremlin.press(2)
    seen = _changes(([], (0, 0)), watch(gremlin, 2000, read))
    one = [([1], (0, 0)), ([1], NORTH), ([], NORTH), ([], (0, 0))]
    # Count 3: the sequence three times, then nothing.
    assert seen == [([], (0, 0))] + one * 3


def test_trigger_on_release(gremlin: Gremlin) -> None:
    gremlin.load("macro.xml")

    gremlin.press(3)
    # Nothing before the button is released.
    assert watch(gremlin, 100) == [[]]

    gremlin.release(3)
    assert _changes([], watch(gremlin, 500)) == [[], [1], []]


def test_hat_single(gremlin: Gremlin) -> None:
    gremlin.load("macro.xml")

    gremlin.hat_in(1, NORTH)
    assert _changes(0.0, watch(gremlin, 500, _axis(gremlin, 1))) == [0.0, 0.05]


def test_hat_count(gremlin: Gremlin) -> None:
    gremlin.load("macro.xml")

    gremlin.hat_in(1, EAST)
    seen = _changes(0.0, watch(gremlin, 1000, _axis(gremlin, 1)))
    assert seen == [0.0, 0.1, 0.2]


def test_hat_toggle(gremlin: Gremlin) -> None:
    gremlin.load("macro.xml")

    # Toggled on: +0.1 each repetition.
    gremlin.tap_hat(1, SOUTH)
    seen = [0.0]
    while seen[-1] < 0.4 and len(seen) < 100:
        seen = _changes(0.0, seen[1:] + watch(gremlin, 10, _axis(gremlin, 1)))
    assert seen == [0.0, 0.1, 0.2, 0.3, 0.4]

    # Toggled off before the next repetition: nothing more.
    gremlin.tap_hat(1, SOUTH)
    assert watch(gremlin, 1000, _axis(gremlin, 1)) == [0.4]


def test_hat_hold(gremlin: Gremlin) -> None:
    gremlin.load("macro.xml")

    # Held: +0.1 each repetition.
    gremlin.hat_in(1, WEST)
    seen = [0.0]
    while seen[-1] < 0.4 and len(seen) < 100:
        seen = _changes(0.0, seen[1:] + watch(gremlin, 10, _axis(gremlin, 1)))
    assert seen == [0.0, 0.1, 0.2, 0.3, 0.4]

    # Released before the next repetition: nothing more.
    gremlin.hat_in(1, (0, 0))
    assert watch(gremlin, 1000, _axis(gremlin, 1)) == [0.4]


def test_preemptive_exclusive_pauses_and_resumes_macro(gremlin: Gremlin) -> None:
    gremlin.load("macro.xml")

    # A repeating (Hold), non-exclusive macro: axis 2 +0.1.
    gremlin.press(4)
    assert _axis(gremlin, 2)() == 0.1

    # A preemptive, exclusive macro runs at once, not after it.
    gremlin.hat_in(2, NORTH)
    assert gremlin.buttons() == [3]

    # During its 0.3 s Pause the interrupted macro sends nothing, though
    # its own repeat delay (0.1 s) has passed.
    assert watch(gremlin, 250, _axis(gremlin, 2)) == [0.1]
    assert gremlin.buttons() == [3]

    # Once the preemptive macro ends, the interrupted one resumes.
    gremlin.step(100)
    assert gremlin.buttons() == []
    assert _changes(0.1, watch(gremlin, 200, _axis(gremlin, 2)))[:2] == [0.1, 0.2]

    gremlin.release(4)


def test_non_preemptive_exclusive_waits_for_running_macro(gremlin: Gremlin) -> None:
    gremlin.load("macro.xml")

    gremlin.press(4)
    assert _axis(gremlin, 2)() == 0.1

    # A non-preemptive exclusive macro waits for the running one.
    gremlin.hat_in(2, EAST)
    seen = _changes(0.1, watch(gremlin, 300, _axis(gremlin, 2)))
    assert seen[:3] == [0.1, 0.2, 0.3]
    assert gremlin.buttons() == []

    # The running macro ends: the exclusive one runs (0.1 s Pause).
    gremlin.release(4)
    assert _changes([], watch(gremlin, 500)) == [[], [4], []]
