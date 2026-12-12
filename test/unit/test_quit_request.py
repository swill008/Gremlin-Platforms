"""01 S173: the installer's quit request reaches the tray window, which
answers it and then quits the way the tray's Exit (File > Exit) does."""

from __future__ import annotations

from collections.abc import Iterator

import fake_tray  # pyright: ignore[reportMissingImports]  (test/)
import pytest
import qt_app  # pyright: ignore[reportMissingImports]  (test/)
from PySide6 import QtCore, QtGui, QtTest


@pytest.fixture
def tray(monkeypatch: pytest.MonkeyPatch) -> Iterator[fake_tray.Tray]:
    qt_app.app()
    t = fake_tray.make(monkeypatch)
    yield t
    t.release()


def test_the_tray_window_takes_the_registered_quit_request(
    tray: fake_tray.Tray,
) -> None:
    consts = fake_tray.consts()
    assert consts["QUIT_REQUEST_NAME"] == "GremlinPlatformsQuitRequest"
    assert consts["QUIT_REQUEST_HANDLED"] == 1
    # The native tray registers the name with RegisterWindowMessageW.
    from pathlib import Path

    cpp = Path(__file__).resolve().parents[2] / "native/crates/ui/src/system_tray.cpp"
    assert f'L"{consts["QUIT_REQUEST_NAME"]}"' in cpp.read_text(encoding="utf-8")
    request = tray.state("quit_request")
    assert request != 0
    assert tray.message(request) is not None


def test_the_request_is_answered_then_quits_from_the_event_loop(
    tray: fake_tray.Tray,
) -> None:
    quits: list[bool] = []
    tray.backend.quitRequested.connect(lambda: quits.append(tray.window.isVisible()))
    # The installer waits on the answer: nothing quits inside it.
    assert tray.message(tray.state("quit_request")) == 1
    assert quits == []
    deadline = QtCore.QDeadlineTimer(2000)
    while not quits and not deadline.hasExpired():
        QtCore.QCoreApplication.processEvents()
    # Shown first (the cause "quit" for the Window trace), then the same
    # signal File > Exit's quitGremlin uses.
    assert quits == [True]


def test_the_quit_is_the_tray_exit_path(tray: fake_tray.Tray) -> None:
    quits: list[QtGui.QWindow.Visibility] = []
    tray.backend.quitRequested.connect(lambda: quits.append(tray.window.visibility()))
    tray.command(fake_tray.consts()["ID_QUIT"])
    assert quits == [QtGui.QWindow.Visibility.Windowed]
    QtTest.QTest.qWait(20)
    assert "tray: left (quit)" in tray.notes
