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

import dill
import gremlin.ui.type_aliases as ta
from gremlin import (
    clock,
    device_initialization,
    event_handler,
    shared_state,
)
from gremlin.config import Configuration
from gremlin.error import GremlinError
from gremlin.input_cache import DeviceDatabase
from gremlin.logical_device import LogicalDevice
from gremlin.modules import hardware
from gremlin.profile import InputItem
from gremlin.signal import signal
from gremlin.types import (
    Event,
    InputType,
    PropertyType,
    ScanCode,
)

QML_IMPORT_NAME = "Gremlin.Device"
QML_IMPORT_MAJOR_VERSION = 1


def _description_from_item(item: InputItem | None) -> str:
    """The input's own name (Rename on the input lists, 05 S77): the
    "description" role of every input list model (GL-258)."""
    if item is None:
        return ""
    return str(getattr(item, "action_name", "") or "")


@ta.QmlElement
class InputIdentifier(QtCore.QObject):
    """Stores the identifier of a single input item."""

    changed = QtCore.Signal()

    def __init__(
        self,
        device_guid: uuid.UUID | None = None,
        input_type: InputType | None = None,
        input_id: int | ScanCode | None = None,
        parent: ta.OQO = None,
    ) -> None:
        super().__init__(parent)

        self.device_guid = device_guid
        self.input_type = input_type
        self.input_id = input_id
        # The label carries the device's shown name (D-01-OWNER-NOTICES)
        # and Options > Input names (D-05-UPSTREAM-B2): both send this notice.
        signal.deviceNamesChanged.connect(self.changed)

    @QtCore.Property(str, notify=changed)
    def label(self) -> str:
        if self.isValid:
            from gremlin import osc_persist
            from gremlin.osc import OSC_DEVICE_UUID

            if self.device_guid == OSC_DEVICE_UUID:
                return osc_persist.osc_label(self.input_type, int(self.input_id))
            if self.device_guid == dill.UUID_LogicalDevice:
                dev_name = "Logical Device"
            elif self.device_guid == dill.UUID_Keyboard:
                dev_name = "Keyboard"
            else:
                # The one shown name (alias, twin name, vJoy number; GL-124).
                from gremlin.device_aliases import shown_name

                dev_name = shown_name(self.device_guid)
            # The one input naming (02 S10, D-05-UPSTREAM-B2).
            from gremlin import references

            control = references.input_label(
                self.input_type, self.input_id, self.device_guid
            )
            return f"{dev_name} - {control}"
        else:
            return "No input"

    @QtCore.Property(bool, notify=changed)
    def isValid(self) -> bool:
        return (
            self.device_guid is not None
            and self.input_type is not None
            and self.input_id is not None
        )

    @property
    def linear_index(self) -> int:
        """Returns the linear index of the input item.

        The linear index is computed based on the device information and
        the input type and id.

        Returns:
            The linear index of the input item
        """
        if not self.isValid:
            raise GremlinError("Cannot compute linear index of invalid input")

        from gremlin import osc_persist
        from gremlin.osc import OSC_DEVICE_UUID

        if self.device_guid == OSC_DEVICE_UUID:
            return osc_persist.osc_linear_index(self.input_id)

        device_info = hardware.device_info(self.device_guid)
        match self.input_type:
            case InputType.JoystickAxis:
                for i, axis in enumerate(device_info.axis_map):
                    if axis.axis_index == self.input_id:
                        return i
                raise GremlinError("Invalid axis id for device")
            case InputType.JoystickButton:
                return device_info.axis_count + (self.input_id - 1)
            case InputType.JoystickHat:
                return (
                    device_info.axis_count
                    + device_info.button_count
                    + (self.input_id - 1)
                )
            case _:
                raise GremlinError("Invalid input type for device")

    def __eq__(self, other: InputIdentifier) -> bool:
        return (
            self.device_guid == other.device_guid
            and self.input_type == other.input_type
            and self.input_id == other.input_id
        )


