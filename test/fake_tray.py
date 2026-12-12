# -*- coding: utf-8; -*-
# SPDX-License-Identifier: GPL-3.0-only

"""Test helper: the real tray (rust_install.new_system_tray) on an
off-screen QWindow, made without `native`: no tray window or icon reaches
Windows, every tray call is recorded instead. The Python it reaches (the
Backend, Configuration, tray memory, the trace notes) is faked here."""

from __future__ import annotations

import ctypes
from types import SimpleNamespace
from typing import Any

import pytest
import qt_app  # pyright: ignore[reportMissingImports]  (test/)
from PySide6 import QtCore, QtGui

from gremlin.ui import rust_install

Visibility = QtGui.QWindow.Visibility
WM_LBUTTONUP = 0x0202
WM_RBUTTONUP = 0x0205
WM_COMMAND = 0x0111


def consts() -> dict:
    return rust_install.system_tray_constants()


class Settings:
    """Configuration() for the tray's two options."""

    def __init__(
        self, minimize_to_tray: bool = False, notice_shown: bool = True
    ) -> None:
        self.values: dict[tuple[str, ...], object] = {
            ("global", "general", "minimize-to-tray"): minimize_to_tray,
            ("global", "internal", "tray-notice-shown"): notice_shown,
        }

    def exists(self, *key: str) -> bool:
        return tuple(key) in self.values

    def value(self, *key: str) -> object:
        return self.values[tuple(key)]

    def set(self, *key_and_value: object) -> None:
        *key, value = key_and_value
        self.values[tuple(str(k) for k in key)] = value


class Backend(QtCore.QObject):
    """The Backend's part the tray uses."""

    activityChanged = QtCore.Signal()
    quitRequested = QtCore.Signal()

    def __init__(self) -> None:
        super().__init__()
        self.gremlinActive = False
        self.engine = None
        self.toggled = 0

    def toggleActiveState(self) -> None:  # noqa: N802
        self.toggled += 1


class Tray(SimpleNamespace):
    """One fake-backed tray and what it did."""

    tray: QtCore.QObject
    window: QtGui.QWindow
    backend: Backend
    settings: Settings

    def message(self, message: int, wparam: int = 0, lparam: int = 0) -> int | None:
        return rust_install.system_tray_message(self.tray, message, wparam, lparam)

    def click(self) -> int | None:
        return self.message(consts()["WM_TRAY"], 0, WM_LBUTTONUP)

    def right_click(self, x: int = 0, y: int = 0) -> int | None:
        return self.message(
            consts()["WM_TRAY"], (y & 0xFFFF) << 16 | (x & 0xFFFF), WM_RBUTTONUP
        )

    def command(self, ident: int) -> int | None:
        return self.message(WM_COMMAND, ident, 0)

    def calls(self) -> list[dict]:
        return rust_install.system_tray_calls(self.tray)

    def notified(self, op: str) -> list[dict]:
        return [c for c in self.calls() if c["call"] == "notify" and c["op"] == op]

    def menu(self) -> list[list]:
        """The last menu shown: [flags, id, text] per entry."""
        menus = [c for c in self.calls() if c["call"] == "menu"]
        return menus[-1]["items"] if menus else []

    def menu_texts(self) -> list[str]:
        return [item[2] for item in self.menu() if item[2]]

    def state(self, key: str) -> int:
        return rust_install.system_tray_state(self.tray, key)

    def poke(self, key: str, value: int) -> None:
        rust_install.system_tray_poke(self.tray, key, value)

    def close(self, spontaneous: bool = True) -> bool:
        return rust_install.system_tray_close(self.tray, spontaneous)

    def release(self) -> None:
        rust_install.release_system_tray(self.tray)


def make(
    monkeypatch: pytest.MonkeyPatch,
    *,
    minimize_to_tray: bool = False,
    notice_shown: bool = True,
    window: QtGui.QWindow | None = None,
    settings: Any = None,  # noqa: ANN401
    real_warn: bool = False,
) -> Tray:
    """A tray on a new hidden off-screen window (or `window`). enter_tray and
    leave_tray answer from `ok` and record into `trayed`; the trace notes
    and warnings, the saved places and the window's visibility changes are
    recorded (`real_warn`: the warnings go to window_state.warn)."""
    qt_app.app()
    ok = {"enter": True, "leave": True}
    trayed: list[str] = []
    notes: list[str] = []
    warns: list[str] = []
    saved: list[object] = []
    monkeypatch.setattr(
        rust_install, "let_hidden_window_release_graphics", lambda w: None
    )
    monkeypatch.setattr(
        rust_install, "enter_tray", lambda w, e: trayed.append("enter") or ok["enter"]
    )
    monkeypatch.setattr(
        rust_install, "leave_tray", lambda w: trayed.append("leave") or ok["leave"]
    )
    monkeypatch.setattr(
        rust_install._SystemTrayBackend, "note", staticmethod(notes.append)
    )
    if not real_warn:
        monkeypatch.setattr(
            rust_install._SystemTrayBackend, "warn", staticmethod(warns.append)
        )
    from gremlin.ui import window_placement

    monkeypatch.setattr(window_placement, "save_window", saved.append)
    if window is None:
        window = QtGui.QWindow()
        window.setGeometry(-30000, -30000, 200, 100)
    seen: list[Visibility] = []
    window.visibilityChanged.connect(seen.append)
    backend = Backend()
    cfg = settings if settings is not None else Settings(minimize_to_tray, notice_shown)
    be = rust_install._SystemTrayBackend(
        window, backend=backend, configuration=lambda: cfg
    )
    tray = rust_install.new_system_tray(window, native=False, backend=be)
    return Tray(
        tray=tray,
        window=window,
        backend=backend,
        settings=cfg,
        ok=ok,
        trayed=trayed,
        notes=notes,
        warns=warns,
        saved=saved,
        seen=seen,
    )


def power_setting(data: int) -> tuple[object, int]:
    """A GUID_CONSOLE_DISPLAY_STATE report with `data`; (keep-alive, address)."""
    import uuid

    from gremlin import screen_saver_mode

    setting = screen_saver_mode.POWERBROADCAST_SETTING()
    guid = uuid.UUID("6fe69556-704a-47a0-8f24-c28d936fda47").bytes_le
    ctypes.memmove(ctypes.byref(setting.PowerSetting), guid, 16)
    setting.DataLength = 4
    setting.Data[0] = data
    return setting, ctypes.addressof(setting)
