# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

from __future__ import annotations

import logging
import uuid
from typing import cast

from PySide6 import (
    QtCharts,
    QtCore,
)

import gremlin.ui.type_aliases as ta
from gremlin import (
    clock,
    event_handler,
)
from gremlin.config import Configuration
from gremlin.error import GremlinError
from gremlin.logical_device import LogicalDevice
from gremlin.modules import hardware
from gremlin.profile import InputItem
from gremlin.signal import signal
from gremlin.types import (
    Event,
    InputType,
    PropertyType,
)
from gremlin.ui import input_identifier as ident

QML_IMPORT_NAME = "Gremlin.Device"
QML_IMPORT_MAJOR_VERSION = 1


def _description_from_item(item: InputItem | None) -> str:
    """The input's own name (Rename on the input lists, 05 S77): the
    "description" role of every input list model (GL-258)."""
    if item is None:
        return ""
    return str(getattr(item, "action_name", "") or "")


@ta.QmlElement
class LogicalDeviceSelectorModel(QtCore.QAbstractListModel):
    inputsChanged = QtCore.Signal()
    selectionChanged = QtCore.Signal()

    roles = {
        QtCore.Qt.ItemDataRole.UserRole + 1: QtCore.QByteArray(b"label"),
        QtCore.Qt.ItemDataRole.UserRole + 2: QtCore.QByteArray(b"id"),
        QtCore.Qt.ItemDataRole.UserRole + 3: QtCore.QByteArray(b"type"),
    }

    def __init__(self, parent: ta.OQO = None) -> None:
        super().__init__(parent)

        self._logical = LogicalDevice()
        self._valid_types = []
        self._current_index = -1
        self._current_identifier = ident.make(parent=self)

        signal.logicalDeviceModified.connect(self._refresh_model)

    def rowCount(self, parent: ta.ModelIndex = QtCore.QModelIndex()) -> int:
        return len(self._logical.labels_of_type(self._valid_types))

    def data(
        self, index: ta.ModelIndex, role: int = QtCore.Qt.ItemDataRole.DisplayRole
    ) -> str | int | None:
        if role not in self.roleNames():
            raise GremlinError(f"Invalid role {role} in LogicalDeviceSelectorModel")

        input = self._logical.inputs_of_type(self._valid_types)[index.row()]
        match cast(str, self.roles[role]):
            case "label":
                return input.choice_label
            case "id":
                return input.id
            case "type":
                return InputType.to_string(input.type)
            case _:
                return None

    def roleNames(self) -> dict[int, QtCore.QByteArray]:
        return self.roles

    def _get_valid_types(self) -> list[str]:
        # QML drops a value set on a property it can't read (upstream 855eb31c).
        return [InputType.to_string(entry) for entry in self._valid_types]

    def _set_valid_types(self, valid_types: list[str]) -> None:
        type_list = sorted(
            [InputType.to_enum(entry) for entry in valid_types], key=lambda x: x.value
        )
        if type_list != self._valid_types:
            is_initialized = len(self._valid_types) > 0
            # The rows are the filtered inputs, so a new filter is a new list.
            self.beginResetModel()
            self._valid_types = type_list
            self.endResetModel()
            self.inputsChanged.emit()
            if is_initialized and self.rowCount() > 0:
                self._set_current_index(0)

    def _get_current_identifier(self) -> QtCore.QObject:
        return self._current_identifier

    def _set_current_identifier(self, identifier: QtCore.QObject) -> None:
        if not ident.same(identifier, self._current_identifier):
            _guid, wanted_type, wanted_id = ident.fields(identifier)
            # Find the index that would correspond to the given identifier.
            for i, input in enumerate(self._logical.inputs_of_type(self._valid_types)):
                if input.type == wanted_type and input.id == wanted_id:
                    self._set_current_index(i)

    def _get_current_index(self) -> int:
        return self._current_index

    def _set_current_index(self, index: int) -> None:
        if index != self._current_index:
            input = self._logical.inputs_of_type(self._valid_types)[index]
            self._current_identifier = ident.make(
                LogicalDevice().device_guid, input.type, input.id, parent=self
            )
            self._current_index = index
            self.selectionChanged.emit()

    @QtCore.Slot()
    def _refresh_model(self) -> None:
        # Reset the complete model as the number of entries can have changed.
        self.beginResetModel()
        self.endResetModel()

    validTypes = QtCore.Property(
        list, fget=_get_valid_types, fset=_set_valid_types, notify=inputsChanged
    )

    currentIdentifier = QtCore.Property(
        QtCore.QObject,
        fget=_get_current_identifier,
        fset=_set_current_identifier,
        notify=selectionChanged,
    )

    currentIndex = QtCore.Property(
        int, fget=_get_current_index, fset=_set_current_index, notify=selectionChanged
    )


