# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""Controller activity (12 S7b): what counts as a game controller in use."""

from __future__ import annotations

import uuid
from collections.abc import Iterator

import pytest

from gremlin import controller_activity as ca
from gremlin import event_handler, types
from gremlin.types import HatDirection, InputType
from test.unit.conftest import get_fake_device_guid


class _Clock:
    def __init__(self) -> None:
        self.t = 1000.0

    def __call__(self) -> float:
        return self.t


@pytest.fixture
def clk() -> _Clock:
    return _Clock()


@pytest.fixture
def act(clk: _Clock) -> Iterator[ca.ControllerActivity]:
    a = ca.ControllerActivity(now=clk)
    yield a
    a.detach()


PHYS = get_fake_device_guid(False).uuid  # "pJoy Pro", 0x5678/0xFACE
VJOY = get_fake_device_guid(True).uuid


def _axis(dev: uuid.UUID, value: float, axis: int = 1) -> types.Event:
    return types.Event(
        event_type=InputType.JoystickAxis,
        device_guid=dev,
        identifier=axis,
        mode=types.NO_MODE,
        value=value,
    )


def _button(dev: uuid.UUID, pressed: bool) -> types.Event:
    return types.Event(
        event_type=InputType.JoystickButton,
        device_guid=dev,
        identifier=1,
        mode=types.NO_MODE,
        is_pressed=pressed,
    )


def _hat(dev: uuid.UUID, direction: HatDirection) -> types.Event:
    return types.Event(
        event_type=InputType.JoystickHat,
        device_guid=dev,
        identifier=1,
        mode=types.NO_MODE,
        value=direction,
    )


def test_first_value_only_anchors(act: ca.ControllerActivity, clk: _Clock) -> None:
    act.note_axis("d", 0, 1.0, "Stick")
    assert act.in_use() == (False, "")


def test_resting_throttle_never_counts(act: ca.ControllerActivity, clk: _Clock) -> None:
    for _ in range(100):
        act.note_axis("d", 2, 0.73, "Throttle")
        clk.t += 0.05
    assert act.in_use()[0] is False


def test_slow_drift_never_counts(act: ca.ControllerActivity, clk: _Clock) -> None:
    # 2% of the range per second: never 5% within 1 s.
    v = -1.0
    for _ in range(400):
        act.note_axis("d", 0, v, "Stick")
        clk.t += 0.1
        v += 0.004
    assert act.in_use()[0] is False


def test_five_percent_within_one_second_counts(
    act: ca.ControllerActivity, clk: _Clock
) -> None:
    act.note_axis("d", 0, 0.0, "Stick")
    clk.t += 0.5
    act.note_axis("d", 0, 0.09, "Stick")  # 4.5%
    assert act.in_use()[0] is False
    clk.t += 0.4
    act.note_axis("d", 0, 0.1, "Stick")  # 5%
    assert act.in_use() == (True, "Stick")


def test_move_after_old_anchor_reanchors(
    act: ca.ControllerActivity, clk: _Clock
) -> None:
    act.note_axis("d", 0, 0.0, "Stick")
    clk.t += 1.5
    act.note_axis("d", 0, 0.5, "Stick")  # anchor too old: re-anchors only
    assert act.in_use()[0] is False
    clk.t += 0.2
    act.note_axis("d", 0, 0.62, "Stick")
    assert act.in_use()[0] is True


def test_button_press_and_hold_expiry(act: ca.ControllerActivity, clk: _Clock) -> None:
    act.configure(movement_pct=5, hold_s=60)
    act.note_press("d", "Pad")
    assert act.in_use() == (True, "Pad")
    clk.t += 59.9
    assert act.in_use()[0] is True
    clk.t += 0.1
    assert act.in_use() == (False, "")


def test_clear(act: ca.ControllerActivity, clk: _Clock) -> None:
    act.note_press("d", "Pad")
    act.clear()
    assert act.in_use()[0] is False


def test_configure_clamps(act: ca.ControllerActivity) -> None:
    act.configure(movement_pct=0, hold_s=5)
    assert (act.movement_pct, act.hold_s) == (ca.MOVEMENT_MIN_PCT, ca.HOLD_MIN_S)
    act.configure(movement_pct=99, hold_s=99999)
    assert (act.movement_pct, act.hold_s) == (ca.MOVEMENT_MAX_PCT, ca.HOLD_MAX_S)
    act.configure(movement_pct=12, hold_s=600)
    assert (act.movement_pct, act.hold_s) == (12, 600)


