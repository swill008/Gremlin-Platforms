# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""Map to Mouse: buttons, the wheel and motion, read from the mouse events
the program sent (test.read_outputs `mouse`: events, dx, dy, data; spec 13
S34). Motion is sent every 10 ms of the program's clock, so it is stepped
with test.step_clock in 10 ms steps (06 S72, S88)."""

from __future__ import annotations

import pytest

from .harness import NORTH, Gremlin

PROFILE = "aother_map_to_mouse.xml"


@pytest.fixture
def mouse(gremlin: Gremlin) -> Gremlin:
    """The gremlin fixture, for the mouse tests."""
    return gremlin


def _events(gremlin: Gremlin) -> list[dict]:
    return gremlin.outputs()["mouse"]


def _clicks(gremlin: Gremlin) -> list[tuple[list[str], int]]:
    """The button and wheel events (not the moves), as (events, data)."""
    return [
        (e["events"], e["data"]) for e in _events(gremlin) if e["events"] != ["move"]
    ]


def _moved(gremlin: Gremlin) -> tuple[int, int]:
    """Total (dx, dy) of every move sent since the last reset."""
    moves = [e for e in _events(gremlin) if e["events"] == ["move"]]
    return sum(e["dx"] for e in moves), sum(e["dy"] for e in moves)


def _run(gremlin: Gremlin, ms: int) -> None:
    for _ in range(ms // 10):
        gremlin.step(10)


def test_left_right_middle(gremlin: Gremlin) -> None:
    gremlin.load(PROFILE)
    assert _events(gremlin) == []

    for number, name in ((1, "left"), (2, "right"), (3, "middle")):
        gremlin.press(number)
        gremlin.release(number)
    assert _clicks(gremlin) == [
        (["left_down"], 0), (["left_up"], 0),
        (["right_down"], 0), (["right_up"], 0),
        (["middle_down"], 0), (["middle_up"], 0),
    ]


def test_a_held_button_is_down_until_released(gremlin: Gremlin) -> None:
    gremlin.load(PROFILE)

    gremlin.press(1)
    assert _clicks(gremlin) == [(["left_down"], 0)]
    gremlin.release(1)
    assert _clicks(gremlin) == [(["left_down"], 0), (["left_up"], 0)]


def test_the_two_side_buttons(gremlin: Gremlin) -> None:
    gremlin.load(PROFILE)

    # The X buttons: data 1 is the first (Back), 2 the second (Forward).
    gremlin.press(4)  # Forward
    gremlin.release(4)
    gremlin.press(5)  # Back
    gremlin.release(5)
    assert _clicks(gremlin) == [
        (["x_down"], 2), (["x_up"], 2),
        (["x_down"], 1), (["x_up"], 1),
    ]


def test_wheel_sends_once_per_press(gremlin: Gremlin) -> None:
    gremlin.load(PROFILE)

    # 05 S86: one wheel notch per press, nothing on the release.
    gremlin.press(6)  # Wheel Up
    gremlin.release(6)
    assert _clicks(gremlin) == [(["wheel"], 120)]
    gremlin.press(7)  # Wheel Down
    gremlin.release(7)
    assert _clicks(gremlin) == [(["wheel"], 120), (["wheel"], -120)]


def test_axis_moves_the_cursor_while_deflected(mouse: Gremlin) -> None:
    mouse.load(PROFILE)

    mouse.axis_in(1, 1.0)  # left/right: positive is right, 200 px/s at full
    _run(mouse, 100)
    dx, dy = _moved(mouse)
    assert 10 <= dx <= 22 and dy == 0

    _run(mouse, 1000)
    dx, dy = _moved(mouse)
    assert 190 <= dx <= 240 and dy == 0


def test_the_first_move_comes_one_tick_after_the_input(mouse: Gremlin) -> None:
    # The motion loop ticks every 10 ms from the input that started it (100 Hz,
    # 06 S72): the first 10 ms step sends the first move, 2 px at 200 px/s.
    mouse.load(PROFILE)

    mouse.axis_in(1, 1.0)
    mouse.step(10)
    assert _moved(mouse) == (2, 0)
    mouse.step(10)
    assert _moved(mouse) == (4, 0)


def test_a_steady_deflection_moves_evenly(mouse: Gremlin) -> None:
    # 200 px/s at 100 Hz is 2 px every tick, every time: no tick comes out a
    # hair short (1 px) and is made up later (06 S72, speeds as set).
    mouse.load(PROFILE)

    mouse.axis_in(1, 1.0)
    _run(mouse, 1000)
    moves = [(e["dx"], e["dy"]) for e in _events(mouse) if e["events"] == ["move"]]
    assert moves == [(2, 0)] * 100


def test_axis_stops_the_motion_at_centre(mouse: Gremlin) -> None:
    mouse.load(PROFILE)
    mouse.axis_in(1, 1.0)
    _run(mouse, 200)
    mouse.axis_in(1, 0.0)
    after_stop = _moved(mouse)
    assert after_stop[0] > 0

    _run(mouse, 500)
    assert _moved(mouse) == after_stop


def test_axis_negative_moves_the_other_way(mouse: Gremlin) -> None:
    mouse.load(PROFILE)

    mouse.axis_in(1, -1.0)
    _run(mouse, 200)
    dx, dy = _moved(mouse)
    assert dx < 0 and dy == 0


def test_axis_speed_follows_the_deflection(mouse: Gremlin) -> None:
    mouse.load(PROFILE)
    mouse.axis_in(1, 0.0)
    mouse.axis_in(1, 1.0)
    _run(mouse, 1000)
    full = _moved(mouse)[0]

    mouse.load(PROFILE)
    # Half deflection: 100 + 0.5 * (200 - 100) = 150 px/s.
    mouse.axis_in(1, 0.5)
    _run(mouse, 1000)
    half = _moved(mouse)[0]
    assert 130 <= half <= 170
    assert half < full


def test_axis_direction_zero_moves_up_and_down(mouse: Gremlin) -> None:
    mouse.load(PROFILE)

    mouse.axis_in(2, 1.0)  # direction 0: positive moves down (+y)
    _run(mouse, 200)
    dx, dy = _moved(mouse)
    assert dx == 0 and dy > 0
    mouse.axis_in(2, 0.0)

    mouse.axis_in(2, -1.0)
    before = _moved(mouse)[1]
    _run(mouse, 400)
    assert _moved(mouse)[1] < before


def test_button_moves_at_its_speed_until_released(mouse: Gremlin) -> None:
    mouse.load(PROFILE)

    mouse.press(8)  # direction 90 (right), 100 px/s
    _run(mouse, 1000)
    dx, dy = _moved(mouse)
    assert 90 <= dx <= 110 and dy == 0

    mouse.release(8)
    stopped = _moved(mouse)
    _run(mouse, 300)
    assert _moved(mouse) == stopped


def test_hat_moves_in_its_direction(mouse: Gremlin) -> None:
    mouse.load(PROFILE)

    # A hat moves the cursor the way it points: north is up on the screen.
    mouse.hat_in(1, NORTH)
    _run(mouse, 500)
    dx, dy = _moved(mouse)
    assert dx == 0 and dy < 0
    mouse.hat_in(1, (0, 0))
    stopped = _moved(mouse)
    _run(mouse, 300)
    assert _moved(mouse) == stopped


def test_two_inputs_add_up(mouse: Gremlin) -> None:
    mouse.load(PROFILE)

    # 06 S72: each input is its own piece and the pieces add up.
    mouse.axis_in(1, 1.0)  # 200 px/s right
    mouse.press(8)  # 100 px/s right
    _run(mouse, 1000)
    dx, dy = _moved(mouse)
    assert 270 <= dx <= 330 and dy == 0
