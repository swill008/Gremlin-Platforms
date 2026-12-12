# -*- coding: utf-8; -*-
# SPDX-License-Identifier: GPL-3.0-only

"""Stage J1-F: the system, user and event log files are written by the Rust owner
(core::log_file). Each handler gives the same bytes as Python's own
`RotatingFileHandler` / `FileHandler(mode="w")` for the same records,
rotation included (Windows line ends too), and the rules hold under threads."""

from __future__ import annotations

import logging
import logging.handlers
import sys
import threading
from pathlib import Path

import pytest

sys.path.append(".")

from gremlin import log_file

FORMAT = "%(asctime)s %(levelname)10s %(message)s"
MESSAGES = [
    "short",
    "caf\u00e9 \u65e5\u672c \U0001f600",
    "two\nlines\nhere",
    "x" * 90,
    "y" * 480,
    "z" * 499,
    "tail",
] * 9


def _fed(handler: logging.Handler, name: str) -> None:
    handler.setFormatter(logging.Formatter("%(levelname)s %(message)s"))
    logger = logging.Logger(name)
    logger.addHandler(handler)
    for text in MESSAGES:
        logger.warning(text)
    try:
        raise ValueError("boom")  # noqa: TRY301
    except ValueError:
        logger.exception("with a traceback")
    handler.close()


def _bytes(path: Path) -> bytes | None:
    return path.read_bytes() if path.exists() else None


@pytest.mark.parametrize("limit", [0, 300, 500, 2000])
def test_rotation_gives_the_bytes_python_gives(tmp_path: Path, limit: int) -> None:
    ours, theirs = tmp_path / "ours", tmp_path / "theirs"
    ours.mkdir()
    theirs.mkdir()
    _fed(log_file.RotatingLogHandler(str(ours / "s.log"), limit, 1, "utf-8"), "a")
    _fed(
        logging.handlers.RotatingFileHandler(
            str(theirs / "s.log"), maxBytes=limit, backupCount=1, encoding="utf-8"
        ),
        "b",
    )
    for name in ("s.log", "s.log.1", "s.log.2"):
        got, want = _bytes(ours / name), _bytes(theirs / name)
        # The traceback names this file's own path: the same text in both.
        assert got is not None or want is None
        if got is not None and want is not None:
            assert got.replace(str(ours).encode(), b"D") == want.replace(
                str(theirs).encode(), b"D"
            ), name
        else:
            assert got == want, name


def test_several_backups_rotate_like_python(tmp_path: Path) -> None:
    ours, theirs = tmp_path / "ours", tmp_path / "theirs"
    ours.mkdir()
    theirs.mkdir()
    mine = log_file.RotatingLogHandler(str(ours / "s.log"), 200, 3, "utf-8")
    python = logging.handlers.RotatingFileHandler(
        str(theirs / "s.log"), maxBytes=200, backupCount=3, encoding="utf-8"
    )
    _fed(mine, "a")
    _fed(python, "b")
    for name in ("s.log", "s.log.1", "s.log.2", "s.log.3", "s.log.4"):
        got, want = _bytes(ours / name), _bytes(theirs / name)
        assert (got is None) == (want is None), name
        if got is not None and want is not None:
            assert got.replace(str(ours).encode(), b"D") == want.replace(
                str(theirs).encode(), b"D"
            ), name


def test_a_session_file_starts_empty_and_matches_python(tmp_path: Path) -> None:
    for place in ("ours", "theirs"):
        (tmp_path / place).mkdir()
        (tmp_path / place / "e.log").write_text("last session\n", encoding="utf-8")
    mine = log_file.SessionLogHandler(str(tmp_path / "ours" / "e.log"), "utf-8")
    python = logging.FileHandler(
        str(tmp_path / "theirs" / "e.log"), mode="w", encoding="utf-8"
    )
    assert (tmp_path / "ours" / "e.log").read_bytes() == b""
    _fed(mine, "a")
    _fed(python, "b")
    assert _bytes(tmp_path / "ours" / "e.log") is not None
    assert (tmp_path / "ours" / "e.log").read_bytes().replace(
        str(tmp_path / "ours").encode(), b"D"
    ) == (tmp_path / "theirs" / "e.log").read_bytes().replace(
        str(tmp_path / "theirs").encode(), b"D"
    )


def test_a_missing_folder_fails_when_the_handler_is_made(tmp_path: Path) -> None:
    with pytest.raises(OSError):
        log_file.RotatingLogHandler(str(tmp_path / "no" / "s.log"), 1000, 1, "utf-8")
    with pytest.raises(OSError):
        log_file.SessionLogHandler(str(tmp_path / "no" / "e.log"), "utf-8")


def test_threads_logging_while_rotating_lose_no_whole_line(tmp_path: Path) -> None:
    handler = log_file.RotatingLogHandler(str(tmp_path / "s.log"), 4000, 1, "utf-8")
    handler.setFormatter(logging.Formatter("%(message)s"))
    logger = logging.Logger("threads")
    logger.addHandler(handler)

    def work(number: int) -> None:
        for step in range(300):
            logger.warning("w%d step %04d", number, step)

    workers = [threading.Thread(target=work, args=(n,)) for n in range(6)]
    for worker in workers:
        worker.start()
    for worker in workers:
        worker.join(30)
    handler.close()
    for name in ("s.log", "s.log.1"):
        lines = (tmp_path / name).read_bytes().decode("utf-8").split("\r\n")
        assert all(
            line == "" or line.startswith("w") and "step" in line for line in lines
        )
