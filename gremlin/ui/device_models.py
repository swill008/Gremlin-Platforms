# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only
# TEMP (TMP-256): the Python facts and signal forwarding behind the Rust device
#   models: removed at J3.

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
from typing import TYPE_CHECKING, Any, cast

import shiboken6
from PySide6 import QtCore

from gremlin import device_initialization, event_handler, rust_ui
from gremlin.signal import signal
from gremlin.ui import rust_objects

if TYPE_CHECKING:
    from gremlin.logical_device import LogicalDevice
    from gremlin.types import InputType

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

    # What a Device (the inputs of one device) asks of Python.

    def __init__(self) -> None:
        self._infos: dict[str, Any] = {}
        self._mappings: dict[str, Any] = {}

    def clock_now(self) -> float:
        from gremlin import clock

        return clock.monotonic()

    def log_warning(self, text: str) -> None:
        import logging

        logging.getLogger("system").warning(text)

    def logical_label_count(self, types: list[str]) -> int:
        return len(self._logical().labels_of_type(self._types(types)))

    def logical_inputs(self, types: list[str]) -> list[tuple[str, int, str]]:
        from gremlin.types import InputType

        return [
            (i.choice_label, i.id, InputType.to_string(i.type))
            for i in self._logical().inputs_of_type(self._types(types))
        ]

    def logical_guid(self) -> str:
        return str(self._logical().device_guid)

    @staticmethod
    def _logical() -> LogicalDevice:
        from gremlin.logical_device import LogicalDevice

        return LogicalDevice()

    @staticmethod
    def _types(names: list[str]) -> list[InputType]:
        from gremlin.types import InputType

        return [InputType.to_enum(n) for n in names]

    def device_info(self, guid: str) -> tuple[int, int, int, list[int], str]:
        from gremlin.modules import hardware

        info = hardware.device_info(guid)
        self._infos[guid] = info
        return (
            info.axis_count,
            info.button_count,
            info.hat_count,
            [axis.axis_index for axis in info.axis_map],
            str(info.device_guid),
        )

    def load_mapping(self, guid: str) -> None:
        from gremlin.input_cache import DeviceDatabase

        self._mappings[guid] = DeviceDatabase().get_mapping(self._infos[guid])

    def mapped_input_label(self, input_type: str, input_id: int, guid: str) -> str:
        from gremlin import references
        from gremlin.types import InputType

        return references.input_label(
            InputType.to_enum(input_type), input_id, mapping=self._mappings.get(guid)
        )

    def input_description(
        self, guid: str, input_type: str, input_id: int, mode: str
    ) -> str | None:
        from gremlin import shared_state
        from gremlin.types import InputType
        from gremlin.ui.device import _description_from_item

        profile = cast(Any, shared_state.current_profile)
        item = profile.get_input_item(
            uuid.UUID(guid), InputType.to_enum(input_type), input_id, mode
        )
        return _description_from_item(item) if item else None


def _axis_event(event: Any) -> None:  # noqa: ANN401
    """A joystick event for the axis series (they only read axis ones)."""
    from gremlin.types import InputType

    if event.event_type != InputType.JoystickAxis:
        return
    rust_ui.load().registry_axis_event(
        str(event.device_guid),
        1,
        int(event.identifier),
        float(event.value),
        bool(getattr(event, "synthetic", False)),
    )


def install() -> None:
    """Hands the backend to the Rust module and connects Python's signals to
    its models (once)."""
    global _device_lists_hooked
    module = rust_ui.load()
    if _device_lists_hooked:
        return
    if not hasattr(event_handler.EventListener(), "device_change_event"):
        return  # a test's stand-in listener: hooked when a real one is there
    _device_lists_hooked = True
    module.set_device_list_backend(_Backend())
    event_handler.EventListener().device_change_event.connect(
        lambda: module.device_list_deliver(0)
    )
    signal.profileChanged.connect(lambda: module.device_list_deliver(1))
    signal.deviceNamesChanged.connect(lambda: module.device_list_deliver(2))
    event_handler.EventListener().device_change_event.connect(
        lambda: module.device_deliver(0, 0)
    )
    event_handler.EventListener().device_change_event.connect(
        lambda: module.registry_deliver(2, 1)
    )
    event_handler.EventListener().joystick_event.connect(_axis_event)
    signal.logicalDeviceModified.connect(lambda: module.registry_deliver(1, 0))
    signal.profileChanged.connect(lambda: module.device_deliver(1, 0))
    signal.inputItemChanged.connect(lambda index: module.device_deliver(2, index))


def new_list_model(parent: QtCore.QObject | None = None) -> QtCore.QAbstractListModel:
    """A new DeviceListModel (what QML's `DeviceListModel {}` makes) for Python
    code and tests; without a parent the Python reference owns it."""
    install()
    module = rust_ui.load()
    return rust_objects.wrap(
        module.new_device_list_model, parent, QtCore.QAbstractListModel
    )


def new_device(parent: QtCore.QObject | None = None) -> QtCore.QAbstractListModel:
    """A new Device (what QML's `Device {}` makes) for Python code and tests."""
    install()
    return rust_objects.wrap(
        rust_ui.load().new_device, parent, QtCore.QAbstractListModel
    )


def input_identifier(device: QtCore.QObject, index: int) -> QtCore.QObject | None:
    """`device.inputIdentifier(index)`: the identifier object of the input (one per
    input, kept by the Device); None when the call raised (it was reported)."""
    address = rust_ui.load().device_identifier_address(
        int(shiboken6.getCppPointer(device)[0]), index
    )
    return rust_objects.adopt(address)


def as_model(obj: QtCore.QObject) -> QtCore.QAbstractListModel:
    """A Rust list model QML made (a plain QObject wrapper), as a list model."""
    return rust_objects.adopt(
        int(shiboken6.getCppPointer(obj)[0]), QtCore.QAbstractListModel
    )


def new_logical_selector(
    parent: QtCore.QObject | None = None,
) -> QtCore.QAbstractListModel:
    """A new LogicalDeviceSelectorModel (what QML makes) for Python code and tests."""
    install()
    return rust_objects.wrap(
        rust_ui.load().new_logical_selector, parent, QtCore.QAbstractListModel
    )


def new_axis_series(parent: QtCore.QObject | None = None) -> QtCore.QObject:
    """A new DeviceAxisSeries (what QML makes) for Python code and tests."""
    install()
    return rust_objects.wrap(rust_ui.load().new_axis_series, parent)
