# -*- coding: utf-8; -*-
# SPDX-License-Identifier: GPL-3.0-only

"""Tray menu item "Start with Windows" (01 S194): checked from the start-up
entry each time the menu opens, a click flips it. A fake start-up module
stands in; the real registry is never touched."""

from __future__ import annotations

import sys
import types
from collections.abc import Iterator
from types import SimpleNamespace

import fake_tray  # pyright: ignore[reportMissingImports]  (test/)
import pytest


@pytest.fixture
def entry(monkeypatch: pytest.MonkeyPatch) -> SimpleNamespace:
    state = {"on": False, "fail": False, "raise_read": False, "off_in_windows": False}
    calls: list[bool] = []
    opened: list[int] = []

    def get_state(store: object = None) -> str:
        if state["raise_read"]:
            raise OSError("registry unavailable")
        if state["off_in_windows"]:
            return "off_in_windows"
        return "on" if state["on"] else "off"

    def open_settings() -> bool:
        opened.append(1)
        return True

    def is_enabled(store: object = None) -> bool:
        if state["raise_read"]:
            raise OSError("registry unavailable")
        return state["on"]

    def set_enabled(on: bool, store: object = None) -> bool:
        calls.append(on)
        if state["fail"]:
            return False
        state["on"] = on
        return True

    module = types.ModuleType("gremlin.startup_entry")
    module.state = get_state  # type: ignore[attr-defined]
    module.open_windows_startup_settings = open_settings  # type: ignore[attr-defined]
    module.is_enabled = is_enabled  # type: ignore[attr-defined]
    module.set_enabled = set_enabled  # type: ignore[attr-defined]
    monkeypatch.setitem(sys.modules, "gremlin.startup_entry", module)
    import gremlin

    monkeypatch.setattr(gremlin, "startup_entry", module, raising=False)
    return SimpleNamespace(state=state, calls=calls, opened=opened)


@pytest.fixture
def tray(monkeypatch: pytest.MonkeyPatch) -> Iterator[fake_tray.Tray]:
    t = fake_tray.make(monkeypatch)
    t.window.show()
    yield t
    t.release()


_MF_CHECKED = 0x0008


def _items(tray: fake_tray.Tray) -> list[list]:
    tray.right_click()
    return tray.menu()


def _start_item(items: list[list]) -> list:
    return next(i for i in items if i[1] == fake_tray.consts()["ID_START_WITH_WINDOWS"])


def _click(tray: fake_tray.Tray) -> None:
    tray.command(fake_tray.consts()["ID_START_WITH_WINDOWS"])


def test_item_sits_above_the_separator_before_exit(
    entry: SimpleNamespace, tray: fake_tray.Tray
) -> None:
    items = _items(tray)
    ids = [i[1] for i in items]
    position = ids.index(fake_tray.consts()["ID_START_WITH_WINDOWS"])
    assert items[position][2] == "Start with Windows"
    assert ids[position + 1] == 0 and ids[position + 2] == fake_tray.consts()["ID_QUIT"]


@pytest.mark.parametrize("on", [False, True])
def test_tick_follows_the_entry_each_time_the_menu_opens(
    entry: SimpleNamespace, tray: fake_tray.Tray, on: bool
) -> None:
    entry.state["on"] = on
    assert bool(_start_item(_items(tray))[0] & _MF_CHECKED) is on
    entry.state["on"] = not on
    assert bool(_start_item(_items(tray))[0] & _MF_CHECKED) is (not on)


def test_click_flips_the_entry_both_ways(
    entry: SimpleNamespace, tray: fake_tray.Tray
) -> None:
    _click(tray)
    assert entry.state["on"] is True
    _click(tray)
    assert entry.state["on"] is False
    assert entry.calls == [True, False]


def test_command_id_reaches_the_toggle(
    entry: SimpleNamespace, tray: fake_tray.Tray
) -> None:
    # Only the low word of WPARAM is the command (the high word: 0 for a menu).
    tray.command(0x10000 | fake_tray.consts()["ID_START_WITH_WINDOWS"])
    assert entry.state["on"] is True


def test_start_up_failures_never_break_the_tray(
    entry: SimpleNamespace, tray: fake_tray.Tray, caplog: pytest.LogCaptureFixture
) -> None:
    entry.state["raise_read"] = True
    with caplog.at_level("WARNING", logger="system"):
        assert not _start_item(_items(tray))[0] & _MF_CHECKED
        _click(tray)  # no exception
    assert "Tray: reading the start-with-Windows entry failed" in caplog.text
    entry.state["raise_read"] = False
    entry.state["on"] = False
    entry.state["fail"] = True
    with caplog.at_level("WARNING", logger="system"):
        _click(tray)
    assert entry.state["on"] is False
    assert "Tray: Start with Windows change was not applied" in caplog.text


def test_off_in_windows_shows_unticked_and_click_opens_settings(
    entry: SimpleNamespace, tray: fake_tray.Tray
) -> None:
    entry.state["off_in_windows"] = True
    flags, _ident, text = _start_item(_items(tray))
    assert not flags & _MF_CHECKED
    assert text == "Start with Windows"
    _click(tray)
    assert entry.opened == [1]
    assert entry.calls == []  # nothing written
