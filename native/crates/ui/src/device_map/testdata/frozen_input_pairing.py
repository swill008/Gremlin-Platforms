# -*- coding: utf-8; -*-
# SPDX-License-Identifier: GPL-3.0-only

# Frozen copy of gremlin/ui/input_pairing.py as it was when it moved to Rust
# (native/crates/ui/src/mapped_model.rs); gen_chips.py runs it for the golden file.

from __future__ import annotations

from PySide6 import QtCore

import gremlin.ui.type_aliases as ta
from gremlin.pairing import _mapped_rows, watch_bindings
from gremlin.signal import signal
from gremlin.types import InputType

QML_IMPORT_NAME = "Gremlin.Device"
QML_IMPORT_MAJOR_VERSION = 1


class _MappedModel(QtCore.QAbstractListModel):
    roles = {
        QtCore.Qt.ItemDataRole.UserRole + 1: QtCore.QByteArray(b"identifier"),
        QtCore.Qt.ItemDataRole.UserRole + 2: QtCore.QByteArray(b"label"),
        QtCore.Qt.ItemDataRole.UserRole + 3: QtCore.QByteArray(b"vjoyId"),
        QtCore.Qt.ItemDataRole.UserRole + 4: QtCore.QByteArray(b"vjoyInput"),
        QtCore.Qt.ItemDataRole.UserRole + 5: QtCore.QByteArray(b"vjoyLabel"),
        QtCore.Qt.ItemDataRole.UserRole + 6: QtCore.QByteArray(b"vjoyGuid"),
    }

    guidChanged = QtCore.Signal()
    stampChanged = QtCore.Signal()

    def __init__(self, input_type: InputType, parent: ta.OQO = None) -> None:
        super().__init__(parent)
        self._input_type = input_type
        self._guid = ""
        self._rows: list[dict] = []
        self._stamp = 0
        watch_bindings()
        signal.bindingsChanged.connect(self._reload)

    @QtCore.Slot()
    def _reload(self) -> None:
        self.beginResetModel()
        self._rows = _mapped_rows(self._guid, self._input_type) if self._guid else []
        self.endResetModel()
        self._stamp += 1
        self.stampChanged.emit()

    def _get_guid(self) -> str:
        return self._guid

    def _set_guid(self, guid: str) -> None:
        text = str(guid or "")
        if text == self._guid:
            return
        self._guid = text
        self._reload()
        self.guidChanged.emit()

    def rowCount(self, parent: ta.ModelIndex = QtCore.QModelIndex()) -> int:
        return len(self._rows)

    def data(
        self, index: ta.ModelIndex, role: int = QtCore.Qt.ItemDataRole.DisplayRole
    ) -> object:
        if not index.isValid() or not (0 <= index.row() < len(self._rows)):
            return None
        row = self._rows[index.row()]
        key = bytes(self.roles.get(role, b"")).decode()
        return row.get(key)

    def roleNames(self) -> dict[int, QtCore.QByteArray]:
        return self.roles

    guid = QtCore.Property(str, fget=_get_guid, fset=_set_guid, notify=guidChanged)

    def _get_stamp(self) -> int:
        return self._stamp

    # Goes up each time the rows are read again (a new device, or what
    # drives what changed), so QML can redraw labels taken from the rows.
    stamp = QtCore.Property(int, fget=_get_stamp, notify=stampChanged)

    @QtCore.Slot(int, result=str)
    def destLabel(self, identifier: int) -> str:
        try:
            ident = int(identifier)
        except Exception:
            return ""
        for row in self._rows:
            if int(row.get("identifier", -1)) == ident:
                return str(row.get("vjoyLabel") or "")
        return ""


@ta.QmlElement
class MappedAxisModel(_MappedModel):
    def __init__(self, parent: ta.OQO = None) -> None:
        super().__init__(InputType.JoystickAxis, parent)


@ta.QmlElement
class MappedButtonModel(_MappedModel):
    def __init__(self, parent: ta.OQO = None) -> None:
        super().__init__(InputType.JoystickButton, parent)


@ta.QmlElement
class MappedHatModel(_MappedModel):
    def __init__(self, parent: ta.OQO = None) -> None:
        super().__init__(InputType.JoystickHat, parent)

