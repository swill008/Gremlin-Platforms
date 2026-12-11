# -*- coding: utf-8; -*-
# SPDX-License-Identifier: GPL-3.0-only
# QML side of the edit lock (EditLock). The action summaries, filters and the
# editing_locked() rule it reports are in gremlin/binding_summary.py.

from __future__ import annotations

import sys

from PySide6 import QtCore

import gremlin.ui.type_aliases as ta
from gremlin.binding_summary import editing_locked

QML_IMPORT_NAME = "Gremlin.Device"
QML_IMPORT_MAJOR_VERSION = 1


@ta.QmlElement
class EditLock(QtCore.QObject):
    """QML side of editing_locked(): locked is true while the profile runs.

    Output pages (vJoy, Xbox) are not locked (06 S13); they don't use it.
    """

    lockedChanged = QtCore.Signal()

    def __init__(self, parent: ta.OQO = None) -> None:
        super().__init__(parent)
        # Run and Stop are announced by the backend (activityChanged).
        backend = sys.modules.get("gremlin.ui.backend")
        owner = getattr(getattr(backend, "Backend", None), "instance", None)
        if owner is not None:
            owner.activityChanged.connect(self.lockedChanged)

    @QtCore.Slot()
    def refresh(self) -> None:
        self.lockedChanged.emit()

    @QtCore.Property(bool, notify=lockedChanged)
    def locked(self) -> bool:
        return editing_locked()
