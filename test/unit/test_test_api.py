# -*- coding: utf-8; -*-
# SPDX-License-Identifier: GPL-3.0-only

"""Test mode's control calls (gremlin/test_api.py, spec 13): refused in
normal mode, and the parts that need no running program (the fake clock,
the fake vJoy driver, the input values). The real path, end to end, is
test_test_api_e2e.py."""

from __future__ import annotations

import ctypes
import threading
import time

import pytest

from gremlin import control_api, test_api

_CALLS = ("test.send_input", "test.read_outputs", "test.step_clock", "test.reset")


@pytest.fixture
def switch_on(monkeypatch: pytest.MonkeyPatch) -> None:
    monkeypatch.setattr(control_api, "allowed", lambda: True)


def test_normal_mode_is_not_test_mode(monkeypatch: pytest.MonkeyPatch) -> None:
    monkeypatch.delenv(test_api.ENV, raising=False)
    assert not test_api.enabled()
    assert not test_api.requested(["joystick_gremlin.py", "--profile", "x.xml"])
    assert test_api.requested(["joystick_gremlin.py", "--test-api"])
    monkeypatch.setenv(test_api.ENV, "1")
    assert test_api.requested(["joystick_gremlin.py"])


@pytest.mark.parametrize("call", _CALLS)
def test_normal_mode_refuses_the_test_calls(switch_on: None, call: str) -> None:
    control_api.register_test_calls()  # what attach_ui does; nothing joins
    args = {"device": "x", "kind": "axis", "id": 1, "value": 0.5}
    reply = control_api.dispatch(call, args if call == "test.send_input" else {})
    assert reply["ok"] is False
    assert reply["code"] == "unknown_call"


def test_test_mode_counts_the_switch_as_on_without_saving_it(
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    """13 S32: in test mode "Allow control from other programs" counts as on
    for that session; the saved setting stays off."""
    from gremlin.config import Configuration

    saved = {"value": False}
    monkeypatch.setattr(Configuration, "value", lambda self, *key: saved["value"])
    assert not control_api.allowed()
    monkeypatch.setattr(test_api, "_enabled", True)
    assert control_api.allowed()
    assert control_api.dispatch("hello", {})["ok"] is True
    assert saved["value"] is False


def test_normal_mode_does_not_list_the_test_calls() -> None:
    control_api.register_test_calls()
    names = {c["name"] for c in control_api.calls()}
    assert not names & set(_CALLS)


# --- the fake clock --------------------------------------------------------------


def test_the_fake_clock_moves_only_when_stepped() -> None:
    clock = test_api.FakeClock(1000.0, 50.0)
    woke = threading.Event()

    def loop() -> None:
        clock.sleep(0.5)
        woke.set()

    thread = threading.Thread(target=loop, daemon=True)
    thread.start()
    deadline = time.monotonic() + 5
    while clock.sleeping() == 0 and time.monotonic() < deadline:
        time.sleep(0.01)
    assert clock.sleeping() == 1
    assert clock.step(0.4) == 0
    assert not woke.is_set()
    assert clock.monotonic() == pytest.approx(50.4)
    assert clock.now() == pytest.approx(1000.4)
    assert clock.step(0.1) == 1
    thread.join(5)
    assert woke.is_set()
    assert clock.monotonic() == pytest.approx(50.5)


def test_a_step_wakes_a_loop_once_per_due_sleep() -> None:
    clock = test_api.FakeClock(0.0, 0.0)
    ticks: list[float] = []
    stop = threading.Event()

    def loop() -> None:
        while not stop.is_set() and len(ticks) < 10:
            clock.sleep(0.1)
            ticks.append(round(clock.monotonic(), 3))

    thread = threading.Thread(target=loop, daemon=True)
    thread.start()
    deadline = time.monotonic() + 5
    while clock.sleeping() == 0 and time.monotonic() < deadline:
        time.sleep(0.01)
    assert clock.step(0.35) == 3
    assert ticks == [0.1, 0.2, 0.3]
    stop.set()
    clock.step(1.0)
    thread.join(5)


# --- the fake vJoy driver ---------------------------------------------------------


def test_the_fake_vjoy_driver_keeps_what_was_set() -> None:
    driver = test_api.FakeVJoyDriver((1, 2))
    fns = driver.functions()
    assert fns["GetVJDStatus"](1) == 1  # free
    assert fns["GetVJDStatus"](3) == 3  # missing
    assert fns["SetAxis"](32767, 1, 0x30) is False  # not acquired
    assert fns["AcquireVJD"](1)
    assert fns["GetVJDStatus"](1) == 0  # owned
    out = ctypes.c_ulong()
    fns["GetVJDAxisMax"](1, 0x30, ctypes.byref(out))
    assert out.value == 32767
    assert fns["SetAxis"](32767, 1, 0x30)
    assert fns["SetBtn"](True, 1, 5)
    assert fns["SetContPov"](9000, 1, 1)
    state = driver.read()["1"]
    assert state["axes"]["1"] == 1.0
    assert state["buttons"] == [5]
    assert state["hats"]["1"] == [1, 0]
    assert driver.button_count(2) == 56
    driver.reset()
    state = driver.read()["1"]
    assert state["axes"]["1"] == pytest.approx(0.0, abs=1e-4)
    assert state["buttons"] == []
    assert state["hats"]["1"] == [0, 0]


@pytest.mark.parametrize(
    ("kind", "value", "expected"),
    [
        ("axis", 1.0, (1, 32767)),
        ("axis", -1.0, (1, -32768)),
        ("axis", 0.5, (1, 16384)),
        ("button", True, (2, 1)),
        ("button", False, (2, 0)),
        ("hat", [0, 1], (3, 0)),
        ("hat", [-1, -1], (3, 22500)),
        ("hat", [0, 0], (3, -1)),
    ],
)
def test_input_values_become_the_drivers_numbers(
    kind: str, value: object, expected: tuple[int, int]
) -> None:
    assert test_api._raw_value(kind, value) == expected  # noqa: SLF001


@pytest.mark.parametrize(
    ("kind", "value"), [("axis", True), ("button", 0.5), ("hat", [2, 0]), ("hat", 1)]
)
def test_wrong_input_values_are_bad_args(kind: str, value: object) -> None:
    with pytest.raises(control_api.CallError) as error:
        test_api._raw_value(kind, value)  # noqa: SLF001
    assert error.value.code == "bad_args"
