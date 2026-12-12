# -*- coding: utf-8; -*-
# SPDX-License-Identifier: GPL-3.0-only

"""Test helper: a binding page's Rust model (native/crates/ui, Gremlin.Backend:
HardwareLayoutModel, ...) as the Python model's API. The model is made by QML
as the page makes it; a slot is called as a QML expression (PySide6 cannot
call a Rust slot that takes an int directly), a property is read through the
meta-object, a signal connects as on the Python model, and the engine's
private fields the old tests read (`_rows`, `_undo`, `_selected`, `_mode`,
`_pane_key`, `_writing`, `_pane_shadow`) come from the model's `layoutState()`
and the page's Python backend.

Spec: none (test helper).
"""

from __future__ import annotations

import json
from typing import Any

import rust_models  # pyright: ignore[reportMissingImports]  (test/)
import shiboken6
from PySide6 import QtCore, QtQml

# The base model's properties and the signals QML connects to; a page's own
# are added by the page's helper (`PROPERTIES`, `SIGNALS` of the subclass).
BASE_PROPERTIES = frozenset(
    {
        "canUndo",
        "canRedo",
        "lastChange",
        "undone",
        "undoTip",
        "redoTip",
        "paneModel",
        "parentCount",
        "parentTitles",
        "selectionLabel",
        "groups",
    }
)
BASE_SIGNALS = frozenset(
    {
        "revisionChanged",
        "groupsChanged",
        "selectionChanged",
        "paneModelChanged",
        "paneLost",
    }
)


# The Python model's private notice handlers a test calls; the base model's `notice`.
_NOTICES = frozenset(
    {"_rebuild", "_on_external", "_on_reloaded", "_on_profile", "_on_cant_send"}
)


class _Slot:
    """`model.name(args)` as the QML expression `m.name(args)`."""

    def __init__(self, owner: RustLayout, name: str) -> None:
        self._owner = owner
        self._name = name

    def __call__(self, *args: object) -> Any:  # noqa: ANN401
        text = ", ".join(json.dumps(a) for a in args)
        return self._owner._made.run(f"m.{self._name}({text})")


class _Bound:
    """A model that exists (the app's page made it): expressions run in its own
    QML context with the model as the scope object."""

    def __init__(self, model: QtCore.QObject) -> None:
        self.m = model
        self.root = model

    def run(self, code: str) -> Any:  # noqa: ANN401
        assert code.startswith("m.")
        context = QtQml.QQmlEngine.contextForObject(self.m)
        value, _ = QtQml.QQmlExpression(context, self.m, code[2:]).evaluate()
        return value


class RustLayout:
    """One page model made by QML, shown as the Python model."""

    TYPE = ""
    PROPERTIES: frozenset[str] = BASE_PROPERTIES
    SIGNALS: frozenset[str] = BASE_SIGNALS

    def __init__(self) -> None:
        self._made = rust_models.Made(self.TYPE)
        self.model: QtCore.QObject = self._made.m
        # The page's Python backend (made with the model by the installed factory).
        self.backend: Any = None

    @classmethod
    def wrap(cls, model: QtCore.QObject) -> RustLayout:
        """The model a page made (`page.findChild`), shown as the Python one."""
        found = cls.__new__(cls)
        found._made = _Bound(model)  # type: ignore[assignment]
        found.model = model
        found.backend = found._backend_of(model)
        return found

    @staticmethod
    def _backend_of(model: QtCore.QObject) -> Any:  # noqa: ANN401
        return None

    # The model as the Python one

    def __getattr__(self, name: str) -> Any:  # noqa: ANN401
        if name.startswith("__"):
            raise AttributeError(name)
        if name in self.PROPERTIES:
            return self.model.property(name)
        if name in self.SIGNALS:
            return getattr(self.model, name)
        if name.startswith("_"):
            return self._private(name)
        return _Slot(self, name)

    def __setattr__(self, name: str, value: object) -> None:
        if name in self.PROPERTIES:
            self.model.setProperty(name, value)
        else:
            object.__setattr__(self, name, value)

    def _state(self) -> dict[str, Any]:
        return json.loads(self._made.run("m.layoutState()"))  # type: ignore[no-any-return]

    def _private(self, name: str) -> Any:  # noqa: ANN401
        state = self._state()
        if name == "_rows":
            return state["rows"]
        if name == "_undo":
            return [None] * int(state["undo"])
        if name == "_redo":
            return [None] * int(state["redo"])
        if name == "_selected":
            return state["selected"]
        if name == "_mode":
            return state["mode"]
        if name == "_pane_key":
            return state["pane_key"]
        if name == "_writing":
            return state["writing"]
        if name == "_pane_shadow":
            return getattr(self.backend, "pane_shadow", None)
        if name == "_pane_model":
            return self.model.property("paneModel")
        if name in _NOTICES:
            return lambda *args: self._notice(name, *args)
        raise AttributeError(name)

    def _notice(self, name: str, *args: str) -> None:
        """The program's notice `name` (the Python model's private handler)."""
        self.model.notice(name)  # type: ignore[attr-defined]

    def __del__(self) -> None:
        try:
            self.delete()
        except Exception:  # noqa: BLE001, S110 - already gone
            pass

    def roleNames(self) -> dict[int, QtCore.QByteArray]:  # noqa: N802
        return self.model.roleNames()  # type: ignore[attr-defined, no-any-return]

    def rowCount(self) -> int:  # noqa: N802
        return self.model.rowCount()  # type: ignore[attr-defined, no-any-return]

    def data(self, index: QtCore.QModelIndex, role: int) -> Any:  # noqa: ANN401
        return self.model.data(index, role)  # type: ignore[attr-defined]

    def index(self, row: int, column: int = 0) -> QtCore.QModelIndex:
        return self.model.index(row, column)  # type: ignore[attr-defined, no-any-return]

    def delete(self) -> None:
        """Deletes the model now (a deleted model takes no more notices)."""
        root = self._made.root
        if shiboken6.isValid(root):
            root.deleteLater()
            QtCore.QCoreApplication.sendPostedEvents(
                None, QtCore.QEvent.Type.DeferredDelete
            )
