# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""Map to Logical Device's editor (UI side; registered by
gremlin.ui.action_models).

The editor model is Rust (`MapToLogicalDeviceModel` in the Rust UI module,
table-driven: native/crates/ui/src/action_editors/simple.rs); its fields are
read from and written to the action's data by gremlin.ui.rust_action_editors.
The control picker stays a Python QObject (it follows the program's Logical
Device notices): made with the editor and handed to QML by the model's
`controlPicker`."""

from __future__ import annotations

from typing import TYPE_CHECKING, Any, cast

import shiboken6
from PySide6 import QtCore

from action_plugins.map_to_logical_device import MapToLogicalDeviceData
from gremlin.logical_device import LogicalDevice
from gremlin.modules import output
from gremlin.signal import signal
from gremlin.types import InputType
from gremlin.ui import input_identifier, rust_action_editors

if TYPE_CHECKING:
    from gremlin.ui.rust_action_editors import _Record


def _qml_path(_rec: object) -> str:
    return (
        "file:///"
        + QtCore.QFile(
            "core_plugins:map_to_logical_device/MapToLogicalDeviceAction.qml"
        ).fileName()
    )


def _data(rec: _Record) -> MapToLogicalDeviceData:
    return cast(MapToLogicalDeviceData, rec.data)


def _address(obj: QtCore.QObject) -> int:
    return int(shiboken6.getCppPointer(obj)[0])


def _created(rec: _Record) -> None:
    """The picker is its own object: a list refresh is not an edit of the
    action (the editor reports every property notify as one). Opening an
    editor changes nothing on the Logical Device: no logicalDeviceModified
    here (each one rebuilt the Logical page, 05 RB21)."""
    assert rec.qobject is not None
    rec.extra["picker"] = ControlPicker(rec)


def _control_picker(rec: _Record) -> int:
    return _address(cast(QtCore.QObject, rec.extra["picker"]))


def _identifier(rec: _Record) -> int:
    """`logicalInputIdentifier`: a new identifier of the target (the editor
    owns it), as its address."""
    data = _data(rec)
    return _address(
        input_identifier.make(
            LogicalDevice().device_guid,
            data.logical_input_type,
            data.logical_input_id,
            parent=rec.qobject,
        )
    )


def _object(address: int) -> QtCore.QObject | None:
    if not address:
        return None
    return cast(QtCore.QObject, shiboken6.wrapInstance(address, QtCore.QObject))


def _identifier_fields(_rec: _Record, address: int) -> list:
    """What the identifier at `address` holds, for the editor's rule:
    [on the Logical Device with a type and a whole-number id, type text, id].
    Anything else (another device, no type) is `_set_identifier`'s."""
    guid, kind, ident = input_identifier.fields(_object(address))  # type: ignore[arg-type]
    if (
        guid == LogicalDevice().device_guid
        and isinstance(kind, InputType)
        and isinstance(ident, int)
        and not isinstance(ident, bool)
    ):
        return [True, InputType.to_string(kind), ident]
    return [False, None, None]


def _set_identifier(rec: _Record, address: int) -> bool:
    """`logicalInputIdentifier = identifier` as the Python model did it for an
    identifier the editor's rule does not take; whether the target changed."""
    data: Any = rec.data
    identifier = _object(address)
    if identifier is None:
        return False  # no identifier given: nothing to take
    current = input_identifier.make(
        LogicalDevice().device_guid,
        data.logical_input_type,
        data.logical_input_id,
        parent=rec.qobject,
    )
    if not input_identifier.same(current, identifier):
        _guid, kind, ident = input_identifier.fields(identifier)  # type: ignore[arg-type]
        data.logical_input_id = ident
        data.logical_input_type = kind
        return True
    return False


class ControlPicker(QtCore.QObject):
    """The editor's control list: the controls of the action's type, never
    the one it sits on as a new choice (06 S93). An action loaded with its
    own control as the target shows it selected and marked (S96). Follows
    controls added, removed or renamed."""

    changed = QtCore.Signal()

    SELF_MARK = " (this control: blocked by the loop guard)"

    def __init__(self, rec: _Record) -> None:
        super().__init__(rec.qobject)
        # The "picker" child the Rust editor's `picker.changed` effect reaches.
        self.setObjectName("picker")
        self._rec = rec
        # Choices follow the Logical Device's controls; the ⚠ follows the
        # output layer's can't-be-sent notice (D-05-CANT-SEND-LIVE).
        signal.logicalDeviceModified.connect(self.refresh)
        signal.cantSendChanged.connect(self.refresh)

    @QtCore.Slot()
    def refresh(self) -> None:
        self.changed.emit()

    def own_control(self) -> tuple[InputType, int] | None:
        """The Logical Device control this action sits on (None: another
        device's input)."""
        item = self._rec.binding.input_item_binding.input_item
        if item is None or item.device_id != LogicalDevice().device_guid:
            return None
        if item.input_type is None or not isinstance(item.input_id, int):
            return None
        return (item.input_type, item.input_id)

    def _choices(self) -> list[tuple[LogicalDevice.Input, str]]:
        """(control, row text): the own control only while it's the target."""
        own = self.own_control()
        data = _data(self._rec)
        kind = data.logical_input_type
        rows = []
        for entry in LogicalDevice().inputs_of_type([kind]):
            if (entry.type, entry.id) != own:
                rows.append((entry, entry.choice_label))
            elif entry.id == data.logical_input_id:
                rows.append((entry, entry.choice_label + self.SELF_MARK))
        return rows

    def _get_choices(self) -> list[str]:
        return [label for _, label in self._choices()]

    def _get_index(self) -> int:
        current = _data(self._rec).logical_input_id
        for index, (entry, _) in enumerate(self._choices()):
            if entry.id == current:
                return index
        return -1

    @QtCore.Slot(int)
    def pick(self, index: int) -> None:
        """The row chosen: the action drives that control."""
        choices = self._choices()
        if not 0 <= index < len(choices):
            return
        entry = choices[index][0]
        self.set_target(entry.type, entry.id)

    def set_target(self, input_type: InputType, input_id: int) -> None:
        """Drive that Logical Device control (as the picker's choice)."""
        qobject = self._rec.qobject
        assert qobject is not None
        qobject.setProperty(
            "logicalInputIdentifier",
            input_identifier.make(LogicalDevice().device_guid, input_type, input_id),
        )

    def _get_cant_send_text(self) -> str:
        """Why the action can't send ("" when it can): its control was
        deleted (D-05-CANT-SEND-ALL)."""
        return output.logical_cant_send_text(_data(self._rec)) or ""

    def _get_missing_label(self) -> str:
        data = _data(self._rec)
        return output.logical_control_label(
            data.logical_input_type, data.logical_input_id
        )

    choices = QtCore.Property(list, fget=_get_choices, notify=changed)
    index = QtCore.Property(int, fget=_get_index, notify=changed)
    cantSendText = QtCore.Property(str, fget=_get_cant_send_text, notify=changed)
    missingLabel = QtCore.Property(str, fget=_get_missing_label, notify=changed)


rust_action_editors.register_tag(
    "map-to-logical-device",
    {
        "qml_path": _qml_path,
        "init": _created,
        "controlPicker": _control_picker,
        "logicalInputIdentifier": _identifier,
        "identifierFields": _identifier_fields,
        "setIdentifier": _set_identifier,
    },
)

MapToLogicalDeviceModel = rust_action_editors.RustModel(
    "map-to-logical-device", "MapToLogicalDeviceModel"
)

model = MapToLogicalDeviceModel
