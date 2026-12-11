# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""Map to vJoy for each kind of input (spec 05 section 8, 06 S38):

  stick axis 1 -> vJoy 1 axis 3 (Absolute)
  stick axis 2 -> vJoy 1 axis 2 (Relative, Speed 10)
  stick button 1 -> vJoy 1 button 5
  stick button 2 -> vJoy 1 button 6 (Invert activation)
  stick hat 1 -> vJoy 1 hat 1

An input is mapped to an output of its own kind: the binding's behaviour
sets it, so axis to button and button to axis are not offered."""

from __future__ import annotations

import pytest

from .harness import (
    CENTER,
    EAST,
    NORTH,
    NORTH_WEST,
    SOUTH,
    SOUTH_EAST,
    WEST,
    Gremlin,
)


def test_axis_absolute_follows_the_stick(gremlin: Gremlin) -> None:
    gremlin.load("avjoy_map_to_vjoy.xml")

    for value in (1.0, 0.4, -0.7, -1.0, 0.0):
        gremlin.axis_in(1, value)
        assert gremlin.axis(3) == pytest.approx(value, abs=0.01), value


def test_axis_absolute_leaves_other_outputs_alone(gremlin: Gremlin) -> None:
    gremlin.load("avjoy_map_to_vjoy.xml")

    gremlin.axis_in(1, 0.6)

    out = gremlin.outputs()["vjoy"]["1"]
    assert out["buttons"] == []
    assert gremlin.axis(2) == 0.0
    assert gremlin.hat(1) == CENTER


def test_axis_relative_moves_the_output_while_the_stick_is_off_center(
    gremlin: Gremlin,
) -> None:
    # 05 S83: moves the axis while the input is off center, at Speed; it does
    # not jump to the stick's value.
    gremlin.load("avjoy_map_to_vjoy.xml")

    gremlin.axis_in(2, 1.0)
    gremlin.step(500)
    first = gremlin.axis(2)
    gremlin.step(500)
    second = gremlin.axis(2)

    assert 0.0 < first < 1.0
    assert second > first


def test_axis_relative_goes_the_other_way_for_a_negative_stick(
    gremlin: Gremlin,
) -> None:
    gremlin.load("avjoy_map_to_vjoy.xml")

    gremlin.axis_in(2, -1.0)
    gremlin.step(500)

    assert -1.0 < gremlin.axis(2) < 0.0


def test_axis_relative_stays_where_it_is_when_the_stick_rests(
    gremlin: Gremlin,
) -> None:
    gremlin.load("avjoy_map_to_vjoy.xml")
    gremlin.axis_in(2, 1.0)
    gremlin.step(500)
    gremlin.axis_in(2, 0.0)
    gremlin.step(100)
    held = gremlin.axis(2)

    gremlin.step(2000)

    assert held > 0.0
    assert gremlin.axis(2) == pytest.approx(held, abs=0.001)


def test_button_follows_the_press_and_release(gremlin: Gremlin) -> None:
    gremlin.load("avjoy_map_to_vjoy.xml")

    gremlin.press(1)
    assert gremlin.buttons() == [5]
    gremlin.release(1)
    assert gremlin.buttons() == []


def test_two_buttons_do_not_disturb_each_other(gremlin: Gremlin) -> None:
    gremlin.load("avjoy_map_to_vjoy.xml")

    gremlin.press(1)
    gremlin.press(2)
    gremlin.release(1)
    # Button 2 is inverted: down on the stick is off, so only a release shows.
    assert gremlin.buttons() == []
    gremlin.release(2)
    assert gremlin.buttons() == [6]


def test_inverted_button_is_on_after_a_release_and_off_on_a_press(
    gremlin: Gremlin,
) -> None:
    # 06 S38: a release starts the pair and a press ends it.
    gremlin.load("avjoy_map_to_vjoy.xml")

    gremlin.press(2)
    assert gremlin.button(6) is False
    gremlin.release(2)
    assert gremlin.button(6) is True
    gremlin.press(2)
    assert gremlin.button(6) is False


@pytest.mark.parametrize(
    "direction", [NORTH, EAST, SOUTH, WEST, NORTH_WEST, SOUTH_EAST]
)
def test_hat_follows_the_direction(
    gremlin: Gremlin, direction: tuple[int, int]
) -> None:
    gremlin.load("avjoy_map_to_vjoy.xml")

    gremlin.hat_in(1, direction)
    assert gremlin.hat(1) == direction
    gremlin.hat_in(1, CENTER)
    assert gremlin.hat(1) == CENTER
