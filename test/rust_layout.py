# -*- coding: utf-8; -*-
# SPDX-License-Identifier: GPL-3.0-only

"""Test helper (H24 part E, started with the Logical Device page): a Rust binding
page model (`LogicalLayoutModel`, later `KeyboardLayoutModel` and
`HardwareLayoutModel`; native/crates/ui) made the way its QML page makes it, and
driven the way the old Python model was: `layout.beginPane("parent:button:1", 0)`,
`layout.canUndo`, `layout.revisionChanged.connect(...)`.

PySide6 cannot call a Rust slot that takes an int (`std::int32_t` is not a name
it knows), so every slot call runs as a QML expression, as the pages call it.
Slots and properties are found in the model's meta object; arguments cross as
JSON, which QML reads as its own literals.

The old model's private fields that tests read come from the model:
`_rows` (the engine's rows, role name to value), `_mode`, `_selected`,
`_pane_key`, `_pane_whole`, `_writing`, `_undo` and `_redo` (each step's label and
links, read only: a test cannot put a step in), `_pane_shadow` (the page
backend's shadow input: `rust_install._LogicalPageBackend.pane_shadow`) and
`_pane_model` (the pane's Python `InputItemModel`).
"""

from __future__ import annotations

import json
from types import SimpleNamespace
from typing import Any

import rust_models  # pyright: ignore[reportMissingImports]  (test/)
from PySide6 import QtCore, QtQml

_wrap_engine: QtQml.QQmlEngine | None = None


class RustLayout:
    """One Rust page model, made by QML."""

    def __init__(self, type_name: str = "LogicalLayoutModel") -> None:
        from gremlin.ui import rust_install

        if type_name == "LogicalLayoutModel":
            rust_install.install_logical_layout()
        made = rust_models.Made(type_name)
        object.__setattr__(self, "_made", made)
        object.__setattr__(self, "m", made.m)
        object.__setattr__(self, "_type_name", type_name)

    @classmethod
    def wrap(cls, model: QtCore.QObject) -> RustLayout:
        """A model a window's QML made (see `find_model`), driven the same way."""
        global _wrap_engine
        rust_models.app()
        if _wrap_engine is None:
            _wrap_engine = QtQml.QQmlEngine()
        # A context property: QML takes no ownership of the model.
        context = QtQml.QQmlContext(_wrap_engine.rootContext())
        context.setContextProperty("m", model)
        self = object.__new__(cls)
        object.__setattr__(self, "_made", SimpleNamespace(context=context, m=model))
        object.__setattr__(self, "m", model)
        object.__setattr__(self, "_type_name", model.metaObject().className())
        return self

    # QML calls

    def evaluate(self, code: str) -> Any:  # noqa: ANN401
        """A QML expression with the model as `m`; a QML error raises."""
        made = self._made
        context = getattr(made, "context", None)
        expression = (
            QtQml.QQmlExpression(context, None, code)
            if context is not None
            else QtQml.QQmlExpression(
                QtQml.QQmlEngine.contextForObject(made.root), made.root, code
            )
        )
        value, _ = expression.evaluate()
        if expression.hasError():
            raise RuntimeError(f"{code}: {expression.error().toString()}")
        return value

    def call(self, name: str, *args: object) -> Any:  # noqa: ANN401
        text = ", ".join(json.dumps(a) for a in args)
        return self.evaluate(f"m.{name}({text})")

    def _meta(self, name: str) -> str:
        """`"property"`, `"signal"`, `"slot"` or `""` for a name of the model."""
        meta = self.m.metaObject()
        if meta.indexOfProperty(name) >= 0:
            return "property"
        for i in range(meta.methodCount()):
            method = meta.method(i)
            if bytes(method.name()).decode() == name:
                if method.methodType() == QtCore.QMetaMethod.MethodType.Signal:
                    return "signal"
                return "slot"
        return ""

    def __getattr__(self, name: str) -> Any:  # noqa: ANN401
        if name.startswith("__"):
            raise AttributeError(name)
        private = _PRIVATE.get(name)
        if private is not None:
            return private(self)
        found = self._meta(name)
        if found == "property":
            return self.m.property(name)
        if found == "signal":
            return getattr(self.m, name)
        if found == "slot":
            return lambda *args: self.call(name, *args)
        if hasattr(QtCore.QObject, name):  # property, setProperty, findChild, ...
            return getattr(self.m, name)
        raise AttributeError(f"{self._type_name} has no {name}")

    # The item model's own calls, as QML sees them (no Python wrapper of the Rust object
    # is used: shiboken's one-wrapper-per-address cache can hand out a dead one).

    def rowCount(self, _parent: object = None) -> int:  # noqa: N802
        return int(self.evaluate("m.rowCount()"))

    def roleNames(self) -> dict[int, QtCore.QByteArray]:  # noqa: N802
        base = int(QtCore.Qt.ItemDataRole.UserRole) + 1
        return {
            base + i: QtCore.QByteArray(name.encode())
            for i, name in enumerate(self.state()["roles"])
        }

    def index(
        self, row: int, column: int = 0, _parent: object = None
    ) -> tuple[int, int]:
        """A model index as `(row, column)`; `data` reads it."""
        return (row, column)

    def data(self, index: tuple[int, int], role: int) -> Any:  # noqa: ANN401
        return self.evaluate(f"m.data(m.index({index[0]}, {index[1]}), {int(role)})")

    def deleteLater(self) -> None:  # noqa: N802
        self.m.deleteLater()

    # What the old model kept in private fields

    def state(self) -> dict:
        """The engine's state (`layoutState()`): mode, rows, undo and redo depth,
        selection, pane key and shadow mode, writing."""
        return json.loads(self.call("layoutState"))

    @property
    def backend(self) -> Any:  # noqa: ANN401
        """The page's Python backend (`_LogicalPageBackend`)."""
        from gremlin.ui import rust_install

        return rust_install.logical_backend_of(self.m)


def _steps(layout: RustLayout, key: str) -> list[dict]:
    """The Undo or Redo steps, oldest first: `{"label", "links": [{"op", "key":
    [device, type name, id, mode], "mode"}]}`."""
    return layout.state()[key]


_PRIVATE: dict[str, Any] = {
    "_rows": lambda layout: layout.state()["rows"],
    "_mode": lambda layout: layout.state()["mode"],
    "_selected": lambda layout: layout.state()["selected"],
    "_pane_key": lambda layout: layout.state()["pane_key"],
    "_writing": lambda layout: layout.state()["writing"],
    "_undo": lambda layout: _steps(layout, "undo_steps"),
    "_redo": lambda layout: _steps(layout, "redo_steps"),
    "_pane_whole": lambda layout: layout.state()["pane_whole"],
    "_pane_shadow": lambda layout: layout.backend.pane_shadow,
    "_pane_model": lambda layout: layout.m.property("paneModel"),
    # The slot the program's input events reach (Python's relay; it calls the model).
    "_on_input": lambda layout: layout.backend.relay.on_input,
}


def find_model(
    root: QtCore.QObject, type_name: str = "LogicalLayoutModel"
) -> RustLayout | None:
    """The first Rust page model of a type under `root` (a window's QML tree),
    ready to drive, or None."""
    for child in root.findChildren(QtCore.QObject):
        if child.metaObject().className() == type_name:
            return RustLayout.wrap(child)
    return None


def find_models(
    root: QtCore.QObject, type_name: str = "LogicalLayoutModel"
) -> list[RustLayout]:
    return [
        RustLayout.wrap(child)
        for child in root.findChildren(QtCore.QObject)
        if child.metaObject().className() == type_name
    ]
