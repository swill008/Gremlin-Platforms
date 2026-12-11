# -*- coding: utf-8; -*-
# SPDX-License-Identifier: GPL-3.0-only

from __future__ import annotations

from PySide6 import QtCore

from gremlin.config import Configuration
from gremlin.types import PropertyType
from gremlin.ui.option import BaseMetaConfigOptionWidget, MetaConfigOption

SECTION = "ui"
GROUP = "general"
NAME = "disable-windows-scaling"
DESCRIPTION = (
    "Ignore Windows display scaling and use the UI scale slider instead. "
    "Takes effect on the next start."
)


def register() -> None:
    """The one definition of this setting (Options shows it with
    WindowsScaleModel). joystick_gremlin reads the same key from the file
    before Qt starts, without this module."""
    Configuration().register(
        SECTION, GROUP, NAME, PropertyType.Bool, False, DESCRIPTION, {}, True
    )


def saved_disabled() -> bool:
    cfg = Configuration()
    if not cfg.exists(SECTION, GROUP, NAME):
        return False
    raw = cfg.value(SECTION, GROUP, NAME)
    return str(raw).strip().lower() in ("1", "true", "yes")


def set_disabled(value: object) -> None:
    """Saves the choice. The Rust WindowsScaleModel (native/crates/ui) calls
    this through rust_install."""
    disabled = bool(value)
    cfg = Configuration()
    if disabled != saved_disabled() or not cfg.exists(SECTION, GROUP, NAME):
        cfg.set(SECTION, GROUP, NAME, disabled)


class WindowsScaleModel(BaseMetaConfigOptionWidget):
    """The Options row's page; its model is the Rust WindowsScaleModel
    (Gremlin.Backend)."""

    def _qml_path(self) -> str:
        return "file:///" + QtCore.QFile("qml:OptionWindowsScale.qml").fileName()


MetaConfigOption().register(SECTION, GROUP, NAME, DESCRIPTION, WindowsScaleModel)
