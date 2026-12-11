# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""InputTesterLink: the QML object behind Tools › Input Tester… (the logic
is gremlin.input_tester_link). _Watcher turns its result hooks into the
resultChanged signal."""

from __future__ import annotations

from PySide6 import QtCore

import gremlin.ui.type_aliases as ta
from gremlin import input_tester_link

QML_IMPORT_NAME = "Gremlin.UI"
QML_IMPORT_MAJOR_VERSION = 1


class _Watcher(QtCore.QObject):
    """resultChanged: result.json changed while a launched tester runs (and
    once after launch when a result is already there)."""

    resultChanged = QtCore.Signal()  # noqa: N815 - Qt name


_watcher: _Watcher | None = None


def watcher() -> _Watcher:
    global _watcher
    if _watcher is None:
        _watcher = _Watcher()
        app = QtCore.QCoreApplication.instance()
        if app is not None and _watcher.thread() is not app.thread():
            _watcher.moveToThread(app.thread())
        input_tester_link.on_result_changed(_watcher.resultChanged.emit)
    return _watcher


@ta.QmlElement
class InputTesterLink(QtCore.QObject):
    """Tools › Input Tester… (main_commands.js)."""

    resultChanged = QtCore.Signal()  # noqa: N815 - Qt name

    def __init__(self, parent: ta.OQO = None) -> None:
        super().__init__(parent)
        watcher().resultChanged.connect(self.resultChanged)

    @QtCore.Slot(result=str)
    def launch(self) -> str:
        return input_tester_link.launch()

    @QtCore.Property(bool, notify=resultChanged)
    def built(self) -> bool:
        return input_tester_link.tester_path() is not None
