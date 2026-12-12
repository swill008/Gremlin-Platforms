# -*- coding: utf-8; -*-
# SPDX-License-Identifier: GPL-3.0-only

"""Test helper: the Screen Saver Mode window's Rust model
(ScreenSaverModeModel, Gremlin.Backend, native/crates/ui source
screen_saver_model.rs) made the way the QML window makes it, over the
program's real Python backend (gremlin.ui.rust_install._ScreenSaverBackend).
That backend calls gremlin.ui.screen_saver_mode_model by module attribute,
so a test fakes the core, the disabler and the scans by patching there (or
the modules it imports), as before.

`ScreenSaverModeModel()` reads as the old Python model: `.property(name)`
reads a property, any other name is a QML call (`.setEnabled(True)`,
`.isIgnored("x")`), a `...Changed` name is the model's signal. The old
private names the tests drove map to the model's test calls:
`_expire_in_use()`, `_in_use_timer.isActive()`, `_on_config()` and
`_reading_inputs`. The core's press and activity listeners,
configChanged and device_change_event reach the model at once, as they
reached the Python model (one that comes in the middle of a step of the
model is taken at the end of that step, before its signals)."""

from __future__ import annotations

import builtins
import json
from typing import Any

import rust_models  # pyright: ignore[reportMissingImports]  (test/)


class _Timer:
    def __init__(self, owner: ScreenSaverModeModel) -> None:
        self._owner = owner

    def isActive(self) -> bool:  # noqa: N802 - QTimer's name
        rust_models.settle(20)
        return bool(self._owner._call("_inUseTimerActive"))

    def interval(self) -> int:
        rust_models.settle(20)
        return int(self._owner._call("_inUseTimerInterval"))  # type: ignore[arg-type]


class ScreenSaverModeModel:
    """A Rust ScreenSaverModeModel made by QML, with the old model's calling
    style."""

    def __init__(self, backend: object | None = None) -> None:
        from gremlin.ui import rust_install

        rust_install.install_screen_saver(backend)
        object.__setattr__(self, "_made", rust_models.Made("ScreenSaverModeModel"))
        object.__setattr__(self, "m", self._made.m)
        rust_models.settle(20)

    def property(self, name: str) -> Any:  # noqa: ANN401
        return _plain(self._made.run(f"m.{name}"))

    def _call(self, name: str, *args: object) -> object:
        text = ", ".join(json.dumps(a) for a in args)
        # No event loop run here: a program thread's result arrives when the
        # test runs the loop, as with the Python model.
        return _plain(self._made.run(f"m.{name}({text})"))

    def _expire_in_use(self) -> None:
        rust_models.settle(20)
        self._call("_expireInUse")

    def _on_config(self) -> None:
        self._call("_onConfig")

    @builtins.property
    def _in_use_timer(self) -> _Timer:
        return _Timer(self)

    @builtins.property
    def _reading_inputs(self) -> bool:
        return bool(self._call("_readingInputs"))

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
        if name.endswith("Changed"):
            return getattr(self.m, name)

        def call(*args: object) -> object:
            return self._call(name, *args)

        return call


def _plain(value: object) -> Any:  # noqa: ANN401
    """A QML value as Python data (a JS array or object becomes a list or dict)."""
    from PySide6 import QtQml

    if isinstance(value, QtQml.QJSValue):
        return _plain(value.toVariant())
    if isinstance(value, list):
        return [_plain(v) for v in value]
    if isinstance(value, dict):
        return {k: _plain(v) for k, v in value.items()}
    return value
