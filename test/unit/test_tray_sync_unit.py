# -*- coding: utf-8; -*-
# SPDX-License-Identifier: GPL-3.0-only

"""The tray's one tray truth (01 S174, S175, S85, D-01-TRAY-TRUTH), on an
off-screen window with every tray call recorded (test/fake_tray.py). The
real-window checks are in test_tray_window_sync.py. Also the races: a tray
action while the main window is being destroyed, a power message during
shutdown."""

from __future__ import annotations

import sys
from collections.abc import Iterator

import fake_tray  # pyright: ignore[reportMissingImports]  (test/)
import pytest
import qt_app  # pyright: ignore[reportMissingImports]  (test/)
import shiboken6
from PySide6 import QtCore, QtGui, QtTest

from gremlin.ui import rust_install as _ri

Visibility = QtGui.QWindow.Visibility
_REAL_NOTE = _ri._SystemTrayBackend.__dict__["note"]
_APPS: list[QtCore.QCoreApplication] = []


@pytest.fixture(scope="module", autouse=True)
def _app() -> Iterator[QtCore.QCoreApplication]:
    app = qt_app.app()
    _APPS.append(app)
    yield app


@pytest.fixture
def tray(monkeypatch: pytest.MonkeyPatch) -> Iterator[fake_tray.Tray]:
    t = fake_tray.make(monkeypatch, minimize_to_tray=True)
    t.window.show()
    QtTest.QTest.qWait(20)
    t.notes.clear()
    yield t
    t.release()


@pytest.fixture
def hooked(monkeypatch: pytest.MonkeyPatch) -> list[tuple[str, str]]:
    """What reached sys.excepthook."""
    seen: list[tuple[str, str]] = []
    monkeypatch.setattr(
        sys, "excepthook", lambda t, v, tb: seen.append((t.__name__, str(v)))
    )
    return seen


def _c() -> dict:
    return fake_tray.consts()


def test_minimize_hides_after_the_minimize_has_finished(tray: fake_tray.Tray) -> None:
    tray.window.setVisibility(Visibility.Minimized)
    assert tray.window.visibility() == Visibility.Minimized  # not inside the signal
    QtTest.QTest.qWait(30)
    assert tray.window.visibility() == Visibility.Hidden
    assert tray.state("trayed") == 1
    assert "tray: entered (minimize)" in tray.notes


def test_trayed_follows_only_a_taken_call(tray: fake_tray.Tray) -> None:
    tray.ok["enter"] = False
    tray.window.hide()
    QtTest.QTest.qWait(30)
    assert tray.state("trayed") == 0
    assert tray.warns and "hiding to the tray failed" in tray.warns[0]


def test_tray_click_leaves_the_tray_with_its_cause(tray: fake_tray.Tray) -> None:
    tray.command(_c()["ID_SHOW"])  # Hide
    QtTest.QTest.qWait(30)
    assert "tray: entered (tray menu)" in tray.notes
    assert tray.click() == 0
    QtTest.QTest.qWait(30)
    assert tray.state("trayed") == 0
    assert "tray: left (tray click)" in tray.notes


def test_windows_showing_the_hidden_window_is_adopted(tray: fake_tray.Tray) -> None:
    tray.window.hide()
    QtTest.QTest.qWait(30)
    assert tray.state("trayed") == 1
    # Windows shows the window; Qt still has it hidden.
    tray.poke("native_state", 1)
    tray.poke("main_hwnd", 1234)
    taken = fake_tray.rust_install.system_tray_native_message(
        tray.tray, 1234, _c()["WM_SHOWWINDOW"], 1
    )
    assert taken is False
    assert tray.window.visibility() == Visibility.Hidden  # queued, not in the message
    QtTest.QTest.qWait(30)
    assert tray.window.visibility() == Visibility.Windowed
    assert tray.state("trayed") == 0
    assert "tray: left (Windows showed it)" in tray.notes
    assert tray.warns == [
        "shown by Windows while hidden to the tray; showing it and loading its pages"
    ]