@ta.QmlElement
class DeviceListModel(QtCore.QAbstractListModel):
    """Model containing basic information about all connected devices."""

    selectedIndexChanged = QtCore.Signal()
    deviceTypeChanged = QtCore.Signal()

    roles = {
        QtCore.Qt.ItemDataRole.UserRole + 1: QtCore.QByteArray(b"name"),
        QtCore.Qt.ItemDataRole.UserRole + 2: QtCore.QByteArray(b"axes"),
        QtCore.Qt.ItemDataRole.UserRole + 3: QtCore.QByteArray(b"buttons"),
        QtCore.Qt.ItemDataRole.UserRole + 4: QtCore.QByteArray(b"hats"),
        QtCore.Qt.ItemDataRole.UserRole + 5: QtCore.QByteArray(b"pid"),
        QtCore.Qt.ItemDataRole.UserRole + 6: QtCore.QByteArray(b"vid"),
        QtCore.Qt.ItemDataRole.UserRole + 7: QtCore.QByteArray(b"guid"),
        QtCore.Qt.ItemDataRole.UserRole + 8: QtCore.QByteArray(b"joy_id"),
        QtCore.Qt.ItemDataRole.UserRole + 9: QtCore.QByteArray(b"vjoy_id"),
        QtCore.Qt.ItemDataRole.UserRole + 10: QtCore.QByteArray(b"note"),
    }

    def __init__(self, parent: ta.OQO = None) -> None:
        super().__init__(parent)

        self._selected_index = -1
        self._devices = device_initialization.input_devices()
        # Device Information only: why a device is listed but not used.
        self._notes: list[str] = []
        self._device_types = "all"
        self._reload_devices()

        event_handler.EventListener().device_change_event.connect(self.update_model)
        signal.profileChanged.connect(self.update_model)
        signal.deviceNamesChanged.connect(self._names_changed)

    @QtCore.Slot()
    def update_model(self) -> None:
        """Updates the model if the connected devices change."""
        self._reload_devices()

    @QtCore.Slot()
    def _names_changed(self) -> None:
        """A device's shown name changed: the rows' names are read again
        (D-01-OWNER-NOTICES); the list itself stays."""
        if self._devices:
            self.dataChanged.emit(
                self.index(0, 0),
                self.index(len(self._devices) - 1, 0),
                [QtCore.Qt.ItemDataRole.UserRole + 1],
            )

    def rowCount(self, parent: ta.ModelIndex = QtCore.QModelIndex()) -> int:
        return len(self._devices)

    def data(
        self, index: ta.ModelIndex, role: int = QtCore.Qt.ItemDataRole.DisplayRole
    ) -> str | int:
        if role not in self.roles:
            return "Unknown"

        device = self._devices[index.row()]
        match cast(str, self.roles[role]):
            case "name":
                return device_initialization.shown_name(device.device_guid)
            case "note":
                row = index.row()
                return self._notes[row] if row < len(self._notes) else ""
            case "axes":
                return device.axis_count
            case "buttons":
                return device.button_count
            case "hats":
                return device.hat_count
            case "pid":
                return f"{device.product_id:04X}"
            case "vid":
                return f"{device.vendor_id:04X}"
            case "guid":
                return str(device.device_guid)
            case "joy_id":
                return device.joystick_id
            case "vjoy_id":
                return device.vjoy_id
            case _:
                return "Unknown"

    def roleNames(self) -> dict[int, QtCore.QByteArray]:
        return self.roles

    def _reload_devices(self) -> None:
        self.beginResetModel()
        self._notes = []
        if self._device_types == "physical":
            self._devices = device_initialization.physical_devices()
        elif self._device_types == "virtual":
            self._devices = device_initialization.vjoy_devices()
        elif self._device_types == "input":
            self._devices = device_initialization.input_devices()
        elif self._device_types == "all":
            self._devices = device_initialization.joystick_devices()
        elif self._device_types == "information":
            rows = device_initialization.information_devices()
            self._devices = [dev for dev, _note in rows]
            self._notes = [note for _dev, note in rows]
        self.endResetModel()

    def _change_device_type(self, types: str) -> None:
        """Sets which device types are going to be used.

        Valid options are:
        - physical
        - virtual
        - input (physical + input vJoy devices)
        - all
        - information (every device Windows reports, with a note on the
          ones the program leaves out: Device Information)

        Args:
            types: the type of devices to list
        """
        if types == self._device_types:
            return
        self._device_types = types
        self._reload_devices()
        self.deviceTypeChanged.emit()

    @QtCore.Property(int, notify=selectedIndexChanged)
    def selectedIndex(self) -> int:
        return self._selected_index

    @selectedIndex.setter
    def selectedIndex(self, index: int) -> None:
        if 0 <= index < len(self._devices) and index != self._selected_index:
            self._selected_index = index

    def _get_device_type(self) -> str:
        return self._device_types

    # A getter too: QML drops a value set on a property it can't read.
    deviceType = QtCore.Property(
        str, fget=_get_device_type, fset=_change_device_type,
        notify=deviceTypeChanged,
    )


