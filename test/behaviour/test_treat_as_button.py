# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""Treat as Button: an axis inside a range (0.25 to 0.75), or a hat in
North or South, presses vJoy button 1
(from test/action_interaction/test_treat_as_button.py)."""

from __future__ import annotations

from .harness import CENTER, EAST, NORTH, SOUTH, Gremlin


def test_axis_basic(gremlin: Gremlin) -> None:
    gremlin.load("treat_as_button.xml")

    assert not gremlin.button(1)
    gremlin.axis_in(1, 0.20)
    assert not gremlin.button(1)
    gremlin.axis_in(1, 0.30)
    assert gremlin.button(1)
    gremlin.axis_in(1, 0.80)
    assert not gremlin.button(1)


def test_axis_edge_below(gremlin: Gremlin) -> None:
    gremlin.load("treat_as_button.xml")

    gremlin.axis_in(1, 0.2499)
    assert not gremlin.button(1)
    gremlin.axis_in(1, 0.25)
    assert gremlin.button(1)
    gremlin.axis_in(1, 0.75)
    assert gremlin.button(1)
    gremlin.axis_in(1, 0.75001)
    assert not gremlin.button(1)


def test_axis_edge_above(gremlin: Gremlin) -> None:
    gremlin.load("treat_as_button.xml")

    gremlin.axis_in(1, 0.7501)
    assert not gremlin.button(1)
    gremlin.axis_in(1, 0.75)
    assert gremlin.button(1)
    gremlin.axis_in(1, 0.25)
    assert gremlin.button(1)
    gremlin.axis_in(1, 0.24999)
    assert not gremlin.button(1)


def test_hat_basic(gremlin: Gremlin) -> None:
    gremlin.load("treat_as_button.xml")

    assert not gremlin.button(1)
    gremlin.hat_in(1, NORTH)
    assert gremlin.button(1)
    gremlin.hat_in(1, EAST)
    assert not gremlin.button(1)
    gremlin.hat_in(1, SOUTH)
    assert gremlin.button(1)
    gremlin.hat_in(1, CENTER)
    assert not gremlin.button(1)
