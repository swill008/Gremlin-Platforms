# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""Helpers for the Screen Saver Mode window tests (family F): open the
window the way a person does (Tools menu), read and drive its named items,
read the mode's `state`. Everything goes through the control API's window
calls and `state`; nothing here imports the program's code.

The Rust program answers `window.open`, `window.close`, `window.press` and
`window.type` with "not built" for now (TMP-81), so the window is opened by
running the Tools > Screen Saver Mode… action, a button is pressed by running
its action (`action.run`; the API is the default, a real click only where the
click is what is tested), text goes in with `window.key` on the focused box,
and Escape closes the window (the window's own EscapeCloses)."""

from __future__ import annotations

import time
from collections.abc import Callable
from typing import Any

from behaviour.harness import Program  # pyright: ignore[reportMissingImports]

from . import window_tools as wt
from . import wtools
from .harness import POLL_S, WAIT_S, Item, Ui

TITLE = "Screen Saver Mode"
MENU_ITEM = "Screen Saver Mode…"
ORDER_WARNING = (
    "Power off comes at or before the screen saver: the screen saver won't show."
)
TAB_CHOICES = {
    "ssmTabSettings": "Settings",
    "ssmTabDevices": "Devices",
    "ssmTabWake": "Wake PC",
}
STATUS_LABELS = [
    "Listener",
    "Your idle time",
    "Windows' idle time",
    "Screen saver",
    "Power off displays",
    "Wake-ups",
    "Hold",
    "Last time away",
    "Devices back on",
]


def main_title(ui: Ui) -> str:
    """The main window's title (the first one listed)."""
    return ui.titles()[0]


def open_window(ui: Ui) -> list[Item]:
    """Tools > Screen Saver Mode…; returns the window's rows (with details)."""
    ui.act(main_title(ui), "tools.screenSaverMode")
    ui.wait(TITLE, lambda items: True, "the Screen Saver Mode window")
    return wait_rows(ui, lambda r: has(r, "ssmEnabled"), "the window's switch")


def close_window(ui: Ui) -> None:
    """Escape closes it; waits (bounded) until it is gone. In a text box the
    first Escape only leaves the box and keeps its text (01 S134), so a
    second one closes the window."""
    wtools.key(ui, TITLE, "Escape")
    leave_by = time.monotonic() + 1.5
    while TITLE in ui.titles() and time.monotonic() < leave_by:
        time.sleep(POLL_S)
    if TITLE in ui.titles():
        wtools.key(ui, TITLE, "Escape")
    deadline = time.monotonic() + WAIT_S
    while TITLE in ui.titles():
        assert time.monotonic() < deadline, "the window did not close"
        time.sleep(POLL_S)


def reopen(ui: Ui) -> list[Item]:
    """Closes the window and opens it again: what was saved shows."""
    close_window(ui)
    return open_window(ui)


def rows(ui: Ui) -> list[Item]:
    return wt.rows(ui, TITLE, record=False)


def wait_rows(ui: Ui, ready: Callable[[list[Item]], object], what: str) -> list[Item]:
    return wtools.wait(ui, TITLE, ready, what)


def has(items: list[Item], name: str) -> bool:
    return any(i.get("name") == name for i in items)


def get(items: list[Item], name: str) -> Item:
    found = [i for i in items if i.get("name") == name]
    assert found, (name, [i.get("name") for i in items if i.get("name")])
    return found[0]


def text_of(items: list[Item], name: str) -> str:
    return str(get(items, name).get("text", ""))


def checked(items: list[Item], name: str) -> bool:
    return bool(get(items, name).get("checked"))


def click(ui: Ui, name: str) -> None:
    """A real click on a named item (only where the click is what is tested)."""
    wtools.click(ui, TITLE, name)


def act(ui: Ui, action: str, **args: Any) -> Any:  # noqa: ANN401
    """Runs one of the window's actions (`screenSaver.*`)."""
    return ui.act(TITLE, action, **args)


def type_keys(ui: Ui, name: str, text: str) -> None:
    """Types into a number box key by key and presses Enter (a real click,
    keys: the box's own typing, which window.type does not reach, is tested)."""
    wtools.click(ui, TITLE, name)  # real click: focuses the box to type in
    wtools.key(ui, TITLE, "ctrl+a", item=name)
    if text:
        wtools.key(ui, TITLE, " ".join(text), item=name)
    else:
        wtools.key(ui, TITLE, "Delete", item=name)
    wtools.key(ui, TITLE, "Return", item=name)


def type_into(ui: Ui, name: str, text: str, enter: bool = True) -> None:
    """Clicks the box, replaces its text and (by default) presses Enter,
    which saves a typed wait (the box also saves when it is left)."""
    ui.type(TITLE, name, text)
    if enter:
        wtools.key(ui, TITLE, "Return", item=name)


def mode(ui: Ui) -> dict[str, Any]:
    """`state.screen_saver_mode`: the mode's status."""
    return dict(ui.program.call("state")["screen_saver_mode"])


def settle(
    ui: Ui, ready: Callable[[dict[str, Any]], object], what: str
) -> dict[str, Any]:
    """Polls the mode's state until `ready(state)` (bounded)."""
    deadline = time.monotonic() + WAIT_S
    while True:
        now = mode(ui)
        if ready(now):
            return now
        assert time.monotonic() < deadline, f"Waited for {what}: {now}"
        time.sleep(POLL_S)


def open_tab(ui: Ui, tab: str) -> list[Item]:
    """Shows a tab (ssmTabSettings, ssmTabDevices, ssmTabWake)."""
    act(ui, "screenSaver.showTab", tab=TAB_CHOICES[tab])
    return wait_rows(ui, lambda r: checked(r, tab), f"the {tab} tab")


def restart(program: Program) -> None:
    """Stops the program and starts it again on the same user folder
    (window-test tools W9: harness only)."""
    program.stop()
    program.start()


def fake_windows(ui: Ui, **readings: object) -> None:
    """What the Windows side reports (screen saver file, waits, idle time,
    full-screen program, display request, locked), set in test mode.

    NEEDED by J3 (tool W7): test mode has no call for it, so a test that
    needs it fails here with "No call" and is marked xfail."""
    ui.program.call("test.set_windows", **readings)


def fake_scans(ui: Ui, **scans: object) -> None:
    """The device scan rows, Windows' power requests, whether Windows lets a
    program be ignored, and the remembered devices, set in test mode.

    NEEDED by J3 (tool W7): see `fake_windows`. Test mode's scans are the
    real ones (HID reads, an elevated powercfg): a test never presses a
    Refresh button until this call exists."""
    ui.program.call("test.set_scans", **scans)