@ta.QmlElement
class Device(QtCore.QAbstractListModel):
    """Model providing access to information about a single device."""

    roles = {
        QtCore.Qt.ItemDataRole.UserRole + 1: QtCore.QByteArray(b"name"),
        QtCore.Qt.ItemDataRole.UserRole + 5: QtCore.QByteArray(b"description"),
    }

    deviceChanged = QtCore.Signal()

    def __init__(self, parent: ta.OQO = None) -> None:
        super().__init__(parent)

        self._device: dill.DeviceSummary | None = None
        self._device_mapping: dict[str, str] | None = None
        self._mode: str = "Default"
        # The device asked for, kept while it isn't connected.
        self._wanted = ""
        self._identifiers: dict[
            tuple[uuid.UUID, InputType, int], InputIdentifier
        ] = {}

        signal.profileChanged.connect(self._profile_changed_cb)
        signal.inputItemChanged.connect(self.refreshInput)
        event_handler.EventListener().device_change_event.connect(
            self._device_list_changed
        )

    @QtCore.Slot()
    def _device_list_changed(self) -> None:
        # Set while its stick was unplugged: read it now it is back.
        if self._device is None and self._wanted:
            self._set_guid(self._wanted)

    @QtCore.Slot(int)
    def refreshInput(self, index: int) -> None:
        """Refreshes the input at the given index.

        Args:
            index: linear index of the device's inputs to refresh
        """
        self.dataChanged.emit(self.createIndex(index, 0), self.createIndex(index, 0))

    @QtCore.Slot(str)
    def setMode(self, mode: str) -> None:
        self._mode = mode
        self.dataChanged.emit(
            self.createIndex(0, 0), self.createIndex(self.rowCount() - 1, 0)
        )

    def _get_guid(self) -> str:
        if self._device is None:
            return "Unknown"
        else:
            return str(self._device.device_guid)

    def _set_guid(self, guid: str) -> None:
        if self._device is not None and guid == str(self._device.device_guid):
            return

        self._wanted = guid
        self.beginResetModel()
        # QML binds "" while no device is selected or during teardown.
        try:
            self._device = hardware.device_info(guid)
            self._device_mapping = DeviceDatabase().get_mapping(self._device)
        except ValueError:
            self._device = None
            self._device_mapping = None
        self.endResetModel()
        self.deviceChanged.emit()

    @QtCore.Slot()
    def _profile_changed_cb(self) -> None:
        self.beginResetModel()
        self.endResetModel()
        self.deviceChanged.emit()

    def rowCount(self, parent: ta.MI = QtCore.QModelIndex()) -> int:
        if self._device is None:
            return 0

        return (
            self._device.axis_count + self._device.button_count + self._device.hat_count
        )

    def data(
        self, index: ta.ModelIndex, role: int = QtCore.Qt.ItemDataRole.DisplayRole
    ) -> str | int:
        if role not in self.roles:
            return "Unknown"

        input_info = self._convert_index(index.row())
        match cast(str, self.roles[role]):
            case "name":
                return self._name(input_info)
            case "description":
                input_item = self._get_input_item(input_info)
                return _description_from_item(input_item) if input_item else ""
            case _:
                return ""

    @QtCore.Slot(int, result=str)
    def kindAt(self, index: int) -> str:
        if self._device is None or index < 0:
            return ""
        kind = self._convert_index(index)[0]
        if kind == InputType.JoystickAxis:
            return "axis"
        if kind == InputType.JoystickHat:
            return "hat"
        return "button"

    @QtCore.Slot(int, result=int)
    def hwIdAt(self, index: int) -> int:
        if self._device is None or index < 0:
            return 0
        return int(self._convert_index(index)[1])

    @QtCore.Slot(int, result=InputIdentifier)
    def inputIdentifier(self, index: int) -> InputIdentifier:
        """Returns the InputIdentifier for input with the specified index.

        Args:
            index: the index of the input for which to generate the
                InpuIdentifier instance

        Returns:
            An InputIdentifier instance referring to the input item with
            the given index.
        """
        guid = self._device.device_guid.uuid
        input_type, input_id = self._convert_index(index)
        # One per input, kept for the model's life: the pane asks on every
        # open, and the backend holds the current one per device, so one
        # from an earlier device must stay valid after a switch.
        key = (guid, input_type, input_id)
        identifier = self._identifiers.get(key)
        if identifier is None:
            identifier = InputIdentifier(guid, input_type, input_id, parent=self)
            self._identifiers[key] = identifier
        return identifier

    def _name(self, identifier: tuple[InputType, int]) -> str:
        from gremlin import references

        return references.input_label(*identifier, mapping=self._device_mapping)

    def _convert_index(self, index: int) -> tuple[InputType, int]:
        assert self._device is not None

        axis_count = self._device.axis_count
        button_count = self._device.button_count

        if index < axis_count:
            return (InputType.JoystickAxis, self._device.axis_map[index].axis_index)
        elif index < axis_count + button_count:
            return (InputType.JoystickButton, index + 1 - axis_count)
        else:
            return (InputType.JoystickHat, index + 1 - axis_count - button_count)

    def _get_input_item(self, input_info: tuple[InputType, int]) -> InputItem:
        return shared_state.current_profile.get_input_item(
            self._device.device_guid.uuid, input_info[0], input_info[1], self._mode
        )

    def roleNames(self) -> dict[int, QtCore.QByteArray]:
        return self.roles

    guid = QtCore.Property(str, fget=_get_guid, fset=_set_guid, notify=deviceChanged)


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
        self._current_identifier = InputIdentifier(parent=self)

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

    def _get_current_identifier(self) -> InputIdentifier:
        return self._current_identifier

    def _set_current_identifier(self, identifier: InputIdentifier) -> None:
        if identifier != self._current_identifier:
            # Find the index that would correspond to the given identifier.
            for i, input in enumerate(self._logical.inputs_of_type(self._valid_types)):
                if (
                    input.type == identifier.input_type
                    and input.id == identifier.input_id
                ):
                    self._set_current_index(i)

    def _get_current_index(self) -> int:
        return self._current_index

    def _set_current_index(self, index: int) -> None:
        if index != self._current_index:
            input = self._logical.inputs_of_type(self._valid_types)[index]
            self._current_identifier = InputIdentifier(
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
        InputIdentifier,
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

# DriversModel (Tools › Drivers, the Home HidHide line; 06 S185, S186) is in
# Gremlin.Device: registered with the module, so every page that imports
# Gremlin.Device finds it. At the end: it imports this module's names.
import gremlin.ui.drivers_model  # noqa: E402, F401
