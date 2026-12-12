# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only
# TEMP (TMP-34): removed at J3 (the switch); facade over the Rust owner, goes with the Python sources

"""The program's log file handlers (system.log, user.log, event.log). Python's
`Formatter` still makes each line; the file itself (opening, the rotation at
a size, a new file each session, Windows line ends) belongs to the Rust
owner (core::log_file, through gremlin_ui.RustLogFile)."""

from __future__ import annotations

import logging
import logging.handlers
from typing import Any


def _rust() -> Any:  # noqa: ANN401
    from gremlin import rust_ui

    return rust_ui.load()


class RotatingLogHandler(logging.handlers.RotatingFileHandler):
    """`RotatingFileHandler` whose file is written by the Rust owner."""

    def __init__(
        self, filename: str, maxBytes: int, backupCount: int, encoding: str = "utf-8"
    ) -> None:
        # The file is opened by the owner, now (the stream stays closed here).
        super().__init__(
            filename,
            maxBytes=maxBytes,
            backupCount=backupCount,
            encoding=encoding,
            delay=True,
        )
        self._file = _rust().RustLogFile(
            self.baseFilename, "rotate", maxBytes, backupCount
        )

    @property
    def maxBytes(self) -> int:  # noqa: N802  (the stdlib's attribute name)
        return self._max_bytes

    @maxBytes.setter
    def maxBytes(self, value: int) -> None:  # noqa: N802
        # Changed while the handler is in use (trace.log's Max size): the owner
        # applies it from the next line, as `shouldRollover` read it per line.
        self._max_bytes = value
        owner = getattr(self, "_file", None)
        if owner is not None:
            owner.set_max_bytes(value)

    def emit(self, record: logging.LogRecord) -> None:
        try:
            self._file.emit(self.format(record))
        except Exception:  # noqa: BLE001  (as logging: told on stderr, never raised)
            self.handleError(record)

    def close_file(self) -> None:
        """Closes the file only; the next line opens it again for appending
        (what closing and clearing `.stream` did on the stdlib handler)."""
        self._file.close()

    def close(self) -> None:
        self._file.close()
        super().close()


class SessionLogHandler(logging.FileHandler):
    """`FileHandler(mode="w")` whose file is written by the Rust owner: a new
    file each session."""

    def __init__(self, filename: str, encoding: str = "utf-8") -> None:
        super().__init__(filename, mode="w", encoding=encoding, delay=True)
        self._file = _rust().RustLogFile(self.baseFilename, "session")

    def emit(self, record: logging.LogRecord) -> None:
        try:
            self._file.emit(self.format(record))
        except Exception:  # noqa: BLE001
            self.handleError(record)

    def close(self) -> None:
        self._file.close()
        super().close()
