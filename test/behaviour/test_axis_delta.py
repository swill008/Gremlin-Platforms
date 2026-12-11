# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""Axis Delta: an axis moved by more than the threshold (0.3) in total
pulses vJoy button 1 (positive) or 2 (negative); small moves accumulate
(from test/action_interaction/test_axis_delta.py).

The pulse is a press and, 50 ms later on the program's clock, a release:
"fired" is the button up after the press and down until the clock is
stepped."""

from __future__ import annotations

from .harness import Gremlin

PULSE_MS = 100  # past the 50 ms the pulse lasts


def _start(gremlin: Gremlin) -> None:
    gremlin.load("axis_delta.xml")
    # The first value only sets where the axis is; nothing accumulates.
    gremlin.axis_in(1, 0.0)
    assert gremlin.buttons() == []


def _pulse(gremlin: Gremlin, button: int) -> None:
    """The pulse is on `button` and only that one, then over."""
    assert gremlin.buttons() == [button]
    gremlin.step(PULSE_MS)
    assert gremlin.buttons() == []


def test_positive_trigger(gremlin: Gremlin) -> None:
    _start(gremlin)

    gremlin.axis_in(1, 0.35)

    _pulse(gremlin, 1)


def test_negative_trigger(gremlin: Gremlin) -> None:
    _start(gremlin)

    gremlin.axis_in(1, -0.35)

    _pulse(gremlin, 2)


def test_no_trigger_below_threshold(gremlin: Gremlin) -> None:
    _start(gremlin)

    # Small moves in both directions: the total never reaches +-0.3.
    for value in (0.1, -0.1, 0.1):
        gremlin.axis_in(1, value)
        assert gremlin.buttons() == []
    gremlin.step(PULSE_MS)
    assert gremlin.buttons() == []


def test_accumulation_positive(gremlin: Gremlin) -> None:
    _start(gremlin)

    # Three steps of +0.11: 0.33 in total passes 0.3 on the last.
    gremlin.axis_in(1, 0.11)
    gremlin.axis_in(1, 0.22)
    assert gremlin.buttons() == []
    gremlin.axis_in(1, 0.33)

    _pulse(gremlin, 1)


def test_accumulation_negative(gremlin: Gremlin) -> None:
    _start(gremlin)

    gremlin.axis_in(1, -0.11)
    gremlin.axis_in(1, -0.22)
    assert gremlin.buttons() == []
    gremlin.axis_in(1, -0.33)

    _pulse(gremlin, 2)


def test_accumulator_resets_after_trigger(gremlin: Gremlin) -> None:
    _start(gremlin)
    gremlin.axis_in(1, 0.35)
    _pulse(gremlin, 1)

    # The total started again from 0: +0.1 is not enough.
    gremlin.axis_in(1, 0.45)

    assert gremlin.buttons() == []
    gremlin.step(PULSE_MS)
    assert gremlin.buttons() == []
