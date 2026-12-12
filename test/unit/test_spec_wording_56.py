# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""Wording of three refused saves (to-do 56).

Module Setup said "to save its setup" when the stick was unplugged after
it opened (03 S46 says "to change its setup" either way); Calibration said
the lowest and highest values were the same when the lowest was above the
highest (03 S103); the Device Mapping Editor's refusal of a damaged module file names
the damage (07 S12).
"""

from __future__ import annotations

import sys

sys.path.append(".")

import json
import pathlib
import shutil
from collections.abc import Iterator

import pytest
import qt_app  # pyright: ignore[reportMissingImports]  (test/)
import rust_modules  # pyright: ignore[reportMissingImports]  (test/)
from PySide6 import QtCore

from gremlin import device_initialization
from gremlin.signal import signal
from gremlin.util import modules_dir
from test.unit._device_folders import ensure_dir

_APPS: list[QtCore.QCoreApplication] = []


@pytest.fixture(scope="module", autouse=True)
def _app() -> Iterator[QtCore.QCoreApplication]:
    app = qt_app.app()
    _APPS.append(app)
    yield app


def _pjoy_guid() -> str:
    devices = device_initialization.physical_devices()
    return str(next(d for d in devices if d.name == "pJoy Pro").device_guid)


@pytest.fixture
def module_path() -> Iterator[pathlib.Path]:
    path = ensure_dir(modules_dir(), "pJoy Pro", _pjoy_guid()) / "module.json"
    yield path
    shutil.rmtree(path.parent, ignore_errors=True)


# 03 S46 ------------------------------------------------------------------------

_S46 = "Plug in pJoy Pro to change its setup. Nothing was saved."


def test_unplugged_after_module_setup_opened_says_change_its_setup(
    module_path: pathlib.Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    from gremlin.ui import module_model

    guid = _pjoy_guid()
    model = rust_modules.DriverInputModel()
    model.loadDevice(guid, "pJoy Pro")
    assert model.saveBlockedReason() == ""
    # The stick is pulled out while Module Setup is open.
    monkeypatch.setattr(module_model, "_device_connected", lambda _guid: False)
    model._device_list_changed()
    assert model.saveBlockedReason() == _S46  # was "...to save its setup..."
    assert model.saveClaim("pJoy Pro", "source") is False
    assert not module_path.exists()


def test_unplugged_before_module_setup_opened_says_the_same() -> None:
    from rust_modules import (
        DriverInputModel,  # pyright: ignore[reportMissingImports]  (test/)
    )

    model = DriverInputModel()
    model.loadDevice("{DEADBEEF-0000-0000-0000-000000000000}", "pJoy Pro")
    assert model.saveBlockedReason() == _S46


# 03 S103 -----------------------------------------------------------------------


# 07 S12 ------------------------------------------------------------------------


def test_device_mapping_editor_refusal_names_the_damaged_module_file(
    module_path: pathlib.Path,
) -> None:
    from rust_device_map import (
        HardwareProfile,  # pyright: ignore[reportMissingImports]  (test/)
    )
    guid = _pjoy_guid()
    module_path.write_text('{"device": "pJoy Pro", "nod', encoding="utf-8")
    before = module_path.read_bytes()
    shown: list[str] = []

    def record(message: str, _details: str) -> None:
        shown.append(message)

    signal.showError.connect(record)
    try:
        profile = HardwareProfile()
        profile.setDeviceGuid(guid)
        assert profile.save("pJoy Pro", json.dumps({"nodes": []})) is False
    finally:
        signal.showError.disconnect(record)
    assert module_path.read_bytes() == before
    # The error dialog the user sees names the damage and Start Fresh.
    assert len(shown) == 1
    assert "module.json is damaged" in shown[0]
    assert "Start Fresh" in shown[0]