def test_a_window_pos_show_is_adopted_too(tray: fake_tray.Tray) -> None:
    tray.window.hide()
    QtTest.QTest.qWait(30)
    tray.poke("native_state", 1)
    tray.poke("main_hwnd", 1234)
    native = fake_tray.rust_install.system_tray_native_message
    assert native(tray.tray, 1234, _c()["WM_WINDOWPOSCHANGED"], 0, 0x0001) is False
    QtTest.QTest.qWait(30)
    assert tray.window.visibility() == Visibility.Hidden  # not a show
    native(tray.tray, 1234, _c()["WM_WINDOWPOSCHANGED"], 0, _c()["SWP_SHOWWINDOW"])
    QtTest.QTest.qWait(30)
    assert tray.window.visibility() == Visibility.Windowed


def test_filter_ignores_other_windows(tray: fake_tray.Tray) -> None:
    tray.window.hide()
    QtTest.QTest.qWait(30)
    tray.poke("main_hwnd", 1234)
    fake_tray.rust_install.system_tray_native_message(
        tray.tray, 999, _c()["WM_SHOWWINDOW"], 1
    )
    QtTest.QTest.qWait(30)
    assert tray.window.visibility() == Visibility.Hidden
    assert tray.state("trayed") == 1


def test_power_messages_are_recorded(tray: fake_tray.Tray) -> None:
    c = _c()
    assert tray.message(c["WM_POWERBROADCAST"], c["PBT_APMSUSPEND"]) == 1
    tray.message(c["WM_POWERBROADCAST"], c["PBT_APMRESUMEAUTOMATIC"])
    keep, address = fake_tray.power_setting(0)
    tray.message(c["WM_POWERBROADCAST"], c["PBT_POWERSETTINGCHANGE"], address)
    keep.Data[0] = 2
    tray.message(c["WM_POWERBROADCAST"], c["PBT_POWERSETTINGCHANGE"], address)
    assert tray.notes[-4:] == ["sleeping", "resumed", "displays off", "displays dimmed"]


# --- Races ----------------------------------------------------------------------


def test_a_tray_action_while_the_window_is_destroyed(
    tray: fake_tray.Tray, hooked: list[tuple[str, str]], capsys: pytest.CaptureFixture
) -> None:
    """A hide queued its tray check, then the window went: the check, a
    tray click and a menu command each raise PySide's RuntimeError to
    sys.excepthook (as Python did; pywin32 also wrote its line), nothing
    else happens and nothing crashes."""
    tray.window.hide()  # queues the tray check
    shiboken6.delete(tray.window)
    QtTest.QTest.qWait(30)
    gone = "libshiboken: Internal C++ object (PySide6.QtGui.QWindow) already deleted."
    assert hooked == [("RuntimeError", gone)]
    assert tray.notes == [] and tray.trayed == []
    capsys.readouterr()
    assert tray.click() == 0
    assert tray.command(_c()["ID_SHOW"]) == 0
    assert tray.right_click() == 0
    assert hooked == [("RuntimeError", gone)] * 4
    assert capsys.readouterr().err.count("Python WNDPROC handler failed") == 3
    assert not [c for c in tray.calls() if c["call"] == "menu"]
    # The installer's quit request is still answered; the quit itself raises.
    assert tray.message(tray.state("quit_request")) == 1
    QtTest.QTest.qWait(30)
    assert len(hooked) == 5


