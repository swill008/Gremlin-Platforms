# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""The Home OSC card's second line (D-09-OSC-CARD-LINE): "Listening on ...",
the last message ("From <ip>: <address> <value>") until 3 s after the last
one, at most 4 changes a second in a flood, and "Server not started:
<reason>" in the warning colour. The Rust OscCardStatus over a stand-in
OscRuntime. The rules (every line, the 3 s and 250 ms timers stepped on a
virtual clock) are proven against the old Python model in
native/crates/ui/src/osc_monitor_window/tests.rs; this runs the Qt model:
the runtime's signals reach it, its timers run in real time."""

from __future__ import annotations

import time
from typing import Any

import pytest
import rust_osc  # pyright: ignore[reportMissingImports]  (test/)
from PySide6 import QtCore
from rust_osc import OscCardStatus  # pyright: ignore[reportMissingImports]  (test/)


class FakeRuntime(QtCore.QObject):
    incoming = QtCore.Signal(str, object, object)
    listenChanged = QtCore.Signal()

    def __init__(self) -> None:
        super().__init__()
        self.info: dict[str, Any] = {
            "state": "listening", "host": "0.0.0.0", "port": 9000, "reason": ""
        }

    def listenInfo(self) -> dict[str, Any]:  # noqa: N802
        return dict(self.info)

    def set(self, **info: Any) -> None:  # noqa: ANN401
        self.info = {"host": "0.0.0.0", "port": 9000, "reason": "", **info}
        self.listenChanged.emit()


@pytest.fixture
def now() -> list[float]:
    """Kept so the tests read as before; the Rust model runs on its own clock."""
    if QtCore.QCoreApplication.instance() is None:
        QtCore.QCoreApplication([])
    return [0.0]


@pytest.fixture
def rt() -> FakeRuntime:
    return FakeRuntime()


def _msg(rt: FakeRuntime, address: str, *values: object) -> None:
    rt.incoming.emit(address, values, ("192.168.1.20", 53000))
    rust_osc.pump()


def test_listening_lines(now: list[float], rt: FakeRuntime) -> None:
    s = OscCardStatus(rt)
    assert (s.text, s.warn) == ("Listening on all addresses, port 9000", False)
    rt.set(state="listening", host="192.168.1.5", port=8000)
    assert (s.text, s.warn) == ("Listening on 192.168.1.5:8000", False)


def test_failed_is_a_warning_until_it_starts(
    now: list[float], rt: FakeRuntime
) -> None:
    s = OscCardStatus(rt)
    for reason in (
        "port 9000 is in use",
        "10.0.0.9 is not an address of this PC",
        "Windows refused port 9000",
    ):
        rt.set(state="failed", reason=reason)
        assert (s.text, s.warn) == (f"Server not started: {reason}", True)
    rt.set(state="listening")
    assert (s.text, s.warn) == ("Listening on all addresses, port 9000", False)


def test_closed_lines(now: list[float], rt: FakeRuntime) -> None:
    s = OscCardStatus(rt)
    rt.set(state="closed", reason="off")
    assert (s.text, s.warn) == (
        "Not listening (Listen for OSC messages is off)", False
    )
    rt.set(state="closed", reason="")
    assert (s.text, s.warn) == ("Not listening yet", False)


def test_message_then_back_after_3s_from_last(
    now: list[float], rt: FakeRuntime
) -> None:
    s = OscCardStatus(rt)
    _msg(rt, "/fader/1", 0.5, 3)
    assert s.text == "From 192.168.1.20: /fader/1 0.5"
    _msg(rt, "/ping")  # no values: the address alone
    rust_osc.pump(500)  # past the throttle window
    _msg(rt, "/b", "hello")
    assert s.text == "From 192.168.1.20: /b hello"
    # The 3 s count starts again at every message (a single-shot restarted):
    # 2.7 s after the last one the message is still there.
    rust_osc.pump(2700)
    assert s.text == "From 192.168.1.20: /b hello"
    rust_osc.pump(700)
    assert s.text == "Listening on all addresses, port 9000"


def test_long_value_is_cut(now: list[float], rt: FakeRuntime) -> None:
    s = OscCardStatus(rt)
    _msg(rt, "/t", "x" * 100)
    assert s.text == "From 192.168.1.20: /t " + "x" * 40 + "…"


def test_flood_is_throttled_to_250ms_showing_newest(
    now: list[float], rt: FakeRuntime
) -> None:
    s = OscCardStatus(rt)
    seen: list[str] = []
    shown_at: list[float] = []

    def changed() -> None:
        seen.append(s.text)
        shown_at.append(time.monotonic())

    s.changed.connect(changed)
    _msg(rt, "/a", 1)
    for i in range(2, 50):
        rt.incoming.emit("/a", (i,), ("192.168.1.20", 53000))
    rust_osc.pump(100)
    # Only the first shows at once; the newest waits for the throttle.
    assert seen == ["From 192.168.1.20: /a 1"]
    # The throttle's timer runs in real time: wait for it (a busy PC makes it late),
    # then check what it showed and that it kept 250 ms after the first line.
    deadline = time.monotonic() + 5.0
    while len(seen) < 2 and time.monotonic() < deadline:
        rust_osc.pump(20)
    rust_osc.pump(100)
    assert seen[-1] == "From 192.168.1.20: /a 49"
    assert len(seen) == 2
    assert shown_at[1] - shown_at[0] >= 0.249, shown_at
    # After the throttle window a message shows at once again. The window counts
    # from when /a 49 showed (its timer can come late on a busy PC), not the pumps.
    while time.monotonic() - shown_at[-1] < 0.3:
        rust_osc.pump(20)
    _msg(rt, "/a", 50)
    assert seen[-1] == "From 192.168.1.20: /a 50"


def test_failure_shows_over_a_message(now: list[float], rt: FakeRuntime) -> None:
    s = OscCardStatus(rt)
    _msg(rt, "/a", 1)
    rt.set(state="failed", reason="port 9000 is in use")
    assert (s.text, s.warn) == ("Server not started: port 9000 is in use", True)
    # The back-to-listening timer is stopped: the warning stays past 3 s.
    rust_osc.pump(3300)
    assert (s.text, s.warn) == ("Server not started: port 9000 is in use", True)


def test_listening_change_keeps_the_message(
    now: list[float], rt: FakeRuntime
) -> None:
    s = OscCardStatus(rt)
    _msg(rt, "/a", 1)
    rt.set(state="listening", port=9001)
    assert s.text == "From 192.168.1.20: /a 1"
    rust_osc.pump(3300)  # the timer's turn
    assert s.text == "Listening on all addresses, port 9001"


def test_runtime_signals_reach_the_card_in_the_call(
    now: list[float], rt: FakeRuntime
) -> None:
    s = OscCardStatus(rt)
    rt.set(state="listening", host="192.168.1.5", port=8000)
    rt.incoming.emit("/a", (1,), ("1.2.3.4", 5))
    # No pump: the Python model took the signals in the emit.
    assert s.text == "From 1.2.3.4: /a 1"
