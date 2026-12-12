# ruff: noqa: ANN401
# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""Input highlighting stays paused while Calibration is open (03 S114, 09 S33),
also across Run and Stop (hands-on 03 S114: Stop turned it back on)."""

from __future__ import annotations

import sys
from collections.abc import Iterator
from typing import Any

sys.path.append(".")

import pytest
import qt_app  # pyright: ignore[reportMissingImports]  (test/)
from PySide6 import QtCore

from gremlin import shared_state


@pytest.fixture(scope="module", autouse=True)
def _app() -> Iterator[QtCore.QCoreApplication]:
    yield qt_app.app()


def _Backend() -> Any:  # noqa: ANN401, N802
    """The real Backend's Run/Stop and highlight pause, without the
    program's start-up (drivers, profile, process monitor)."""
    from test.unit.backend_fakes import fake_backend

    return fake_backend()


@pytest.fixture
def be() -> Iterator[Any]:
    shared_state.set_suspend_input_highlighting(False)
    yield _Backend()
    shared_state.set_suspend_input_highlighting(False)


def test_stop_keeps_highlighting_paused_while_calibration_is_open(
    be: Any,
) -> None:
    be.pauseInputHighlighting("calibration")
    be.activate_gremlin(True)
    be.activate_gremlin(False)
    assert shared_state.suspend_input_highlighting() is True
    be.resumeInputHighlighting("calibration")
    assert shared_state.suspend_input_highlighting() is False


def test_closing_calibration_while_running_keeps_the_run_pause(
    be: Any,
) -> None:
    be.activate_gremlin(True)
    be.pauseInputHighlighting("calibration")
    be.resumeInputHighlighting("calibration")
    assert shared_state.suspend_input_highlighting() is True
    be.activate_gremlin(False)
    assert shared_state.suspend_input_highlighting() is False


def test_run_pauses_and_stop_resumes_with_no_window_open(be: Any) -> None:
    be.activate_gremlin(True)
    assert shared_state.suspend_input_highlighting() is True
    be.activate_gremlin(False)
    assert shared_state.suspend_input_highlighting() is False


def test_osc_add_and_calibration_each_hold_their_own_pause(be: Any) -> None:
    be.pauseInputHighlighting("calibration")
    be.pauseInputHighlighting("osc-add")
    be.resumeInputHighlighting("osc-add")
    assert shared_state.suspend_input_highlighting() is True
    be.resumeInputHighlighting("calibration")
    assert shared_state.suspend_input_highlighting() is False
