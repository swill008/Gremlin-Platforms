# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""The Rust DeviceListModel sends a reset around its change, as the Python model
did: beginResetModel, the list is read and changed, endResetModel. A listener of
modelAboutToBeReset still sees the old list; one of modelReset sees the new."""

from __future__ import annotations

import uuid
from types import SimpleNamespace

import pytest
from PySide6 import QtCore

from gremlin import device_initialization
from gremlin.signal import signal
from gremlin.ui import device_models


def _devices(count: int) -> list[SimpleNamespace]:
    return [
        SimpleNamespace(
            device_guid=uuid.UUID(int=0xD0 + i),
            axis_count=1,
            button_count=1,
            hat_count=0,
            product_id=1,
            vendor_id=1,
            joystick_id=i,
            vjoy_id=-1,
        )
        for i in range(count)
    ]


def _watch(model: QtCore.QAbstractListModel) -> list[tuple[str, int]]:
    seen: list[tuple[str, int]] = []
    model.modelAboutToBeReset.connect(lambda: seen.append(("about", model.rowCount())))
    model.modelReset.connect(lambda: seen.append(("reset", model.rowCount())))
    return seen


def test_rows_read_in_the_reset_signals(
    monkeypatch: pytest.MonkeyPatch, qapp: QtCore.QCoreApplication
) -> None:
    lists = {"physical": _devices(2), "virtual": _devices(1)}
    monkeypatch.setattr(
        device_initialization, "physical_devices", lambda: lists["physical"]
    )
    monkeypatch.setattr(device_initialization, "vjoy_devices", lambda: lists["virtual"])
    model = device_models.new_list_model()
    try:
        model.setProperty("deviceType", "physical")
        assert model.rowCount() == 2
        seen = _watch(model)
        # A device change: the list is read again (2 rows become 3).
        lists["physical"] = _devices(3)
        signal.profileChanged.emit()
        assert seen == [("about", 2), ("reset", 3)]
        seen.clear()
        # A new device type: the old list is still there when the reset starts.
        model.setProperty("deviceType", "virtual")
        assert seen == [("about", 3), ("reset", 1)]
        seen.clear()
        # The same type: nothing is reset.
        model.setProperty("deviceType", "virtual")
        assert seen == []
    finally:
        model.deleteLater()  # the listeners stay connected


def test_a_deleted_model_is_not_used_again(
    monkeypatch: pytest.MonkeyPatch, qapp: QtCore.QCoreApplication
) -> None:
    """The model goes while a listener of its reset signals is still connected
    (and holds the model): Qt deletes it, the wrapper is invalidated, and a later
    call through the wrapper raises as a PySide object's does."""
    import shiboken6

    monkeypatch.setattr(device_initialization, "physical_devices", lambda: _devices(2))
    model = device_models.new_list_model()
    seen = _watch(model)
    model.setProperty("deviceType", "physical")
    assert seen == [("about", 0), ("reset", 2)] or seen[-1] == ("reset", 2)
    model.deleteLater()
    QtCore.QCoreApplication.sendPostedEvents(None, QtCore.QEvent.Type.DeferredDelete)
    assert not shiboken6.isValid(model)
    with pytest.raises(RuntimeError):
        model.rowCount()