def test_a_power_message_during_shutdown(
    tray: fake_tray.Tray, monkeypatch: pytest.MonkeyPatch, hooked: list[tuple[str, str]]
) -> None:
    """While the program closes the trace may already be torn down (its
    note raises): the power message is still answered and nothing escapes
    (Python's _note suppressed it). Once the tray is released its window is
    gone and no message reaches it."""
    from gremlin import window_state
    from gremlin.ui import rust_install

    c = _c()

    def torn_down(*_a: object, **_k: object) -> None:
        raise RuntimeError("window_state is shutting down")

    monkeypatch.setattr(rust_install._SystemTrayBackend, "note", _REAL_NOTE)
    monkeypatch.setattr(window_state, "note", torn_down)
    assert tray.message(c["WM_POWERBROADCAST"], c["PBT_APMSUSPEND"]) == 1
    keep, address = fake_tray.power_setting(0)
    assert (
        tray.message(c["WM_POWERBROADCAST"], c["PBT_POWERSETTINGCHANGE"], address) == 1
    )
    del keep
    assert hooked == []
    tray.release()
    assert tray.message(c["WM_POWERBROADCAST"], c["PBT_APMSUSPEND"]) is None
    assert tray.message(c["WM_POWERBROADCAST"], c["PBT_APMRESUMEAUTOMATIC"]) is None
    assert hooked == []
    calls = [x["call"] + ":" + x.get("op", "") for x in tray.calls()]
    assert calls[-6:] == [
        "unregister_display:",
        "destroy_window:",
        "notify:delete",
        "unregister_class:",
        "destroy_icon:",
        "destroy_icon:",
    ]


def test_released_twice(tray: fake_tray.Tray) -> None:
    tray.release()
    tray.release()
    assert tray.message(_c()["WM_POWERBROADCAST"], _c()["PBT_APMSUSPEND"]) is None
    assert tray.state("hwnd") == 0 and tray.state("filter_installed") == 0


def test_no_icon_keeps_the_window(monkeypatch: pytest.MonkeyPatch) -> None:
    t = fake_tray.make(monkeypatch, minimize_to_tray=True)
    try:
        t.poke("icon_present", 0)
        t.window.show()
        QtTest.QTest.qWait(20)
        t.window.setVisibility(Visibility.Minimized)
        QtTest.QTest.qWait(30)
        assert t.window.visibility() == Visibility.Minimized
        assert t.close() is False
    finally:
        t.release()


def test_an_icon_windows_refuses(
    monkeypatch: pytest.MonkeyPatch, caplog: pytest.LogCaptureFixture
) -> None:
    """Explorer refused the icon: a warning with pywin32's error and no icon;
    the window is never hidden then. Explorer restarting adds it again."""
    from gremlin.ui import rust_install

    rust_install.system_tray_poke_next("fail_add", 1460)
    with caplog.at_level("WARNING", logger="system"):
        t = fake_tray.make(monkeypatch, minimize_to_tray=True)
    try:
        assert t.state("icon_present") == 0
        added = [
            r
            for r in caplog.records
            if r.getMessage() == "Failed to add the system tray icon"
        ]
        assert len(added) == 1 and added[0].exc_info is not None
        assert added[0].exc_info[1].args[:2] == (1460, "Shell_NotifyIcon")
        assert t.message(t.state("taskbar_created")) == 0
        assert t.state("icon_present") == 1
        assert [x["op"] for x in t.notified("add")] == ["add", "add"]
    finally:
        t.release()


def test_a_tray_windows_refuses_to_make(
    monkeypatch: pytest.MonkeyPatch, caplog: pytest.LogCaptureFixture
) -> None:
    """No tray window: one warning with Windows' text; nothing is watched."""
    from gremlin.ui import rust_install

    rust_install.system_tray_poke_next("fail_create", 2)
    with caplog.at_level("WARNING", logger="system"):
        t = fake_tray.make(monkeypatch, minimize_to_tray=True)
    try:
        texts = [r.getMessage() for r in caplog.records]
        assert texts == [
            "Failed to create the system tray icon: "
            "The system cannot find the file specified."
        ]
        assert t.state("filter_installed") == 0 and t.notified("add") == []
        t.window.show()
        QtTest.QTest.qWait(20)
        assert t.notes == []
    finally:
        t.release()
