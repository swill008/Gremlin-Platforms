# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""Calibration has Undo and Redo for each axis's changes.

A typed value, Reset, and starting Calibrate Center or Calibrate Range are
steps; changes to the same value close together (a spin box held down) are
one; Undo puts the axis back (and stops a capture on it); another device,
or going back to the saved values, starts with no steps. The rules are in
native/crates/ui/src/calibration.rs (with its own tests); this runs the
Rust AxisCalibration on a real module file and stand-in hardware.
"""

from __future__ import annotations

import sys

sys.path.append(".")

import shutil
from collections.abc import Iterator

import pytest
from PySide6 import QtCore

from gremlin import device_initialization
from test.unit._device_folders import put_module

_APPS: list[QtCore.QCoreApplication] = []


@pytest.fixture(scope="module", autouse=True)
def _app() -> Iterator[QtCore.QCoreApplication]:
    import rust_models  # pyright: ignore[reportMissingImports]  (test/)

    app = rust_models.app()
    _APPS.append(app)
    yield app


@pytest.fixture
def model() -> Iterator[object]:
    import rust_calibration  # pyright: ignore[reportMissingImports]  (test/)

    from gremlin.util import modules_dir

    devices = device_initialization.physical_devices()
    stick = next(d for d in devices if d.name == "pJoy Pro")
    path = put_module(
        modules_dir(),
        "pJoy Pro",
        {
            "device": "pJoy Pro",
            "direction": "source",
            "boundGuidLocal": str(stick.device_guid),
            "claim": {"buttons": [], "axes": [1, 2], "hats": [], "keys": []},
        },
    )
    sticks = rust_calibration.Sticks()
    slug = next(s for s in sticks.slugs() if "pjoy" in s.lower())
    made = rust_calibration.Axes(slug)
    assert made.rows() > 0
    yield made
    shutil.rmtree(path.parent, ignore_errors=True)


def test_undo_that_stops_a_capture_says_so(model: object) -> None:
    from PySide6 import QtTest

    # PySide6 cannot connect a slot to an int32 signal, so it is counted.
    spy = QtTest.QSignalSpy(
        model.m, QtCore.SIGNAL("captureStopped(::std::int32_t)")  # type: ignore[attr-defined]
    )
    model.call("calibrateExtrema(0, true)")  # type: ignore[attr-defined]
    model.call("undo()")  # type: ignore[attr-defined]
    assert spy.count() == 1
    assert spy.at(0) == [0]


def test_a_typed_value_undoes_and_redoes(model: object) -> None:
    start = model.limits(0)  # type: ignore[attr-defined]
    model.set(0, "high", 30000)  # type: ignore[attr-defined]
    assert model.prop("canUndo")  # type: ignore[attr-defined]
    model.call("undo()")  # type: ignore[attr-defined]
    assert model.limits(0) == start  # type: ignore[attr-defined]
    assert model.prop("canRedo")  # type: ignore[attr-defined]
    model.call("redo()")  # type: ignore[attr-defined]
    assert model.get(0, "high") == 30000  # type: ignore[attr-defined]


def test_a_held_spin_box_is_one_step(model: object) -> None:
    start = model.limits(0)  # type: ignore[attr-defined]
    for value in (32000, 31000, 30000):
        model.set(0, "high", value)  # type: ignore[attr-defined]
    model.call("undo()")  # type: ignore[attr-defined]
    assert model.limits(0) == start  # type: ignore[attr-defined]
    assert not model.prop("canUndo")  # type: ignore[attr-defined]


def test_reset_and_a_capture_are_steps(model: object) -> None:
    model.set(0, "low", -20000)  # type: ignore[attr-defined]
    before_reset = model.limits(0)  # type: ignore[attr-defined]
    model.call("reset(0)")  # type: ignore[attr-defined]
    model.call("calibrateExtrema(0, true)")  # type: ignore[attr-defined]
    model.call("undo()")  # the capture
    model.call("undo()")  # the reset
    assert model.limits(0) == before_reset  # type: ignore[attr-defined]


def test_going_back_to_saved_drops_the_steps(model: object) -> None:
    model.set(0, "high", 30000)  # type: ignore[attr-defined]
    model.call("discard()")  # type: ignore[attr-defined]
    assert not model.prop("canUndo") and not model.prop("canRedo")  # type: ignore[attr-defined]
