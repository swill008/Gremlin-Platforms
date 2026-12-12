# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""Python's side of the device models that moved to Rust (H25 part b):
`DeviceListModel` (native/crates/ui/src/device_list_model.rs, QML module
Gremlin.Backend). The Rust model reads the device lists and shown names
through the backend installed here and hears Python's three signals (the
device change event, a profile change, a device names change) through
`gremlin_ui.device_list_deliver`; `install()` does both, once, at start-up
(and the first time a test makes a model).
"""

from __future__ import annotations

import uuid
from typing import Any, cast

import shiboken6
from PySide6 import QtCore

from gremlin import device_initialization, event_handler, rust_ui
from gremlin.signal import signal

_device_lists_hooked = False

def _row(device: Any) -> tuple[str, int, int, int, int, int, int, int]:  # noqa: ANN401
    return (
        str(device.device_guid),
        device.axis_count,
        device.button_count,
        device.hat_count,
        device.product_id,
        device.vendor_id,
        device.joystick_id,
        device.vjoy_id,
    )


class _Backend:
    """What the Rust DeviceListModel asks of Python."""

    def devices(self, kind: str) -> list[tuple[str, int, int, int, int, int, int, int]]:
        # Looked up by name at each call: the lists are the owners' own.
        lists = {
            "input": device_initialization.input_devices,
            "physical": device_initialization.physical_devices,
            "virtual": device_initialization.vjoy_devices,
            "all": device_initialization.joystick_devices,
        }
        return [_row(d) for d in lists[kind]()]

    def information(self) -> list[tuple[tuple[Any, ...], str]]:
        return [
            (_row(device), note)
            for device, note in device_initialization.information_devices()
        ]

    def shown_name(self, guid: str) -> str:
        return device_initialization.shown_name(uuid.UUID(guid))


def install() -> None:
    """Hands the backend to the Rust module and connects Python's signals to
    its models (once)."""
    global _device_lists_hooked
    module = rust_ui.load()
    if _device_lists_hooked:
        return
    _device_lists_hooked = True
    module.set_device_list_backend(_Backend())
    event_handler.EventListener().device_change_event.connect(
        lambda: module.device_list_deliver(0)
    )
    signal.profileChanged.connect(lambda: module.device_list_deliver(1))
    signal.deviceNamesChanged.connect(lambda: module.device_list_deliver(2))


def new_list_model(parent: QtCore.QObject | None = None) -> QtCore.QAbstractListModel:
    """A new DeviceListModel (what QML's `DeviceListModel {}` makes) for Python
    code and tests; without a parent the Python reference owns it."""
    install()
    module = rust_ui.load()
    holder = QtCore.QObject() if parent is None else None
    owner = cast(QtCore.QObject, parent if parent is not None else holder)
    address = module.new_device_list_model(int(shiboken6.getCppPointer(owner)[0]))
    model = cast(
        QtCore.QAbstractListModel,
        shiboken6.wrapInstance(address, QtCore.QAbstractListModel),
    )
    if holder is not None:
        model._holder = holder  # type: ignore[attr-defined]
    return model
