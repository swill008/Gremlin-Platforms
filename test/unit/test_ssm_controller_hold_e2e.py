# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""12 S7b (D-12-CONTROLLER-HOLD), end to end: a fake driver event goes
through EventListener._joystick_event -> controller_activity.tracker()
(attached) -> ScreenSaverMode._hold() -> the window's Hold text.

A resting throttle (anywhere) or slow drift never holds; 5% of the axis
range within 1 s, a button press or a hat off centre holds, and the Hold
text names the device; vJoy and Devices-tab devices never hold; the hold
ends after Hold for; switching the setting off removes the hold."""

from __future__ import annotations

import sys

sys.path.append(".")

from collections.abc import Callable, Iterator
from types import SimpleNamespace
from typing import Any

import pytest

import dill
from gremlin import (
    clock,
    controller_activity,
    device_initialization,
    event_handler,
    input_cache,
    threads,
)
from gremlin import screen_saver_mode as ssm
from gremlin.ui.screen_saver_mode_model import _hold_text
from test import fake_hardware
from test.unit.test_ssm_core import FakeApi, FakeClock

_STICK = dill.GUID(fake_hardware.raw_guid(is_virtual=False)).uuid
_VJOY = dill.GUID(fake_hardware.raw_guid(is_virtual=True)).uuid
_STICK_NAME = "pJoy Pro"  # fake_hardware's physical device (VID 5678, PID FACE)
_HOLD_S = 60  # Hold for: 1 min (the least)
_RAW_PER_PCT = 65535 / 100  # raw DirectInput units per 1% of the axis range


@pytest.fixture
def env(
    event_listener: event_handler.EventListener, monkeypatch: pytest.MonkeyPatch
) -> Iterator[SimpleNamespace]:
    now = [1000.0]
    monkeypatch.setattr(clock, "monotonic", lambda: now[0])

    class _T:
        def cancel(self) -> None:
            pass

    def fake_timer(
        name: str, seconds: float, function: Callable[..., Any], *args: object
    ) -> _T:
        return _T()

    monkeypatch.setattr(threads, "main_timer", fake_timer)

    # The one tracker, on the same stepped clock (injected; its default
    # is bound when the module loads).
    tracker = controller_activity.ControllerActivity(now=lambda: now[0])
    monkeypatch.setattr(controller_activity, "tracker", lambda: tracker)
    for name in ("_tracker", "_TRACKER", "_instance"):
        if hasattr(controller_activity, name):
            monkeypatch.setattr(controller_activity, name, tracker)

    device_initialization.joystick_devices_initialization()
    input_cache.Joystick()[_STICK]
    input_cache.Joystick()[_VJOY]

    mode = ssm.ScreenSaverMode(api=FakeApi(), clock_=FakeClock())
    # Hold for 1 min so a test can step past it.
    mode.apply(_settings(hold=True))

    def step(seconds: float) -> None:
        now[0] += seconds

    def raw(guid: dill._GUID, kind: int, index: int, value: int) -> None:
        data = dill._JoystickInputData(
            device_guid=guid, input_type=kind, input_index=index, value=value
        )
        event_listener._joystick_event(dill.InputEvent(data))

    def axis(value_pct: float, virtual: bool = False, index: int = 3) -> None:
        """The axis at value_pct of its range (0 = one end, 100 = the other)."""
        value = int(round(-32768 + value_pct * _RAW_PER_PCT))
        raw(fake_hardware.raw_guid(virtual), 1, index, value)

    def button(pressed: bool, virtual: bool = False) -> None:
        raw(fake_hardware.raw_guid(virtual), 2, 1, 1 if pressed else 0)

    def hat(value: int) -> None:
        raw(fake_hardware.raw_guid(False), 3, 1, value)

    def hold() -> str:
        """The hold in effect after a tick, and the window's text for it."""
        mode.tick()
        return mode._hold()

    def text() -> str:
        mode.tick()
        return _hold_text(mode.status())

    yield SimpleNamespace(
        now=now,
        step=step,
        axis=axis,
        button=button,
        hat=hat,
        hold=hold,
        text=text,
        mode=mode,
        tracker=tracker,
    )
    mode.apply(ssm.Settings(enabled=False))
    tracker.detach()
    tracker.clear()


def _settings(hold: bool, movement: int = 5, hold_s: int = _HOLD_S) -> ssm.Settings:
    return ssm.Settings(
        enabled=True,
        hold_fullscreen=True,
        hold_controller=hold,
        controller_movement_pct=movement,
        controller_hold_s=hold_s,
    )


def test_resting_throttle_never_holds(env: SimpleNamespace) -> None:
    # A throttle resting anywhere (one end, the middle, pegged at the top),
    # re-sent by the driver for minutes, never holds.
    # Each on its own axis (moving one axis from rest to rest is movement).
    for index, rest in ((1, 0.0), (2, 37.0), (3, 100.0)):
        env.axis(rest, index=index)
        for _ in range(120):
            env.step(1.0)
            env.axis(rest, index=index)
            assert env.hold() != ssm.HOLD_CONTROLLER


