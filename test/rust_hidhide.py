# -*- coding: utf-8; -*-
# SPDX-License-Identifier: GPL-3.0-only

"""Test helper: the HidHide window's Rust model (HidHideModel, Gremlin.Backend,
native/crates/ui source hidhide_model.rs) made the way the QML window makes it,
over the program's real Python backend (gremlin.ui.rust_install._HidHideBackend).
That backend calls gremlin.hidhide_driver and gremlin.hidhide_setup by module
attribute, so a test fakes the driver and the saved setup by patching those
modules (never the real HidHide driver).

`HidHideModel()` reads as the old Python model: `.property(name)` reads a
property, any other name is a QML call (`.reload()`, `.setDeviceHidden(id, True)`),
`.delete()` frees the model (it leaves the device-change list)."""

from __future__ import annotations

import json
from typing import Any

import rust_models  # pyright: ignore[reportMissingImports]  (test/)


class HidHideModel:
    """A Rust HidHideModel made by QML, with the old model's calling style."""

    def __init__(self, backend: object | None = None) -> None:
        from gremlin.ui import rust_install

        rust_install.install_hidhide(backend)
        object.__setattr__(self, "_made", rust_models.Made("HidHideModel"))
        object.__setattr__(self, "m", self._made.m)
        rust_models.settle(20)

    def property(self, name: str) -> Any:  # noqa: ANN401
        return self._made.run(f"m.{name}")

    def delete(self) -> None:
        """The window closed: the model goes (QML frees it with the window)."""
        from PySide6 import QtCore

        self.m.deleteLater()
        self._made.root.deleteLater()
        QtCore.QCoreApplication.sendPostedEvents(
            None, QtCore.QEvent.Type.DeferredDelete.value
        )
        rust_models.settle(40)

    def __getattr__(self, name: str) -> Any:  # noqa: ANN401
        if name.startswith("_"):
            raise AttributeError(name)

        def call(*args: object) -> object:
            text = ", ".join(json.dumps(a) for a in args)
            out = self._made.run(f"m.{name}({text})")
            rust_models.settle(20)
            return out

        return call
