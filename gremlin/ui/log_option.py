# -*- coding: utf-8; -*-
# SPDX-License-Identifier: GPL-3.0-only

from __future__ import annotations

from PySide6 import QtCore

import gremlin.ui.type_aliases as ta
from gremlin.config import Configuration
from gremlin.history_restore import register_apply_now
from gremlin.log_level import (
    DEFAULT_LEVEL,
    LOG_GROUP,
    LOG_NAME,
    LOG_SECTION,
    apply_log_level,
    normalize_level,
)
from gremlin.ui.option import BaseMetaConfigOptionWidget, MetaConfigOption

QML_IMPORT_NAME = "Gremlin.Config"
QML_IMPORT_MAJOR_VERSION = 1


class _LevelNotifier(QtCore.QObject):
    """Tells every LogLevelModel (Options, Live Log Reader) of a change."""

    changed = QtCore.Signal()


_NOTIFIER: _LevelNotifier | None = None


def _notifier() -> _LevelNotifier:
    global _NOTIFIER
    if _NOTIFIER is None:
        _NOTIFIER = _LevelNotifier()
    return _NOTIFIER


@ta.QmlElement
class LogLevelModel(QtCore.QObject, BaseMetaConfigOptionWidget):
    levelChanged = QtCore.Signal()

    def __init__(self, parent: ta.OQO = None) -> None:
        QtCore.QObject.__init__(self, parent)
        BaseMetaConfigOptionWidget.__init__(self)
        self._config = Configuration()
        _notifier().changed.connect(self.levelChanged)

    def _get_level(self) -> str:
        if self._config.exists(LOG_SECTION, LOG_GROUP, LOG_NAME):
            return normalize_level(self._config.value(LOG_SECTION, LOG_GROUP, LOG_NAME))
        return DEFAULT_LEVEL

    def _set_level(self, value: str) -> None:
        level_name = apply_log_level(value)
        current = ""
        if self._config.exists(LOG_SECTION, LOG_GROUP, LOG_NAME):
            current = normalize_level(self._config.value(LOG_SECTION, LOG_GROUP, LOG_NAME))
        if level_name != current:
            self._config.set(LOG_SECTION, LOG_GROUP, LOG_NAME, level_name)
        _notifier().changed.emit()

    @QtCore.Slot(str)
    def setLevel(self, value: str) -> None:
        self._set_level(value)

    level = QtCore.Property(str, fget=_get_level, fset=_set_level, notify=levelChanged)

    def _qml_path(self) -> str:
        return "file:///" + QtCore.QFile("qml:OptionLogLevel.qml").fileName()


MetaConfigOption().register(
    LOG_SECTION,
    LOG_GROUP,
    "debug",
    "Write diagnostic logs to the logs folder (Options → Folders).",
    LogLevelModel,
)


def _put_back(value: object) -> bool:
    """History's Restore of the level applies it as Options does."""
    LogLevelModel().setLevel(str(value))
    return True


register_apply_now((LOG_SECTION, LOG_GROUP, LOG_NAME), _put_back)
