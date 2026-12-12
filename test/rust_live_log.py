# -*- coding: utf-8; -*-
# SPDX-License-Identifier: GPL-3.0-only

"""Test helper: the Live Log Reader's Rust models (LiveLog, DebugLog,
InputMonitor, TraceView with its TraceTree and TraceLines, TraceSwitch),
Diagnostics and DebugMode (Gremlin.Backend, native/crates/ui) made the way
the QML pages make them, over the real Python backends
(gremlin.ui.rust_install), each with the stand-ins a test gives:

    log = rust_live_log.Model("DebugLog", log={"logs_dir": lambda: str(tmp)})

Properties read and write like the old Python models (`log.live = True`,
`log.totalCount`), slots go through QML expressions (`log.refresh()`,
`tab.setTick("dev", "axis", 1, True)`, see rust_models.py), and signals
connect with `log.signal("changed").connect(...)`. `shown()` is what the view
shows (copyShown), `rows(name)` a list model's rows as dicts."""

from __future__ import annotations

import json
from typing import Any

import rust_models  # pyright: ignore[reportMissingImports]  (test/)
import shiboken6
from PySide6 import QtCore, QtGui


def install(**parts: dict[str, Any] | None) -> None:
    """Installs the Python backends; `parts` maps log, monitor,
    trace_backend, diagnostics and debug_mode to {method: stand-in}."""
    from gremlin.ui import rust_install

    bases = {
        "log": rust_install._LiveLogBackend,
        "monitor": rust_install._InputMonitorBackend,
        "trace_backend": rust_install._TraceBackend,
        "diagnostics": rust_install._DiagnosticsBackend,
        "debug_mode": rust_install._DebugModeBackend,
    }
    made: dict[str, object] = {}
    for name, base in bases.items():
        obj = base()
        for method, stand_in in (parts.get(name) or {}).items():
            setattr(obj, method, stand_in)
        made[name] = obj
    rust_install.install_live_log(**made)  # type: ignore[arg-type]


class _Signal:
    def __init__(self, model: QtCore.QObject, signature: str) -> None:
        self._model = model
        self._signature = signature

    def connect(self, slot: Any) -> None:  # noqa: ANN401
        QtCore.QObject.connect(self._model, QtCore.SIGNAL(self._signature), slot)


class Model:
    """One Rust model made by QML, with the old model's calling style."""

    def __init__(self, type_name: str, **parts: dict[str, Any] | None) -> None:
        rust_models.app()
        install(**parts)
        made = rust_models.Made(type_name)
        object.__setattr__(self, "_made", made)
        object.__setattr__(self, "m", made.m)

    def _is_property(self, name: str) -> bool:
        return self.m.metaObject().indexOfProperty(name) >= 0

    def __getattr__(self, name: str) -> Any:  # noqa: ANN401
        if name.startswith("_"):
            raise AttributeError(name)
        if self._is_property(name):
            return self._made.run(f"m.{name}")

        def call(*args: object) -> object:
            text = ", ".join(json.dumps(a) for a in args)
            return self._made.run(f"m.{name}({text})")

        return call

    def __setattr__(self, name: str, value: object) -> None:
        if not self._is_property(name):
            raise AttributeError(name)
        self._made.run(f"m.{name} = {json.dumps(value)}")

    def property(self, name: str) -> object:
        return self._made.run(f"m.{name}")

    def setProperty(self, name: str, value: object) -> None:  # noqa: N802
        setattr(self, name, value)

    def signal(self, signature: str) -> _Signal:
        """`changed()`, `appended()`, `saved(bool,QString)` ..."""
        if "(" not in signature:
            signature += "()"
        return _Signal(self.m, signature)

    def run(self, code: str) -> object:
        """A QML expression with the model as `m`."""
        return self._made.run(code)

    def shown(self) -> list[str]:
        """The shown rows (what Copy puts on the clipboard), one per line."""
        self._made.run("m.copyShown()")
        text = QtGui.QGuiApplication.clipboard().text()
        return text.split("\n") if text else []

    def item_model(self, name: str) -> QtCore.QAbstractListModel:
        """The `tree` or `lines` list model as an item model."""
        obj = self._made.run(f"m.{name}")
        return shiboken6.wrapInstance(  # type: ignore[no-any-return]
            shiboken6.getCppPointer(obj)[0], QtCore.QAbstractListModel
        )

    def rows(self, name: str) -> list[dict[str, object]]:
        """The `tree` or `lines` list model's rows, by role name."""
        model = self.item_model(name)
        roles = {r: bytes(v.data()).decode() for r, v in model.roleNames().items()}
        return [
            {role: model.data(model.index(i, 0), r) for r, role in roles.items()}
            for i in range(model.rowCount())
        ]

    def delete(self) -> None:
        """Deletes the model now (a window closing)."""
        self.m.setParent(None)
        shiboken6.delete(self.m)
        rust_models.settle(20)
