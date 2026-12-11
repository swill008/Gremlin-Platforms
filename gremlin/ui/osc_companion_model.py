# -*- coding: utf-8; -*-
# SPDX-License-Identifier: GPL-3.0-only

"""OscCompanionCheck: the QML object that runs the Companion setup check
(gremlin.osc_companion_check) for the Output tab of OSC's Module Setup."""

from __future__ import annotations

from PySide6 import QtCore

import gremlin.ui.type_aliases as ta
from gremlin import osc_companion_check

QML_IMPORT_NAME = "Gremlin.Device"
QML_IMPORT_MAJOR_VERSION = 1


@ta.QmlElement
class OscCompanionCheck(QtCore.QObject):
    """Runs check() for QML: run() fills lines."""

    linesChanged = QtCore.Signal()

    def __init__(self, parent: QtCore.QObject | None = None) -> None:
        super().__init__(parent)
        self._lines: list[osc_companion_check.Line] = []

    @QtCore.Property(list, notify=linesChanged)
    def lines(self) -> list[osc_companion_check.Line]:
        return self._lines

    @QtCore.Slot()
    def run(self) -> None:
        self._lines = osc_companion_check.check()
        osc_companion_check.trace_lines(self._lines)
        self.linesChanged.emit()
