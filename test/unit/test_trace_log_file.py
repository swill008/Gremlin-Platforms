# -*- coding: utf-8; -*-
# SPDX-License-Identifier: GPL-3.0-only

"""Stage J1-F (trace.log): trace.log is written by the Rust owner
(core::log_file, through gremlin.log_file.RotatingLogHandler). The file holds
the same bytes the stdlib `RotatingFileHandler` wrote for the same lines,
through a size change, a rotation and "Clear Trace File" (the owner reopens on
the next line), and the rules hold with several threads tracing while the
file rotates and tracing is switched off and on."""

from __future__ import annotations

import logging
import logging.handlers
import pathlib
import re
import sys
import threading
from collections.abc import Iterator

import pytest

sys.path.append(".")

from gremlin import log_file, trace, util

LINES = [
    "10:00:00.001  -  EVENT  short",
    "10:00:00.002  Stick Button 1  RAW  caf\u00e9 \u65e5\u672c \U0001f600",
    "10:00:00.003  -  EVENT  " + "x" * 200,
    "10:00:00.004  -  EVENT  " + "y" * 90,
    "--- 2026-12-12 ---",
] * 8


@pytest.fixture(autouse=True)
def _fresh(tmp_path: pathlib.Path, monkeypatch: pytest.MonkeyPatch) -> Iterator[None]:
    monkeypatch.setattr(util, "logs_dir", lambda: tmp_path / "logs")
    trace._reset_for_tests()
    yield
    trace._reset_for_tests()


def _stdlib(path: pathlib.Path, limit: int) -> logging.handlers.RotatingFileHandler:
    handler = logging.handlers.RotatingFileHandler(
        str(path), maxBytes=limit, backupCount=trace.FILE_BACKUPS, encoding="utf-8"
    )
    handler.setFormatter(logging.Formatter("%(message)s"))
    return handler


def _stdlib_clear(handler: logging.handlers.RotatingFileHandler) -> None:
    """What `trace.clear_file` did to the stdlib handler before J1-F."""
    path = pathlib.Path(handler.baseFilename)
    handler.acquire()
    try:
        if handler.stream is not None:
            handler.stream.close()
            handler.stream = None  # type: ignore[assignment]
        with open(path, "w", encoding="utf-8"):
            pass
        path.with_name(path.name + ".1").unlink(missing_ok=True)
    finally:
        handler.release()


def _feed(handler: logging.Handler, name: str, lines: list[str]) -> None:
    logger = logging.Logger(name)
    logger.addHandler(handler)
    for text in lines:
        logger.info(text)


def _bytes(path: pathlib.Path) -> bytes | None:
    return path.read_bytes() if path.exists() else None


def test_trace_log_is_written_by_the_owner(tmp_path: pathlib.Path) -> None:
    trace._open_file()
    assert isinstance(trace._handler, log_file.RotatingLogHandler)
    assert trace._handler.maxBytes == trace.max_mb() * 1024 * 1024
    assert trace._handler.backupCount == trace.FILE_BACKUPS
    # Opened at once, as the stdlib handler opened it.
    assert (tmp_path / "logs" / "trace.log").exists()


def test_the_bytes_match_the_stdlib_handler_through_resize_rotation_and_clear(
    tmp_path: pathlib.Path,
) -> None:
    ours, theirs = tmp_path / "logs", tmp_path / "theirs"
    theirs.mkdir()
    trace._open_file()
    mine = trace._handler
    assert mine is not None
    python = _stdlib(theirs / "trace.log", trace.max_mb() * 1024 * 1024)
    assert python.maxBytes == mine.maxBytes
    both = (
        (mine, trace._logger),
        (python, logging.Logger("python-trace")),
    )
    for handler, logger in both:
        assert logger is not None
        if handler is python:
            logger.addHandler(handler)

    def feed(lines: list[str]) -> None:
        for _handler, logger in both:
            assert logger is not None
            for text in lines:
                logger.info(text)

    feed(LINES[:10])
    # Max size changed while tracing is on (set_max_mb): from the next line.
    for handler, _logger in both:
        handler.maxBytes = 600
    feed(LINES)  # rotates several times; one backup
    assert (ours / "trace.log.1").exists()
    _stdlib_clear(python)
    assert trace.clear_file() == ""  # empties, drops .1; the owner reopens
    feed(LINES[:12])
    for handler, _logger in both:
        handler.maxBytes = 0  # never rotates
    feed(LINES)
    for handler, _logger in both:
        handler.close()
    for name in ("trace.log", "trace.log.1", "trace.log.2"):
        assert _bytes(ours / name) == _bytes(theirs / name), name


