# -*- coding: utf-8; -*-

# FROZEN COPY of gremlin/ui/script.py as it was when the Scripts models moved to Rust
# (H20, scripts_model.rs). Reference for the golden file; nothing imports it.
# SPDX-License-Identifier: GPL-3.0-only

from __future__ import annotations

from pathlib import Path
from typing import cast

from PySide6 import QtCore

import gremlin.ui.type_aliases as ta
from gremlin import (
    keyboard,
    user_script,
)
from gremlin.error import GremlinError
from gremlin.logical_device import LogicalDevice
from gremlin.profile import ScriptManager
from gremlin.types import Event, InputType
from gremlin.ui.device import InputIdentifier
from gremlin.ui.util import to_local_path

QML_IMPORT_NAME = "Gremlin.Script"
QML_IMPORT_MAJOR_VERSION = 1


@ta.QmlElement
class AbstractVariableModel(QtCore.QObject):
    """Exposes a single variable to the QML UI."""

    validityChanged = QtCore.Signal()

    def __init__(
        self, variable: user_script.AbstractVariable, parent: ta.OQO = None
    ) -> None:
        super().__init__(parent)

        self._variable = variable

    @QtCore.Property(str, constant=True)
    def description(self) -> str:
        return self._variable.description

    @QtCore.Property(str, constant=True)
    def name(self) -> str:
        return self._variable.name

    @QtCore.Property(str, constant=True)
    def type(self) -> str:
        return self._variable.xml_tag

    @QtCore.Property(bool, constant=True)
    def isOptional(self) -> bool:
        return self._variable.is_optional

    @QtCore.Property(bool, notify=validityChanged)
    def isValid(self) -> bool:
        return self._variable.is_valid()

    def evaluate_validity(self) -> None:
        self.validityChanged.emit()


@ta.QmlElement
class BoolVariableModel(AbstractVariableModel):
    changed = QtCore.Signal()

    def __init__(
        self, variable: user_script.BoolVariable, parent: ta.OQO = None
    ) -> None:
        super().__init__(variable, parent)

    def _get_value(self) -> bool:
        return self._variable.value

    def _set_value(self, new_value: bool) -> None:
        if new_value != self._variable.value:
            self._variable.value = new_value
            self.changed.emit()
            self.evaluate_validity()

    value = QtCore.Property(bool, fget=_get_value, fset=_set_value, notify=changed)


@ta.QmlElement
class FloatVariableModel(AbstractVariableModel):
    changed = QtCore.Signal()

    def __init__(
        self, variable: user_script.FloatVariable, parent: ta.OQO = None
    ) -> None:
        super().__init__(variable, parent)

    def _get_value(self) -> float:
        return self._variable.value

    def _set_value(self, new_value: float) -> None:
        if new_value != self._variable.value:
            self._variable.value = new_value
            self.changed.emit()
            self.evaluate_validity()

    @QtCore.Property(float, constant=True)
    def maxValue(self) -> float:
        return self._variable.max_value

    @QtCore.Property(float, constant=True)
    def minValue(self) -> float:
        return self._variable.min_value

    value = QtCore.Property(float, fget=_get_value, fset=_set_value, notify=changed)


@ta.QmlElement
class IntegerVariableModel(AbstractVariableModel):
    changed = QtCore.Signal()

    def __init__(
        self, variable: user_script.IntegerVariable, parent: ta.OQO = None
    ) -> None:
        super().__init__(variable, parent)

    def _get_value(self) -> int:
        return self._variable.value

    def _set_value(self, new_value: int) -> None:
        if new_value != self._variable.value:
            self._variable.value = new_value
            self.changed.emit()
            self.evaluate_validity()

    @QtCore.Property(float, constant=True)
    def maxValue(self) -> float:
        return self._variable.max_value

    @QtCore.Property(float, constant=True)
    def minValue(self) -> float:
        return self._variable.min_value

    value = QtCore.Property(int, fget=_get_value, fset=_set_value, notify=changed)


@ta.QmlElement
class KeyboardVariableModel(AbstractVariableModel):
    changed = QtCore.Signal()

    def __init__(
        self, variable: user_script.KeyboardVariable, parent: ta.OQO = None
    ) -> None:
        super().__init__(variable, parent)

    @QtCore.Property(str, notify=changed)
    def label(self) -> str:
        return "Record" if self._variable.value is None else self._variable.value.name

    @QtCore.Slot(list)
    def updateKeyboard(self, data: list[Event]) -> None:
        """Receives the events corresponding to joystick events.

        We only expect to receive a single input item, thus only store
        the first element of the list.

        Args:
            data: list of joystick events
        """
        # Esc held: the listener sends no inputs; keep the current key.
        if not data:
            return
        self._variable.value = keyboard.key_from_code(*data[0].identifier)
        self.changed.emit()
        self.evaluate_validity()


