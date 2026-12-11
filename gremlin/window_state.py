# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""What is known about the main window (01 S175-S178): the plain store the
window taps fill, the window event lines (note, warn) and last_known for the
Not responding dump. No UI imports: the UI side (gremlin.ui.window_trace)
registers the reader that builds the Save Window State text.

note(), warn() and last_known() may be called from any thread. Nothing here
starts a thread, waits or raises."""

from __future__ import annotations

import logging
import threading
import time
from collections.abc import Callable

from gremlin import trace

MAIN = "Main window"

_lock = threading.Lock()
_last: dict[str, object] = {}
_pages: dict[str, str] = {}
_tray_reader: Callable[[], bool] | None = None
_state_reader: Callable[[], str] | None = None


def _log() -> logging.Logger:
    return logging.getLogger("system")


def clock_text() -> str:
    return time.strftime("%H:%M:%S")


def remember(**values: object) -> None:
    with _lock:
        _last.update(values)


def recall(key: str) -> object:
    with _lock:
        return _last.get(key)


def set_page(name: str, what: str) -> None:
    """A page's last report (loaded, unloaded, failed to load)."""
    with _lock:
        _pages[str(name)] = str(what)
        _last["pages"] = dict(_pages)


def snapshot() -> tuple[dict[str, str], dict[str, object]]:
    """Copies of the pages and of the remembered values."""
    with _lock:
        return dict(_pages), dict(_last)


def note(control: str, text: str, ring: bool = True) -> None:
    """One window event: to the recent events when ring, and a WINDOW line
    while the Window row is on. Any thread; never raises."""
    try:
        text = str(text)
        if ring:
            trace.recent(str(control), text)
        trace.window(str(control), text)
        if text.startswith("displays "):
            remember(displays=text[len("displays "):], displays_at=clock_text())
        elif text in ("sleeping", "resumed"):
            remember(power=text, power_at=clock_text())
    except Exception:
        pass


def warn(text: str) -> None:
    """system.log Warning "Window: <text>" followed by the recent events
    (S175); the line also goes to the recent events. Never raises."""
    try:
        lines = trace.recent_lines()
        body = "\n".join(f"  {line}" for line in lines) or "  (none)"
        _log().warning(
            "Window: %s\nRecent window events (last %d):\n%s",
            text, trace.RECENT_MAX, body,
        )
    except Exception:
        pass
    note(MAIN, f"warning: {text}")


def set_tray_state_reader(fn: Callable[[], bool] | None) -> None:
    """The tray's own "hidden to the tray" flag, for the differ mark."""
    global _tray_reader
    _tray_reader = fn


def tray_says() -> bool | None:
    reader = _tray_reader
    if reader is None:
        return None
    try:
        return bool(reader())
    except Exception:
        return None


def set_state_reader(fn: Callable[[], str] | None) -> None:
    """The UI's Save Window State text builder (gremlin.ui.window_trace
    registers it when it is imported)."""
    global _state_reader
    _state_reader = fn


def state_text() -> str:
    """The Save Window State block. Main thread; raises RuntimeError when the
    UI side has not registered its reader."""
    reader = _state_reader
    if reader is None:
        raise RuntimeError("window trace not installed")
    return reader()


def last_known() -> dict:
    """Plain values kept by the taps (any thread; no Qt calls): for the
    Not responding dump."""
    with _lock:
        out = dict(_last)
    out["tray_says_trayed"] = tray_says()
    return out


def reset_for_tests() -> None:
    global _tray_reader
    with _lock:
        _last.clear()
        _pages.clear()
    _tray_reader = None
