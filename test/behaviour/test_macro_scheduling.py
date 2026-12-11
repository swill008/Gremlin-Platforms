# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""Macro scheduling: Hold, Toggle and Count repeats, exclusive and
preemptive macros, and Stop (05 S92, S147-S150, S85)
(from test/action_interaction/test_macro_scheduling.py, itself from
upstream's test_macro_scheduling.py).

macro_scheduling.xml: Test Stick buttons 1-10 are the inputs, vJoy 1
buttons 21-30 and axis 5 (the old Logical Device axis 21) the outputs,
key K (scan code 37) for Map to Keyboard. Times are the profile's own
(repeat delays 5 s, Pauses 0.1-1.5 s, default delay 0), stepped on the
program's clock. Stop follows our rule (05 S92): a running macro ends at
once, its last steps do not run."""

from __future__ import annotations

import time

import pytest

from .harness import Gremlin
from .timed import watch

HOLD = 1  # Hold pulse every 5 s -> 21
TOGGLE = 2  # Toggle pulse every 5 s -> 22
EXCLUSIVE = 3  # Exclusive pulse -> 23
PREEMPTIVE = 4  # Preemptive (and exclusive) pulse -> 24
LONG_PAUSE = 5  # 1.5 s pause between press and release -> 30
HOLD_AND_RELEASE = 6  # Hold pulse -> 26, release macro -> 27
MAP_TO_K = 7  # Map to Keyboard, key K
BOTH_EDGES = 8  # Hold on press and release every 0.2 s -> axis 5 (+0.1)
EMPTY_THEN_MACRO = 9  # an empty macro, then a macro -> 28
COUNT = 10  # Count 1 every 5 s -> 29

OUT_AXIS = 5
K_SCAN_CODE = 37
# The Pauses in the profile: 0.3 s (21, 22, 23, 26), 0.1 s (24).
PAUSE_MS = 300
# Well under the 5 s repeat delay a restart must beat.
SOON_MS = 2000
# Nothing more comes: longer than any step that could follow.
QUIET_MS = 800


def _changes(gremlin: Gremlin, ms: int) -> list[list[int]]:
    """vJoy 1's pressed buttons now and at each change over ms."""
    return watch(gremlin, ms)


def _runs_back_to_back(gremlin: Gremlin, button: int) -> None:
    """Two runs of a press, 0.3 s Pause, release macro, the second started
    by the first ending: with no default delay the first run's release and
    the second's press come at the same program time, so the button reads
    down for both Pauses and goes up only at the second's end."""
    assert _changes(gremlin, PAUSE_MS * 2 - 10) == [[button]]
    assert _changes(gremlin, 20) == [[button], []]


def _k_down(gremlin: Gremlin) -> bool:
    down = False
    for key in gremlin.outputs()["keyboard"]:
        if key["scan_code"] == K_SCAN_CODE:
            down = key["pressed"]
    return down


def _stop(gremlin: Gremlin) -> None:
    gremlin.program.call("run.stop")


def test_hold_macro_restarts_after_release(gremlin: Gremlin) -> None:
    gremlin.load("macro_scheduling.xml")
    gremlin.press(HOLD)
    assert _changes(gremlin, PAUSE_MS + 50) == [[21], []]

    # Released and pressed again during the 5 s repeat delay: the delay
    # ends at once and the new run starts at the same program time (S147).
    gremlin.release(HOLD)
    gremlin.press(HOLD)
    assert _changes(gremlin, SOON_MS) == [[21], []]


def test_hold_macro_finishes_repetition_before_restarting(gremlin: Gremlin) -> None:
    gremlin.load("macro_scheduling.xml")
    gremlin.press(HOLD)
    assert gremlin.buttons() == [21]

    # Released and pressed again during the repetition's pause: it ends
    # its repetition, then starts again.
    gremlin.release(HOLD)
    gremlin.press(HOLD)
    assert gremlin.buttons() == [21]
    _runs_back_to_back(gremlin, 21)


def test_hold_macro_never_runs_during_exclusive_macro(gremlin: Gremlin) -> None:
    gremlin.load("macro_scheduling.xml")
    gremlin.press(EXCLUSIVE)
    assert gremlin.buttons() == [23]

    # Released before it ever started: it never runs.
    gremlin.press(HOLD)
    gremlin.release(HOLD)
    assert _changes(gremlin, PAUSE_MS + QUIET_MS) == [[23], []]


def test_hold_macro_runs_after_exclusive_macro(gremlin: Gremlin) -> None:
    gremlin.load("macro_scheduling.xml")
    gremlin.press(EXCLUSIVE)
    assert gremlin.buttons() == [23]

    gremlin.press(HOLD)
    assert _changes(gremlin, PAUSE_MS * 2 + 50) == [[23], [21], []]


def test_toggle_macro_never_runs_during_exclusive_macro(gremlin: Gremlin) -> None:
    gremlin.load("macro_scheduling.xml")
    gremlin.press(EXCLUSIVE)
    assert gremlin.buttons() == [23]

    # On and off again while it waits (S148).
    gremlin.tap(TOGGLE)
    gremlin.tap(TOGGLE)
    assert _changes(gremlin, PAUSE_MS + QUIET_MS) == [[23], []]


def test_toggle_macro_runs_after_exclusive_macro(gremlin: Gremlin) -> None:
    gremlin.load("macro_scheduling.xml")
    gremlin.press(EXCLUSIVE)
    assert gremlin.buttons() == [23]

    gremlin.tap(TOGGLE)
    assert _changes(gremlin, PAUSE_MS * 2 + 50) == [[23], [22], []]


def test_toggle_macro_restarts_after_toggling_off(gremlin: Gremlin) -> None:
    gremlin.load("macro_scheduling.xml")
    gremlin.tap(TOGGLE)
    assert _changes(gremlin, PAUSE_MS + 50) == [[22], []]

    # Off and on again during the 5 s repeat delay: the delay ends at once
    # and the new run starts at the same program time (S147).
    gremlin.tap(TOGGLE)
    gremlin.tap(TOGGLE)
    assert _changes(gremlin, SOON_MS) == [[22], []]


def test_toggle_macro_finishes_repetition_before_restarting(gremlin: Gremlin) -> None:
    gremlin.load("macro_scheduling.xml")
    gremlin.tap(TOGGLE)
    assert gremlin.buttons() == [22]

    # Off and on again during the repetition's pause.
    gremlin.tap(TOGGLE)
    gremlin.tap(TOGGLE)
    _runs_back_to_back(gremlin, 22)


def test_release_macro_runs_in_parallel_with_hold_macro(gremlin: Gremlin) -> None:
    gremlin.load("macro_scheduling.xml")
    gremlin.press(HOLD_AND_RELEASE)
    assert gremlin.buttons() == [26]

    # The release macro runs during the hold macro's pause.
    gremlin.release(HOLD_AND_RELEASE)
    assert gremlin.buttons() == [26, 27]
    assert _changes(gremlin, PAUSE_MS + 50) == [[26, 27], [27]]


def test_map_to_keyboard_runs_during_exclusive_macro(gremlin: Gremlin) -> None:
    gremlin.load("macro_scheduling.xml")
    assert not _k_down(gremlin)

    gremlin.press(EXCLUSIVE)
    assert gremlin.buttons() == [23]

    # Keys go down at once, not after the exclusive macro (S85).
    gremlin.press(MAP_TO_K)
    assert _k_down(gremlin)
    assert gremlin.buttons() == [23]  # it has not ended yet
    gremlin.release(MAP_TO_K)
    assert not _k_down(gremlin)


def test_hold_macro_activated_on_press_and_release_stops_on_release(
    gremlin: Gremlin,
) -> None:
    gremlin.load("macro_scheduling.xml")

    def axis() -> float:
        return round(gremlin.axis(OUT_AXIS), 2)

    gremlin.press(BOTH_EDGES)
    assert axis() == 0.1

    gremlin.release(BOTH_EDGES)
    assert watch(gremlin, QUIET_MS, axis) == [0.1]


def test_empty_macro_does_not_block_next_macro(gremlin: Gremlin) -> None:
    gremlin.load("macro_scheduling.xml")
    assert gremlin.buttons() == []

    gremlin.press(EMPTY_THEN_MACRO)
    gremlin.step(10)
    assert gremlin.buttons() == [28]


def test_macro_runs_twice_when_triggered_while_running(gremlin: Gremlin) -> None:
    gremlin.load("macro_scheduling.xml")
    gremlin.tap(EXCLUSIVE)
    gremlin.tap(EXCLUSIVE)
    _runs_back_to_back(gremlin, 23)


@pytest.mark.xfail(
    reason=(
        "Not expressible: the macro only presses vJoy button 29 (no release "
        "step), so its restart is a second press of a button already down; "
        "test.read_outputs answers the state, not the events, so the second "
        "press can't be seen."
    ),
    run=False,
)
def test_count_macro_restarts_after_finishing(gremlin: Gremlin) -> None:
    gremlin.load("macro_scheduling.xml")
    gremlin.tap(COUNT)
    assert gremlin.buttons() == [29]

    # No repeat delay after the last count (S147): it runs again soon.
    gremlin.tap(COUNT)
    gremlin.step(SOON_MS)
    assert gremlin.buttons() == [29]


def test_macro_waits_for_exclusive_macro_after_preemptive_macro_ends(
    gremlin: Gremlin,
) -> None:
    gremlin.load("macro_scheduling.xml")
    gremlin.press(EXCLUSIVE)
    assert gremlin.buttons() == [23]
    gremlin.press(PREEMPTIVE)
    assert gremlin.buttons() == [23, 24]

    # S149: the paused exclusive macro still blocks it.
    gremlin.press(EMPTY_THEN_MACRO)
    # 28 comes as 23 goes up, at the same program time: never with 23.
    assert _changes(gremlin, PAUSE_MS * 2) == [[23, 24], [23], [28]]


# Upstream's test_waiting_macro_is_dropped_on_profile_stop, to our Stop
# rule (05 S92): the running exclusive macro ends at once too, so its
# release step never comes.
def test_waiting_macro_is_dropped_on_profile_stop(gremlin: Gremlin) -> None:
    gremlin.load("macro_scheduling.xml")
    gremlin.press(EXCLUSIVE)
    assert gremlin.buttons() == [23]
    gremlin.press(EMPTY_THEN_MACRO)

    _stop(gremlin)
    gremlin.step(QUIET_MS)
    assert 28 not in gremlin.buttons()


# Upstream's test_running_macro_finishes_on_profile_stop, to our Stop rule
# (05 S92): the running macro ends at once instead of finishing its
# repetition.
def test_running_macro_ends_at_once_on_profile_stop(gremlin: Gremlin) -> None:
    gremlin.load("macro_scheduling.xml")
    gremlin.press(EXCLUSIVE)
    assert gremlin.buttons() == [23]

    _stop(gremlin)
    after = gremlin.buttons()
    assert watch(gremlin, QUIET_MS) == [after]


# Upstream's test_running_macro_aborted_after_stop_grace_period: ours has
# no grace period, so Stop returns before the 1.5 s pause is over. The
# call's own duration is the only real time measured here.
def test_running_macro_aborted_on_profile_stop(gremlin: Gremlin) -> None:
    gremlin.load("macro_scheduling.xml")
    gremlin.press(LONG_PAUSE)
    assert gremlin.buttons() == [30]

    started = time.monotonic()
    _stop(gremlin)
    assert time.monotonic() - started < 1.0
    after = gremlin.buttons()
    assert watch(gremlin, QUIET_MS) == [after]