def _resolve_logical(
    uid: str | None, input_type: InputType, input_id: int
) -> tuple[LogicalDevice.Input.Identifier | None, str | None]:
    """Shared Logical Device reference resolver (D-04-LD-FILE)."""
    try:
        from gremlin.logical_device import resolve_logical_reference
    except ImportError:
        from action_plugins.map_to_logical_device import resolve_logical_reference
    return resolve_logical_reference(uid, input_type, input_id)


def _store_logical_uid(target: object, uid: str | None) -> None:
    """Points a macro step / script variable at a control's permanent id."""
    try:
        setattr(target, "uid", uid)
    except AttributeError:
        pass  # data class without a stored uid


def _shown_logical(
    target: object, input_type: InputType, input_id: int | None
) -> tuple[InputType, int | None]:
    """Current type and number of the control the stored uid names; the saved
    ones when it is missing or unset."""
    uid = getattr(target, "uid", None)
    if uid and input_id is not None:
        ident, _ = _resolve_logical(uid, input_type, input_id)
        if ident is not None:
            return ident.type, ident.id
    return input_type, input_id


@ta.QmlElement
class LogicalDeviceModel(AbstractVariableModel):
    changed = QtCore.Signal()

    def __init__(
        self, variable: user_script.LogicalDeviceVariable, parent: ta.OQO = None
    ) -> None:
        super().__init__(variable, parent)

    @QtCore.Property(str, notify=changed)
    def label(self) -> str:
        return self._variable.value.label

    @QtCore.Property(list, constant=True)
    def validTypes(self) -> list[str]:
        return [InputType.to_string(v) for v in self._variable.valid_types]

    def _get_logical_input_identifier(self) -> InputIdentifier:
        variable = cast(user_script.LogicalDeviceVariable, self._variable)
        # Saved type+number, kept even when the control is missing.
        saved = cast(LogicalDevice.Input.Identifier, variable._identifier)
        input_type, input_id = _shown_logical(self._variable, saved.type, saved.id)
        return InputIdentifier(
            LogicalDevice.device_guid, input_type, input_id, parent=self
        )

    def _set_logical_input_identifier(self, identifier: InputIdentifier) -> None:
        if identifier.input_type not in self._variable.valid_types:
            return

        self._variable.value = LogicalDevice.Input.Identifier(
            identifier.input_type, identifier.input_id
        )
        # The variable points at the chosen control's permanent id (D-04-LD-FILE).
        _store_logical_uid(
            self._variable,
            LogicalDevice().uid_of(identifier.input_type, identifier.input_id),
        )
        self.changed.emit()

    logicalInputIdentifier = QtCore.Property(
        type=InputIdentifier,
        fget=_get_logical_input_identifier,
        fset=_set_logical_input_identifier,
        notify=changed,
    )


@ta.QmlElement
class OscInputVariableModel(AbstractVariableModel):
    """An OSC input variable: picked from OSC's inputs by address, stored
    by the input's permanent id (09 S163)."""

    changed = QtCore.Signal()

    def __init__(
        self, variable: user_script.OscInputVariable, parent: ta.OQO = None
    ) -> None:
        super().__init__(variable, parent)
        self._uids: list[str] = []

    @QtCore.Property(list, notify=changed)
    def options(self) -> list[str]:
        """The addresses to pick from; a missing input shows last."""
        variable = cast(user_script.OscInputVariable, self._variable)
        rows = variable.choices()
        self._uids = [row.uid for row in rows]
        labels = [row.label for row in rows]
        if variable.is_missing():
            self._uids.append(cast(str, variable.uid))
            labels.append("(missing OSC input)")
        return labels

    @QtCore.Property(int, notify=changed)
    def currentIndex(self) -> int:
        self.options  # noqa: B018 - refreshes the uid list
        uid = cast(user_script.OscInputVariable, self._variable).uid
        return self._uids.index(uid) if uid in self._uids else -1

    @QtCore.Slot(int)
    def select(self, index: int) -> None:
        if not 0 <= index < len(self._uids):
            return
        variable = cast(user_script.OscInputVariable, self._variable)
        if variable.uid == self._uids[index]:
            return
        variable.uid = self._uids[index]
        self.changed.emit()
        self.validityChanged.emit()


