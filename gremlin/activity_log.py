# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""The activity log: one line per read or save, buffered and appended to
logs.txt in the logs folder. No UI imports; the Live Log Reader's Config tab
shows it (gremlin.ui.live_debug)."""

from __future__ import annotations

import os
import threading
from pathlib import Path

_LOCK = threading.Lock()
# Activity lines waiting to be written: they go to logs.txt in one append
# about a second after the last one (and always on quit), not one file
# open/append/close per read or save.
_buffer: list[str] = []


def log_path() -> Path:
    from gremlin.util import logs_dir

    return logs_dir() / "logs.txt"


def start() -> None:
    """Clear the log for this run. Lines already waiting are from this run
    (made while the program was starting) and are kept."""
    path = log_path()
    try:
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text("", encoding="utf-8")
    except OSError:
        return
    trace("READ", "Live Log", "start", path, "cleared")


def trace(
    action: str, window: str, function: str, path: object, result: str = "ok"
) -> None:
    """Append one read or save. A failure here must not change the file operation."""
    try:
        shown = os.path.normcase(os.path.abspath(str(path or "")))
        line = f"{action} | {window} | {function} | {shown} | {result}\n"
        with _LOCK:
            _buffer.append(line)
        from gremlin import deferred_write

        # Held until the application runs: writing needs the log folder,
        # which reads the settings, which may be what is being traced.
        deferred_write.schedule("activity-log", _write_buffer, hold=True)
    except Exception:
        return


def _write_buffer() -> None:
    """Append the waiting activity lines to logs.txt in one write."""
    with _LOCK:
        lines = list(_buffer)
        _buffer.clear()
    if not lines:
        return
    try:
        dest = log_path()
        dest.parent.mkdir(parents=True, exist_ok=True)
        with dest.open("a", encoding="utf-8") as handle:
            handle.write("".join(lines))
    except Exception:
        return


def flush() -> None:
    """Write the waiting activity lines now (the Config tab shows them)."""
    from gremlin import deferred_write

    deferred_write.flush("activity-log")


def empty(dest: Path) -> None:
    """Drop the waiting lines and empty the file at dest (Clear Log).
    Raises OSError if the file can't be written."""
    with _LOCK:
        _buffer.clear()
        dest.parent.mkdir(parents=True, exist_ok=True)
        dest.write_text("", encoding="utf-8")
