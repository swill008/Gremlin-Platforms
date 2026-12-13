# -*- coding: utf-8; -*-
# SPDX-License-Identifier: GPL-3.0-only

from __future__ import annotations

from PySide6 import QtCore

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
from gremlin.ui import rust_install
from gremlin.ui.option import BaseMetaConfigOptionWidget, MetaConfigOption


class _LevelNotifier(QtCore.QObject):
    """Tells every LogLevelModel (Options, Live Log Reader) of a change."""

    changed = QtCore.Signal()


_NOTIFIER: _LevelNotifier | None = None


def _notifier() -> _LevelNotifier:
    global _NOTIFIER
    if _NOTIFIER is None:
        _NOTIFIER = _LevelNotifier()
    return _NOTIFIER


def saved_level() -> str:
    cfg = Configuration()
    if cfg.exists(LOG_SECTION, LOG_GROUP, LOG_NAME):
        return normalize_level(cfg.value(LOG_SECTION, LOG_GROUP, LOG_NAME))
    return DEFAULT_LEVEL


def set_level(value: object) -> None:
    """Applies the level to the loggers and saves it, then tells the Rust
    LogLevelModels (native/crates/ui) through the notifier."""
    level_name = apply_log_level(value)
    cfg = Configuration()
    current = ""
    if cfg.exists(LOG_SECTION, LOG_GROUP, LOG_NAME):
        current = normalize_level(cfg.value(LOG_SECTION, LOG_GROUP, LOG_NAME))
    if level_name != current:
        cfg.set(LOG_SECTION, LOG_GROUP, LOG_NAME, level_name)
    _notifier().changed.emit()


class LogLevelModel(BaseMetaConfigOptionWidget):
    """The Options row's page; its model is the Rust LogLevelModel (Gremlin.Backend)."""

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
    set_level(str(value))
    return True


register_apply_now((LOG_SECTION, LOG_GROUP, LOG_NAME), _put_back)


# TEMP (TMP-6): removed at J3 (the switch); hybrid install calls
rust_install.install_option_models()  # the Rust models of the Options rows
_notifier().changed.connect(rust_install.options_changed)