def test_movement_setting_used(act: ca.ControllerActivity, clk: _Clock) -> None:
    act.configure(movement_pct=20, hold_s=300)
    act.note_axis("d", 0, 0.0, "Stick")
    clk.t += 0.1
    act.note_axis("d", 0, 0.3, "Stick")  # 15%
    assert act.in_use()[0] is False
    clk.t += 0.1
    act.note_axis("d", 0, 0.4, "Stick")  # 20% from the anchor
    assert act.in_use()[0] is True


# The slot, with the fake driver's devices (real device lookup).


def test_slot_button_on_physical_device(act: ca.ControllerActivity) -> None:
    act._on_event(_button(PHYS, False))
    assert act.in_use()[0] is False
    act._on_event(_button(PHYS, True))
    assert act.in_use() == (True, "pJoy Pro")


def test_slot_hat_off_centre(act: ca.ControllerActivity) -> None:
    act._on_event(_hat(PHYS, HatDirection.Center))
    assert act.in_use()[0] is False
    act._on_event(_hat(PHYS, HatDirection.North))
    assert act.in_use()[0] is True


def test_slot_axis(act: ca.ControllerActivity, clk: _Clock) -> None:
    act._on_event(_axis(PHYS, 0.0))
    clk.t += 0.2
    act._on_event(_axis(PHYS, 0.2))
    assert act.in_use() == (True, "pJoy Pro")


def test_slot_vjoy_never_counts(act: ca.ControllerActivity, clk: _Clock) -> None:
    act._on_event(_button(VJOY, True))
    act._on_event(_hat(VJOY, HatDirection.East))
    act._on_event(_axis(VJOY, -1.0))
    clk.t += 0.1
    act._on_event(_axis(VJOY, 1.0))
    assert act.in_use()[0] is False


def test_slot_vigem_own_pad_never_counts(
    act: ca.ControllerActivity, monkeypatch: pytest.MonkeyPatch
) -> None:
    import vigem.ids

    monkeypatch.setattr(vigem.ids, "is_vigem_xbox_summary", lambda dev: True)
    act._on_event(_button(PHYS, True))
    assert act.in_use()[0] is False


def test_slot_ignored_vid_pid(act: ca.ControllerActivity) -> None:
    act.set_ignored(["HID\\VID_5678&PID_FACE&MI_02\\8&1a2b3c&0&0000"])
    act._on_event(_button(PHYS, True))
    assert act.in_use()[0] is False
    act.set_ignored(["HID\\VID_28DE&PID_1142&MI_02\\x", "not an id"])
    act._on_event(_button(PHYS, True))
    assert act.in_use()[0] is True


def test_slot_unknown_device_ignored(
    act: ca.ControllerActivity, monkeypatch: pytest.MonkeyPatch
) -> None:
    monkeypatch.setattr(ca, "_describe", lambda _u: None)
    act._on_event(_button(PHYS, True))
    assert act.in_use()[0] is False


def test_device_looked_up_once(
    act: ca.ControllerActivity, monkeypatch: pytest.MonkeyPatch
) -> None:
    calls: list[uuid.UUID] = []

    def describe(u: uuid.UUID) -> tuple[str, int, int, bool]:
        calls.append(u)
        return ("Pad", 1, 2, False)

    monkeypatch.setattr(ca, "_describe", describe)
    for _ in range(5):
        act._on_event(_button(PHYS, True))
    assert calls == [PHYS]


def test_attach_detach_idempotent(
    act: ca.ControllerActivity,
    event_listener: event_handler.EventListener,
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    presses: list[str] = []
    monkeypatch.setattr(act, "note_press", lambda d, n: presses.append(n))
    act.attach()
    act.attach()
    event_listener.joystick_event.emit(_button(PHYS, True))
    assert presses == ["pJoy Pro"]  # connected once
    act.detach()
    act.detach()
    event_listener.joystick_event.emit(_button(PHYS, True))
    assert presses == ["pJoy Pro"]
    act.attach()
    event_listener.joystick_event.emit(_button(PHYS, True))
    assert presses == ["pJoy Pro", "pJoy Pro"]


def test_attach_uses_package_listener(
    event_listener: event_handler.EventListener,
) -> None:
    assert event_handler.EventListener() is event_listener


def test_tracker_is_one_instance() -> None:
    assert ca.tracker() is ca.tracker()
