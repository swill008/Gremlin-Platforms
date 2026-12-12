# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only
# TEMP (TMP-34): removed at J3 (the switch); facade over the Rust owner, goes with the Python sources

"""The activity log: one line per read or save, buffered and appended to
logs.txt in the logs folder. No UI imports; the Live Log Reader's Config tab
shows it (gremlin.ui.live_debug).

The lines and the file's bytes belong to the Rust owner
(core::activity_log, through gremlin_ui.RustActivityLog); this module makes
the path text, asks for the write through gremlin.deferred_write and keeps its
public names."""

from __future__ import annotations

import os
from pathlib import Path
from typing import Any


def _owner() -> Any:  # noqa: ANN401
    """The one activity log owner of the process (made on first use)."""
    global _log
    if _log is None:
        from gremlin import rust_ui

        _log = rust_ui.load().RustActivityLog()
    return _log


_log: Any = None


class _Buffer:
    """The waiting lines, as `_buffer` was a list (tests clear it)."""

    def clear(self) -> None:
        _owner().clear()

    def __len__(self) -> int:
        return int(_owner().pending())


# Activity lines waiting to be written: they go to logs.txt in one append
# about a second after the last one (and always on quit), not one file
# open/append/close per read or save.
_buffer = _Buffer()


def log_path() -> Path:
    from gremlin.util import logs_dir

    return logs_dir() / "logs.txt"


def start() -> None:
    """Clear the log for this run. Lines already waiting are from this run
    (made while the program was starting) and are kept."""
    path = log_path()
    try:
        _owner().start(str(path))
    except OSError:
        return
    trace("READ", "Live Log", "start", path, "cleared")


def trace(
    action: str, window: str, function: str, path: object, result: str = "ok"
) -> None:
    """Append one read or save. A failure here must not change the file operation."""
    try:
        shown = os.path.normcase(os.path.abspath(str(path or "")))
        _owner().push(action, window, function, shown, result)
        from gremlin import deferred_write

        # Held until the application runs: writing needs the log folder,
        # which reads the settings, which may be what is being traced.
        deferred_write.schedule("activity-log", _write_buffer, hold=True)
    except Exception:
        return


def _write_buffer() -> None:
    """Append the waiting activity lines to logs.txt in one write."""
    owner = _owner()
    if not owner.pending():
        return
    try:
        dest = log_path()
    except Exception:
        # The lines were taken before the folder was asked for.
        owner.clear()
        return
    try:
        owner.write_to(str(dest))
    except Exception:
        return


def flush() -> None:
    """Write the waiting activity lines now (the Config tab shows them)."""
    from gremlin import deferred_write

    deferred_write.flush("activity-log")


def empty(dest: Path) -> None:
    """Drop the waiting lines and empty the file at dest (Clear Log).
    Raises OSError if the file can't be written."""
    _owner().empty(str(dest))