@ta.QmlElement
class DeviceAxisSeries(QtCore.QObject):
    windowSizeChanged = QtCore.Signal()
    deviceChanged = QtCore.Signal()
    axisCountChanged = QtCore.Signal()

    def __init__(self, parent: ta.OQO = None) -> None:
        super().__init__(parent)

        el = event_handler.EventListener()
        el.joystick_event.connect(self._event_callback)
        el.device_change_event.connect(self._device_list_changed)

        self._device = None
        self._device_uuid = None
        self._state = []
        self._identifier_map = {}
        self._window_size = 20
        # The device asked for, kept while it isn't connected.
        self._wanted = ""

    @QtCore.Slot()
    def _device_list_changed(self) -> None:
        # Set while its stick was unplugged: read it now it is back.
        if self._device is None and self._wanted:
            self._set_guid(self._wanted)

    def _get_guid(self) -> str:
        return str(self._device.device_guid) if self._device is not None else ""

    def _set_guid(self, guid: str) -> None:
        if self._device is not None and guid == str(self._device.device_guid):
            return

        self._wanted = guid
        self._state = []
        self._identifier_map = {}
        try:
            self._device = hardware.device_info(guid)
            self._device_uuid = uuid.UUID(guid)
        except ValueError:
            self._device = None
            self._device_uuid = None
            self.deviceChanged.emit()
            return

        for i in range(self._device.axis_count):
            self._identifier_map[self._device.axis_map[i].axis_index] = i
            self._state.append(
                {"identifier": self._device.axis_map[i].axis_index, "timeSeries": []}
            )
        self.deviceChanged.emit()

    def _get_window_size(self) -> int:
        return self._window_size

    def _set_window_size(self, value: int) -> None:
        if value != self._window_size:
            self._window_size = value
            self.windowSizeChanged.emit()

    @QtCore.Slot(Event)
    def _event_callback(self, event: Event) -> None:
        # Hardware only: program-made events (refresh axes) are no movement
        # of the stick (GL-244).
        if getattr(event, "synthetic", False):
            return
        if event.device_guid != self._device_uuid:
            return

        if event.event_type == InputType.JoystickAxis:
            index = self._identifier_map.get(event.identifier)
            if index is None:
                return
            self._state[index]["timeSeries"].append((clock.monotonic(), event.value))

    @QtCore.Property(int, notify=axisCountChanged)
    def axisCount(self) -> int:
        return self._device.axis_count

    @QtCore.Slot(QtCharts.QLineSeries, int)
    def updateSeries(self, series: QtCharts.QLineSeries, identifier: int) -> None:
        data = self._state[identifier]["timeSeries"]

        if len(data) < 2:
            series.replace(
                [
                    QtCore.QPointF(0.0, 0.0),
                    QtCore.QPointF(self._window_size, 0.0),
                ]
            )
            return

        now = clock.monotonic()
        try:
            while now - data[0][0] > self._window_size:
                data.pop(0)
        except IndexError as e:
            logging.getLogger("system").warning(f"Unexpected exception: {e}")
            return

        time_series = []
        for p0, p1 in zip(data[:-1], data[1:]):
            time_series.append(QtCore.QPointF(p0[0] - now, p0[1]))
            time_series.append(QtCore.QPointF(p1[0] - now, p0[1]))

        time_series.append(QtCore.QPointF(data[-1][0] - now, data[-1][1]))
        time_series.append(QtCore.QPointF(0, data[-1][1]))
        series.replace(time_series)

    @QtCore.Slot(int, result=int)
    def axisIdentifier(self, index: int) -> int:
        return self._state[index]["identifier"]

    guid = QtCore.Property(str, fget=_get_guid, fset=_set_guid, notify=deviceChanged)

    windowSize = QtCore.Property(
        int, fset=_set_window_size, fget=_get_window_size, notify=windowSizeChanged
    )


Configuration().register(
    "ui",
    "general",
    "display-mode",
    PropertyType.Selection,
    "Numerical and Label",
    "Defines how input name is displayed.",
    {"valid_options": ["Numerical", "Numerical and Label", "Label"]},
    True,
)