@ta.QmlElement
class ModeVariableModel(AbstractVariableModel):
    changed = QtCore.Signal()

    def __init__(
        self, variable: user_script.ModeVariable, parent: ta.OQO = None
    ) -> None:
        super().__init__(variable, parent)

    def _get_value(self) -> str:
        return self._variable.value

    def _set_value(self, new_value: str) -> None:
        if new_value != self._variable.value:
            self._variable.value = new_value
            self.changed.emit()
            self.evaluate_validity()

    value = QtCore.Property(str, fget=_get_value, fset=_set_value, notify=changed)


@ta.QmlElement
class SelectionVariableModel(AbstractVariableModel):
    changed = QtCore.Signal()

    def __init__(
        self, variable: user_script.SelectionVariable, parent: ta.OQO = None
    ) -> None:
        super().__init__(variable, parent)

    def _get_value(self) -> str:
        return self._variable.value

    def _set_value(self, new_value: str) -> None:
        if new_value != self._variable.value:
            self._variable.value = new_value
            self.changed.emit()
            self.evaluate_validity()

    @QtCore.Property(list, constant=True)
    def options(self) -> list:
        return self._variable.options

    value = QtCore.Property(str, fget=_get_value, fset=_set_value, notify=changed)


@ta.QmlElement
class StringVariableModel(AbstractVariableModel):
    changed = QtCore.Signal()

    def __init__(
        self, variable: user_script.StringVariable, parent: ta.OQO = None
    ) -> None:
        super().__init__(variable, parent)

    def _get_value(self) -> str:
        return self._variable.value

    def _set_value(self, new_value: str) -> None:
        if new_value != self._variable.value:
            self._variable.value = new_value
            self.changed.emit()
            self.evaluate_validity()

    value = QtCore.Property(str, fget=_get_value, fset=_set_value, notify=changed)


@ta.QmlElement
class PhysicalInputVariableModel(AbstractVariableModel):
    changed = QtCore.Signal()

    def __init__(
        self, variable: user_script.PhysicalInputVariable, parent: ta.OQO = None
    ) -> None:
        super().__init__(variable, parent)

    @QtCore.Property(str, notify=changed)
    def label(self) -> str:
        return InputIdentifier(*self._variable.value).label

    @QtCore.Property(list, constant=True)
    def validTypes(self) -> list[str]:
        return [InputType.to_string(v) for v in self._variable.valid_types]

    @QtCore.Slot(list)
    def updateJoystick(self, data: list[Event]) -> None:
        """Receives the events corresponding to joystick events.

        We only expect to receive a single input item, thus only store
        the first element of the list.

        Args:
            data: list of joystick events
        """
        # Esc held: the listener sends no inputs; keep the current input.
        if not data:
            return
        self._variable.value = (
            data[0].device_guid,
            data[0].event_type,
            data[0].identifier,
        )
        self.changed.emit()
        self.evaluate_validity()


@ta.QmlElement
class VirtualInputVariableModel(AbstractVariableModel):
    changed = QtCore.Signal()

    def __init__(
        self, variable: user_script.PhysicalInputVariable, parent: ta.OQO = None
    ) -> None:
        super().__init__(variable, parent)

    @QtCore.Property(str, notify=changed)
    def label(self) -> str:
        return "Bla 123"

    @QtCore.Property(list, constant=True)
    def validTypes(self) -> list[str]:
        return [InputType.to_string(v) for v in self._variable.valid_types]

    def _get_input_type(self) -> str:
        return InputType.to_string(self._variable._input_type)

    def _set_input_type(self, value: str) -> None:
        input_type = InputType.to_enum(value)
        if self._variable.input_type != input_type:
            self._variable._input_type = input_type
            self.changed.emit()
            self.evaluate_validity()

    def _get_input_id(self) -> int:
        return self._variable.input_id

    def _set_input_id(self, index: int) -> None:
        if self._variable.input_id != index:
            self._variable._input_id = index
            self.changed.emit()
            self.evaluate_validity()

    def _get_vjoy_id(self) -> int:
        return self._variable.vjoy_id

    def _set_vjoy_id(self, index: int) -> None:
        if self._variable.vjoy_id != index:
            self._variable._vjoy_id = index
            self.changed.emit()
            self.evaluate_validity()

    inputType = QtCore.Property(
        str, fget=_get_input_type, fset=_set_input_type, notify=changed
    )

    inputId = QtCore.Property(
        int, fget=_get_input_id, fset=_set_input_id, notify=changed
    )

    vjoyId = QtCore.Property(int, fget=_get_vjoy_id, fset=_set_vjoy_id, notify=changed)