def test_slow_drift_never_holds(env: SimpleNamespace) -> None:
    # 1% a second: never 5% within 1 s.
    pos = 40.0
    env.axis(pos)
    for _ in range(40):
        env.step(1.0)
        pos += 1.0
        env.axis(pos)
        assert env.hold() != ssm.HOLD_CONTROLLER


def test_drift_in_small_steps_within_a_second_never_holds(
    env: SimpleNamespace,
) -> None:
    # 1% each 0.3 s: under 5% in any 1 s window.
    pos = 20.0
    env.axis(pos)
    for _ in range(60):
        env.step(0.3)
        pos += 1.0
        env.axis(pos)
        assert env.hold() != ssm.HOLD_CONTROLLER


def test_five_percent_within_a_second_holds_and_names_device(
    env: SimpleNamespace,
) -> None:
    env.axis(50.0)  # the first value only anchors
    assert env.hold() != ssm.HOLD_CONTROLLER
    env.step(0.5)
    env.axis(55.5)
    assert env.hold() == ssm.HOLD_CONTROLLER
    assert env.mode.status().hold_device == _STICK_NAME
    assert env.text() == f"On hold: a game controller is in use ({_STICK_NAME})"


def test_first_value_alone_never_holds(env: SimpleNamespace) -> None:
    env.axis(90.0)
    assert env.hold() != ssm.HOLD_CONTROLLER


def test_button_press_holds(env: SimpleNamespace) -> None:
    env.button(True)
    assert env.hold() == ssm.HOLD_CONTROLLER
    assert _STICK_NAME in env.text()


def test_button_release_alone_never_holds(env: SimpleNamespace) -> None:
    env.button(False)
    assert env.hold() != ssm.HOLD_CONTROLLER


def test_hat_off_centre_holds(env: SimpleNamespace) -> None:
    env.hat(-1)  # centre
    assert env.hold() != ssm.HOLD_CONTROLLER
    env.hat(0)  # up
    assert env.hold() == ssm.HOLD_CONTROLLER


def test_vjoy_never_holds(env: SimpleNamespace) -> None:
    env.axis(10.0, virtual=True)
    env.step(0.2)
    env.axis(90.0, virtual=True)
    env.button(True, virtual=True)
    assert env.hold() != ssm.HOLD_CONTROLLER


def test_devices_tab_vid_pid_never_holds(env: SimpleNamespace) -> None:
    # The Devices tab lists the physical stick's HID part (S27): matched by
    # vendor and product id, it never counts. Given the way the window
    # gives it, and surviving a later apply().
    env.mode.set_controller_ignored([r"HID\VID_5678&PID_FACE&MI_00\7&1a2b3c&0&0000"])
    env.axis(10.0)
    env.step(0.2)
    env.axis(90.0)
    env.button(True)
    env.hat(0)
    assert env.hold() != ssm.HOLD_CONTROLLER
    env.mode.apply(_settings(hold=True))
    env.button(True)
    assert env.hold() != ssm.HOLD_CONTROLLER


def test_other_vid_pid_on_devices_tab_still_holds(env: SimpleNamespace) -> None:
    env.mode.set_controller_ignored([r"HID\VID_28DE&PID_1142&MI_02\8&2c3d&0&0000"])
    env.button(True)
    assert env.hold() == ssm.HOLD_CONTROLLER


def test_hold_ends_after_hold_for(env: SimpleNamespace) -> None:
    env.button(True)
    assert env.hold() == ssm.HOLD_CONTROLLER
    env.step(_HOLD_S - 1)
    assert env.hold() == ssm.HOLD_CONTROLLER
    env.step(1.5)
    assert env.hold() != ssm.HOLD_CONTROLLER
    assert "game controller" not in env.text()


def test_movement_restarts_hold_for(env: SimpleNamespace) -> None:
    env.button(True)
    env.step(_HOLD_S - 5)
    env.axis(30.0)
    env.step(0.2)
    env.axis(40.0)
    env.step(10)
    assert env.hold() == ssm.HOLD_CONTROLLER


def test_switching_setting_off_removes_hold(env: SimpleNamespace) -> None:
    env.button(True)
    assert env.hold() == ssm.HOLD_CONTROLLER
    env.mode.apply(_settings(hold=False))
    assert env.hold() != ssm.HOLD_CONTROLLER
    assert "game controller" not in env.text()
    # Off, input is not heard at all (detached).
    env.button(False)
    env.button(True)
    assert env.hold() != ssm.HOLD_CONTROLLER


def test_hold_order_full_screen_before_controller(env: SimpleNamespace) -> None:
    # Order of the holds: locked, no wake device, full screen, game
    # controller, display flag.
    env.button(True)
    env.mode._api.busy = True
    assert env.hold() == ssm.HOLD_FULLSCREEN
    env.mode._api.busy = False
    env.mode._api.display_flag = True
    assert env.hold() == ssm.HOLD_CONTROLLER
