# -*- coding: utf-8; -*-
# SPDX-License-Identifier: GPL-3.0-only

"""Rust log records in the UI module reach Python's logging (RUST-H1-LOG): same
logger name, level and text as a Python call from the same place."""

import logging
import time
from collections.abc import Iterator
from types import ModuleType

import pytest

from gremlin import rust_ui


@pytest.fixture(scope="module")
def ui() -> ModuleType:
    try:
        return rust_ui.load()
    except rust_ui.RustUiError as e:
        pytest.skip(str(e))


class _Keep(logging.Handler):
    def __init__(self) -> None:
        super().__init__(logging.DEBUG)
        self.rows: list[tuple[str, int, str]] = []

    def emit(self, record: logging.LogRecord) -> None:
        self.rows.append((record.name, record.levelno, record.getMessage()))


@pytest.fixture
def keep() -> Iterator[_Keep]:
    handler = _Keep()
    loggers = [logging.getLogger("system"), logging.getLogger("user")]
    old = [(lg, lg.level) for lg in loggers]
    for lg in loggers:
        lg.setLevel(logging.DEBUG)
        lg.addHandler(handler)
    yield handler
    for lg, level in old:
        lg.removeHandler(handler)
        lg.setLevel(level)


def _wait(keep: _Keep, count: int) -> list[tuple[str, int, str]]:
    end = time.monotonic() + 5
    while len(keep.rows) < count and time.monotonic() < end:
        time.sleep(0.01)
    return keep.rows


@pytest.mark.parametrize("level,number", [
    ("error", logging.ERROR), ("warn", logging.WARNING),
    ("info", logging.INFO), ("debug", logging.DEBUG),
    ("trace", logging.DEBUG)])
def test_levels_and_system_logger(
        ui: ModuleType, keep: _Keep, level: str, number: int) -> None:
    ui.emit_log("system", level, "text " + level, False)
    assert _wait(keep, 1) == [("system", number, "text " + level)]


def test_other_targets_go_to_system_and_user_to_user(
        ui: ModuleType, keep: _Keep) -> None:
    ui.emit_log("gremlin_ui::drivers_window", "warn", "a", False)
    ui.emit_log("user", "info", "b", False)
    assert _wait(keep, 2) == [("system", logging.WARNING, "a"),
                              ("user", logging.INFO, "b")]


def test_record_from_another_thread_while_gil_is_held_does_not_hang(
        ui: ModuleType, keep: _Keep) -> None:
    ui.emit_log("system", "warn", "from thread", True)
    assert _wait(keep, 1) == [("system", logging.WARNING, "from thread")]