@ta.QmlElement
class ScriptListModel(QtCore.QAbstractListModel):
    """List of all loaded scripts."""

    roles = {
        QtCore.Qt.ItemDataRole.UserRole + 1: QtCore.QByteArray("path".encode()),
        QtCore.Qt.ItemDataRole.UserRole + 2: QtCore.QByteArray("name".encode()),
        QtCore.Qt.ItemDataRole.UserRole + 3: QtCore.QByteArray("variables".encode()),
        QtCore.Qt.ItemDataRole.UserRole + 4: QtCore.QByteArray("loadError".encode()),
        QtCore.Qt.ItemDataRole.UserRole + 5: QtCore.QByteArray("starting".encode()),
    }

    data_class_lookup = {
        user_script.BoolVariable: BoolVariableModel,
        user_script.FloatVariable: FloatVariableModel,
        user_script.IntegerVariable: IntegerVariableModel,
        user_script.KeyboardVariable: KeyboardVariableModel,
        user_script.LogicalDeviceVariable: LogicalDeviceModel,
        user_script.OscInputVariable: OscInputVariableModel,
        user_script.ModeVariable: ModeVariableModel,
        user_script.SelectionVariable: SelectionVariableModel,
        user_script.StringVariable: StringVariableModel,
        user_script.PhysicalInputVariable: PhysicalInputVariableModel,
        user_script.VirtualInputVariable: VirtualInputVariableModel,
    }

    def __init__(self, script_manager: ScriptManager, parent: ta.OQO = None) -> None:
        super().__init__(parent)

        self._script_manager = script_manager
        # A script loaded or added starts without the program waiting for
        # it (D-04-Q13-NOWAIT): its row shows it starting, then its settings.
        user_script.start_notifier.started.connect(self._script_started)

    @QtCore.Slot()
    def _script_started(self) -> None:
        if self.rowCount() > 0:
            self.dataChanged.emit(
                self.createIndex(0, 0), self.createIndex(self.rowCount() - 1, 0)
            )

    @QtCore.Slot(str)
    def addScript(self, qml_url: str) -> None:
        self.layoutAboutToBeChanged.emit()
        self._script_manager.add_script(to_local_path(qml_url))
        self.layoutChanged.emit()

    @QtCore.Slot(str, str)
    def removeScript(self, path: str, name: str) -> None:
        index = self._script_manager.index_of(Path(path), name)
        self.beginRemoveRows(QtCore.QModelIndex(), index, index)
        self._script_manager.remove_script(Path(path), name)
        self.endRemoveRows()

    @QtCore.Slot(str, str, str)
    def renameScript(self, path: str, old_name: str, new_name: str) -> None:
        self._script_manager.rename_script(Path(path), old_name, new_name)
        # The list is sorted again, so every row may show another script;
        # the last row is rowCount - 1 (GL-159).
        if self.rowCount() > 0:
            self.dataChanged.emit(
                self.createIndex(0, 0), self.createIndex(self.rowCount() - 1, 0)
            )

    def rowCount(self, parent: ta.ModelIndex = QtCore.QModelIndex()) -> int:
        return len(self._script_manager.scripts)

    def data(
        self, index: ta.ModelIndex, role: int = QtCore.Qt.ItemDataRole.DisplayRole
    ) -> str | bool | list[AbstractVariableModel] | None:
        if role not in self.roles:
            raise GremlinError(f"Invalid role {role} in ScriptListModel")

        script = self._script_manager.scripts[index.row()]
        match cast(str, self.roles[role]):
            case "path":
                return str(script.path)
            case "name":
                return script.name
            case "variables":
                return [
                    ScriptListModel.data_class_lookup[type(var)](var, self)
                    for var in script.shown_variables.values()
                ]
            case "loadError":
                return script.shown_load_error
            case "starting":
                return script.starting
            case _:
                return None

    def roleNames(self) -> dict[int, QtCore.QByteArray]:
        return ScriptListModel.roles
