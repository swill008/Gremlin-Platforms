# -*- coding: utf-8; -*-
# SPDX-License-Identifier: GPL-3.0-only

"""Test helper: the Scripts page's Rust models (ScriptListModel and the 11
variable models, Gremlin.Backend, native/crates/ui source scripts_model.rs)
made the way ScriptManager.qml makes them, over the real Python script owner
(gremlin.ui.rust_install._ScriptsBackend over one ScriptManager).

`ScriptListModel(manager)` reads like the old Python model: `rowCount`,
`index`, `data`, `roleNames`, `dataChanged`, `layoutChanged` and friends
connect like signals, and the slots (`addScript`, `removeScript`,
`renameScript`) go through QML expressions (see rust_models.py).
`variables(row)` gives the row's variable models; `variable_model(variable)`
makes one for a single variable (a fake one too: `kind` names its model).
Variable models: properties through `property`/`setProperty`, slots through
`call(model, "select", 1)`."""

from __future__ import annotations

import json
from pathlib import Path
from types import SimpleNamespace
from typing import Any

import rust_models  # pyright: ignore[reportMissingImports]  (test/)
import shiboken6
from PySide6 import QtCore, QtQml

# The Rust model of each variable class, in the order of the backend's kinds.
KINDS = (
    "BoolVariable",
    "FloatVariable",
    "IntegerVariable",
    "KeyboardVariable",
    "LogicalDeviceVariable",
    "OscInputVariable",
    "ModeVariable",
    "SelectionVariable",
    "StringVariable",
    "PhysicalInputVariable",
    "VirtualInputVariable",
)


def _backend(manager: object, kind: int | None = None) -> object:
    from gremlin.ui import rust_install

    backend = rust_install._ScriptsBackend(lambda: manager)
    if kind is not None:
        backend.kind = lambda handle: kind  # type: ignore[method-assign]
    return backend


def call(model: QtCore.QObject, slot: str, *args: object) -> object:
    """`model.slot(args)` as the QML pages call it (lists and maps as JS)."""
    rust_models.app()
    engine = rust_models._engine or QtQml.QQmlEngine()
    rust_models._engine = engine
    context = engine.rootContext()
    context.setContextProperty("m", model)
    names = []
    for i, arg in enumerate(args):
        context.setContextProperty(f"a{i}", arg)
        names.append(f"a{i}")
    expression = QtQml.QQmlExpression(context, None, f"m.{slot}({', '.join(names)})")
    value, _ = expression.evaluate()
    assert not expression.hasError(), expression.error().toString()
    rust_models.settle(20)
    return value


class _Signal:
    def __init__(self, model: QtCore.QObject, signature: str) -> None:
        self._model = model
        self._signature = signature

    def connect(self, slot: Any) -> None:  # noqa: ANN401
        QtCore.QObject.connect(self._model, QtCore.SIGNAL(self._signature), slot)


class ScriptListModel:
    """A Rust ScriptListModel made by QML over one ScriptManager."""

    def __init__(self, manager: object, parent: object = None) -> None:
        from gremlin.ui import rust_install

        rust_install.install_scripts(_backend(manager))
        self._made = rust_models.Made("ScriptListModel")
        self.m: QtCore.QObject = self._made.m
        self._item: QtCore.QAbstractListModel = shiboken6.wrapInstance(
            shiboken6.getCppPointer(self.m)[0], QtCore.QAbstractListModel
        )
        self.dataChanged = _Signal(
            self.m, "dataChanged(QModelIndex,QModelIndex,QList<int>)"
        )
        self.layoutChanged = _Signal(self.m, "layoutChanged()")
        self.layoutAboutToBeChanged = _Signal(self.m, "layoutAboutToBeChanged()")
        self.rowsAboutToBeRemoved = _Signal(
            self.m, "rowsAboutToBeRemoved(QModelIndex,int,int)"
        )
        self.rowsRemoved = _Signal(self.m, "rowsRemoved(QModelIndex,int,int)")
        self.modelReset = _Signal(self.m, "modelReset()")

    def rowCount(self) -> int:  # noqa: N802
        return self._item.rowCount()

    def index(self, row: int, column: int = 0) -> QtCore.QModelIndex:
        return self._item.index(row, column)

    def data(self, index: QtCore.QModelIndex, role: int) -> object:
        return self._item.data(index, role)

    def roleNames(self) -> dict[int, QtCore.QByteArray]:  # noqa: N802
        return self._item.roleNames()

    def role(self, name: str) -> int:
        return {bytes(v).decode(): k for k, v in self.roleNames().items()}[name]

    def variables(self, row: int = 0) -> list[QtCore.QObject]:
        return list(self.data(self.index(row), self.role("variables")))  # type: ignore[call-overload]

    def addScript(self, url: str) -> None:  # noqa: N802
        self._made.call(f"addScript({json.dumps(url)})")

    def removeScript(self, path: str, name: str) -> None:  # noqa: N802
        self._made.call(f"removeScript({json.dumps(path)}, {json.dumps(name)})")

    def renameScript(self, path: str, old: str, new: str) -> None:  # noqa: N802
        self._made.call(
            f"renameScript({json.dumps(path)}, {json.dumps(old)}, {json.dumps(new)})"
        )

    def deleteLater(self) -> None:  # noqa: N802
        """The QML root owns the model; nothing to free here."""


def variable_model(
    variable: object, kind: int | None = None
) -> tuple[QtCore.QObject, ScriptListModel]:
    """The Rust model of one variable (a real one, or a fake with `kind` the
    index in KINDS); the list model that owns it comes too, keep it alive."""
    script = SimpleNamespace(
        path=Path("script.py"),
        name="Instance 1",
        shown_variables={"v": variable},
        shown_load_error="",
        starting=False,
    )
    manager = SimpleNamespace(scripts=[script])
    from gremlin.ui import rust_install

    rust_install.install_scripts(_backend(manager, kind))
    listing = ScriptListModel.__new__(ScriptListModel)
    # A list model over this backend (made like ScriptListModel does).
    listing._made = rust_models.Made("ScriptListModel")
    listing.m = listing._made.m
    listing._item = shiboken6.wrapInstance(
        shiboken6.getCppPointer(listing.m)[0], QtCore.QAbstractListModel
    )
    return listing.variables(0)[0], listing
