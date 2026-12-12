# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""Device Mapping Editor (audit 2, group E): an open edit (its temporary folder, where
a chosen photo waits until Save, 07 S107) is known while it lasts and gone
after Save or Cancel."""

from __future__ import annotations

import sys
from collections.abc import Iterator
from pathlib import Path

sys.path.append(".")

import pytest
import qt_app  # pyright: ignore[reportMissingImports]  (test/)
from PySide6 import QtCore
from rust_device_map import (
    HardwareProfile,  # pyright: ignore[reportMissingImports]  (test/)
)

from gremlin.modules import store

_APPS: list[QtCore.QCoreApplication] = []


@pytest.fixture(scope="module", autouse=True)
def _app() -> Iterator[QtCore.QCoreApplication]:
    app = qt_app.app()
    _APPS.append(app)
    yield app


def test_an_open_edit_is_known_until_cancel(
    monkeypatch: pytest.MonkeyPatch, tmp_path: Path
) -> None:
    monkeypatch.setattr(store, "folder", lambda: tmp_path)
    hw = HardwareProfile()
    name = "Photo Stick"
    try:
        assert not hw.editActiveFor(name, "")
        hw.beginEditFor(name, "")
        assert hw.editActiveFor(name, "")
        assert hw.cancelEdit(name)
        assert not hw.editActiveFor(name, "")
        assert not hw.cancelEdit(name)  # nothing left to cancel
    finally:
        hw.deleteLater()
