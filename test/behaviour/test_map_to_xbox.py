# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""Map to Xbox 360: buttons, sticks, triggers and the D-pad reach the fake
Xbox pad 1 as raw report fields (test.read_outputs `xbox`, spec 13 S34).
The Xbox output has no claims: it passes every control to the pad (05 S84,
06 Q19). Report scale: sticks -1..1 become -32767..32767, triggers 0..255,
buttons are bits of wButtons."""

from __future__ import annotations

from .harness import (
    CENTER,
    EAST,
    NORTH,
    NORTH_EAST,
    SOUTH_WEST,
    Gremlin,
)

PROFILE = "aother_map_to_xbox.xml"

# wButtons bits (XUSB_BUTTON).
DPAD_UP, DPAD_DOWN, DPAD_LEFT, DPAD_RIGHT = 0x0001, 0x0002, 0x0004, 0x0008
START = 0x0010
RIGHT_THUMB = 0x0080
LEFT_SHOULDER = 0x0100
A, B = 0x1000, 0x2000


def pad(gremlin: Gremlin) -> dict[str, int]:
    """Xbox pad 1's last report (all zero before anything is sent)."""
    report = gremlin.outputs()["xbox"].get("1", {})
    return {
        "wButtons": 0, "bLeftTrigger": 0, "bRightTrigger": 0, "sThumbLX": 0,
        "sThumbLY": 0, "sThumbRX": 0, "sThumbRY": 0, **report,
    }


def test_button_presses_and_releases_its_bit(gremlin: Gremlin) -> None:
    gremlin.load(PROFILE)
    assert pad(gremlin)["wButtons"] == 0

    gremlin.press(1)
    assert pad(gremlin)["wButtons"] == A
    gremlin.press(3)
    assert pad(gremlin)["wButtons"] == A | LEFT_SHOULDER
    gremlin.release(1)
    assert pad(gremlin)["wButtons"] == LEFT_SHOULDER
    gremlin.release(3)
    assert pad(gremlin)["wButtons"] == 0


def test_other_buttons(gremlin: Gremlin) -> None:
    gremlin.load(PROFILE)

    gremlin.press(4)
    gremlin.press(7)
    assert pad(gremlin)["wButtons"] == START | RIGHT_THUMB
    gremlin.release(4)
    gremlin.release(7)
    assert pad(gremlin)["wButtons"] == 0


def test_a_button_can_press_a_dpad_direction(gremlin: Gremlin) -> None:
    gremlin.load(PROFILE)

    gremlin.press(5)
    assert pad(gremlin)["wButtons"] == DPAD_UP
    gremlin.release(5)
    assert pad(gremlin)["wButtons"] == 0


def test_inverted_button_is_down_until_pressed(gremlin: Gremlin) -> None:
    gremlin.load(PROFILE)

    # Invert activation: the pad's B goes up on the press, down on the release.
    gremlin.press(2)
    assert pad(gremlin)["wButtons"] & B == 0
    gremlin.release(2)
    assert pad(gremlin)["wButtons"] & B == B


def test_stick_axes(gremlin: Gremlin) -> None:
    gremlin.load(PROFILE)

    gremlin.axis_in(1, 1.0)
    gremlin.axis_in(2, -1.0)
    gremlin.axis_in(7, -1.0)
    gremlin.axis_in(8, 1.0)
    report = pad(gremlin)
    assert report["sThumbLX"] == 32767
    assert report["sThumbLY"] == -32767
    assert report["sThumbRX"] == -32767
    assert report["sThumbRY"] == 32767

    gremlin.axis_in(1, 0.0)
    gremlin.axis_in(2, 0.0)
    report = pad(gremlin)
    assert report["sThumbLX"] == 0
    assert report["sThumbLY"] == 0
    # The other sticks keep their place.
    assert report["sThumbRX"] == -32767


def test_trigger_full_range(gremlin: Gremlin) -> None:
    gremlin.load(PROFILE)

    # Full range: -1 is no pull, +1 a full pull.
    gremlin.axis_in(3, 1.0)
    assert pad(gremlin)["bLeftTrigger"] == 255
    gremlin.axis_in(3, -1.0)
    assert pad(gremlin)["bLeftTrigger"] == 0


def test_trigger_upper_half_range(gremlin: Gremlin) -> None:
    gremlin.load(PROFILE)

    # Upper half: the axis at rest (0) and below is no pull, +1 a full pull.
    gremlin.axis_in(6, 1.0)
    assert pad(gremlin)["bRightTrigger"] == 255
    gremlin.axis_in(6, -0.5)
    assert pad(gremlin)["bRightTrigger"] == 0
    gremlin.axis_in(6, 0.0)
    assert pad(gremlin)["bRightTrigger"] == 0


def test_button_pulls_a_trigger_fully(gremlin: Gremlin) -> None:
    gremlin.load(PROFILE)

    # 05 S84: pressed gives full, released gives 0.
    gremlin.press(6)
    assert pad(gremlin)["bLeftTrigger"] == 255
    gremlin.release(6)
    assert pad(gremlin)["bLeftTrigger"] == 0


def test_hat_drives_the_dpad(gremlin: Gremlin) -> None:
    gremlin.load(PROFILE)

    gremlin.hat_in(1, NORTH)
    assert pad(gremlin)["wButtons"] == DPAD_UP
    gremlin.hat_in(1, NORTH_EAST)
    assert pad(gremlin)["wButtons"] == DPAD_UP | DPAD_RIGHT
    gremlin.hat_in(1, SOUTH_WEST)
    assert pad(gremlin)["wButtons"] == DPAD_DOWN | DPAD_LEFT
    gremlin.hat_in(1, EAST)
    assert pad(gremlin)["wButtons"] == DPAD_RIGHT
    gremlin.hat_in(1, CENTER)
    assert pad(gremlin)["wButtons"] == 0


def test_dpad_leaves_the_face_buttons_alone(gremlin: Gremlin) -> None:
    gremlin.load(PROFILE)

    gremlin.press(1)
    gremlin.hat_in(1, NORTH)
    assert pad(gremlin)["wButtons"] == A | DPAD_UP
    gremlin.hat_in(1, CENTER)
    assert pad(gremlin)["wButtons"] == A


def test_hat_moves_a_stick_in_its_direction(gremlin: Gremlin) -> None:
    gremlin.load(PROFILE)

    # 05 S84: a hat on a stick's X moves it with the hat's x (east +1, west -1).
    gremlin.hat_in(2, EAST)
    assert pad(gremlin)["sThumbRX"] == 32767
    gremlin.hat_in(2, (-1, 0))
    assert pad(gremlin)["sThumbRX"] == -32767
    gremlin.hat_in(2, CENTER)
    assert pad(gremlin)["sThumbRX"] == 0


def test_reset_puts_the_pad_at_rest_for_the_next_load(gremlin: Gremlin) -> None:
    gremlin.load(PROFILE)
    gremlin.press(1)
    gremlin.axis_in(1, 1.0)

    gremlin.load(PROFILE)
    report = pad(gremlin)
    assert report["wButtons"] == 0
    assert report["sThumbLX"] == 0