def test_clear_while_tracing_reopens_at_the_top(tmp_path: pathlib.Path) -> None:
    trace.set_enabled(True)
    trace.event("before clear")
    assert trace.clear_file() == ""
    text = (tmp_path / "logs" / "trace.log").read_text(encoding="utf-8")
    assert "before clear" not in text and "Trace file cleared" in text
    trace.event("after clear")
    text = (tmp_path / "logs" / "trace.log").read_text(encoding="utf-8")
    assert text.splitlines()[0].endswith("Trace file cleared")
    assert text.splitlines()[-1].endswith("after clear")
    assert not (tmp_path / "logs" / "trace.log.1").exists()


_STAMPED = re.compile(r"^(\d\d:\d\d:\d\d\.\d{3}  |--- \d{4}-\d\d-\d\d ---$)")


def test_threads_tracing_lose_no_line(tmp_path: pathlib.Path) -> None:
    trace.set_enabled(True)
    assert trace._handler is not None
    trace._handler.maxBytes = 0
    workers = [
        threading.Thread(
            target=lambda n=n: [trace.event(f"w{n} step {i:04d}") for i in range(200)]
        )
        for n in range(6)
    ]
    for worker in workers:
        worker.start()
    for worker in workers:
        worker.join(30)
    trace.set_enabled(False)
    text = (tmp_path / "logs" / "trace.log").read_bytes().decode("utf-8")
    for n in range(6):
        for i in range(200):
            assert (
                text.count(f"  w{n} step {i:04d}\r\n")
                + text.count(f"  w{n} step {i:04d}\n")
                == 1
            )


def test_threads_tracing_while_rotating_toggling_and_clearing(
    tmp_path: pathlib.Path,
) -> None:
    trace.set_enabled(True)
    assert trace._handler is not None
    trace._handler.maxBytes = 3000
    errors: list[BaseException] = []
    stop = threading.Event()

    def work(number: int) -> None:
        try:
            for i in range(300):
                trace.event(f"w{number} step {i:04d}")
        except BaseException as error:  # noqa: BLE001
            errors.append(error)

    def churn() -> None:
        try:
            for round_ in range(40):
                if stop.is_set():
                    break
                trace.set_enabled(False)
                trace.set_enabled(True)
                if round_ % 8 == 0:
                    assert trace.clear_file() == ""
                if trace._handler is not None:
                    trace._handler.maxBytes = 2000 + 500 * (round_ % 3)
        except BaseException as error:  # noqa: BLE001
            errors.append(error)

    workers = [threading.Thread(target=work, args=(n,)) for n in range(6)]
    toggler = threading.Thread(target=churn)
    for thread in (*workers, toggler):
        thread.start()
    for thread in workers:
        thread.join(60)
    stop.set()
    toggler.join(60)
    assert not errors
    assert not any(t.is_alive() for t in (*workers, toggler))
    trace.set_enabled(False)
    for name in ("trace.log", "trace.log.1"):
        path = tmp_path / "logs" / name
        if not path.exists():
            continue
        for line in path.read_bytes().decode("utf-8").split("\r\n"):
            # Whole lines only: none torn by a rotation, a reopen or a clear.
            for part in line.split("\n"):
                assert part == "" or _STAMPED.match(part), part
    assert not (tmp_path / "logs" / "trace.log.2").exists()
