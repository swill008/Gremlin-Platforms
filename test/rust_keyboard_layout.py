# -*- coding: utf-8; -*-
# SPDX-License-Identifier: GPL-3.0-only

"""Test helper: the Keyboard page's Rust model (KeyboardLayoutModel,
Gremlin.Backend) made the way the page's QML makes it, with the Python
backend (rust_install._KeyboardBackend) over the test's own profile, and read
the way the old Python model's tests read it.

`RustKeyboardPage` is the model: a property is read from the meta-object, a
slot is called through a QML expression (PySide6 cannot call a Rust slot that
takes an int directly), a signal is the wrapped model's. The old private
fields come from the model's `layoutState()` (`_rows`, `_undo`, `_redo`,
`_mode`, `_selected`, `_pane_key`, `_writing`); the pane's shadow item is the
backend's `pane_shadow`. General: nothing here is Keyboard-only but the
`addKey` conversion, so another page's helper can copy it.
"""

from __future__ import annotations

import json
from collections.abc import Callable
from typing import Any

import rust_models  # pyright: ignore[reportMissingImports]  (test/)
import shiboken6
from PySide6 import QtCore

from gremlin.profile import Profile
from gremlin.ui import rust_install


def event_code(event: object) -> list:
    """`data[0]`'s key as the Rust slot takes it: [scan code, extended]
    (what InputListenerModel.keyCodes gives QML)."""
    return list(getattr(event, "identifier", event))  # type: ignore[call-overload]


# QAbstractItemModel's own calls: PySide6 makes them on the wrapped model.
_MODEL_CALLS = frozenset(
    {"data", "index", "roleNames", "rowCount", "columnCount", "parent", "flags"}
)


class RustKeyboardPage:
    """The Rust Keyboard page model, made like QML makes it."""

    def __init__(
        self,
        profile: Callable[[], Profile | None] | None = None,
        *,
        existing: QtCore.QObject | None = None,
    ) -> None:
        """A new model over the profile `profile` gives (the open one when
        None), or the one a window's QML made (`existing`)."""
        if existing is None:
            self.backend = rust_install.install_keyboard(
                rust_install._KeyboardBackend(profile)
            )
            self._made: rust_models.Made | None = rust_models.Made(
                "KeyboardLayoutModel"
            )
            self.m: QtCore.QObject = self._made.m
        else:
            self.backend = rust_install._keyboard_backend
            self._made = None
            self.m = existing
        if isinstance(self.m, QtCore.QAbstractListModel):
            # Found in a window (find_in): already typed, not owned by Python.
            self._list = self.m
        else:
            address = int(shiboken6.getCppPointer(self.m)[0])
            self._list = shiboken6.wrapInstance(address, QtCore.QAbstractListModel)

    # -- what the Python model's tests read -----------------------------------

    def state(self) -> dict:
        return json.loads(rust_models.run(self.m, "m.layoutState()"))  # type: ignore[arg-type]

    @property
    def _rows(self) -> list[dict]:
        return self.state()["rows"]

    @property
    def _undo(self) -> list[dict]:
        return self.state()["undo_steps"]

    @property
    def _redo(self) -> list[dict]:
        return self.state()["redo_steps"]

    @property
    def _mode(self) -> str:
        return self.state()["mode"]

    @property
    def _selected(self) -> list[str]:
        return self.state()["selected"]

    @property
    def _pane_key(self) -> str | None:
        return self.state()["pane_key"]

    @property
    def _pane_shadow(self) -> Any:  # noqa: ANN401
        return self.backend.pane_shadow  # type: ignore[attr-defined]

    @property
    def _writing(self) -> bool:
        return bool(self.state()["writing"])

    def rowCount(self) -> int:  # noqa: N802
        return int(self._list.rowCount())

    def _rebuild(self) -> None:
        """The program's notice that rows may have changed (`_rebuild`)."""
        self._call("notice", "_rebuild")

    def addKey(self, events: list, mode: str) -> str:  # noqa: N802
        """Python's addKey([event, ...], mode): the codes cross as lists."""
        return str(self._call("addKey", [event_code(e) for e in events], mode) or "")

    # -- the model --------------------------------------------------------------

    def _call(self, name: str, *args: object) -> object:
        text = ", ".join(json.dumps(a) for a in args)
        value = rust_models.run(self.m, f"m.{name}({text})")
        rust_models.settle(0)
        return value

    def deleteLater(self) -> None:  # noqa: N802
        self.m.deleteLater()
        # The app keeps the backend's connections for its run; a test takes them back.
        self.backend.detach()  # type: ignore[attr-defined]

    def __getattr__(self, name: str) -> object:
        if name.startswith("__"):
            raise AttributeError(name)
        if name in _MODEL_CALLS:
            return getattr(self._list, name)
        meta = self.m.metaObject()
        if meta.indexOfProperty(name) >= 0:
            return self.m.property(name)
        if meta.indexOfSignal(f"{name}()") >= 0 or any(
            bytes(meta.method(i).name()).decode() == name
            and meta.method(i).methodType() == QtCore.QMetaMethod.MethodType.Signal
            for i in range(meta.methodCount())
        ):
            return getattr(self._list, name)
        if any(
            bytes(meta.method(i).name()).decode() == name
            for i in range(meta.methodCount())
        ):
            return lambda *args: self._call(name, *args)
        return getattr(self._list, name)
# What findChildren wrapped, kept for the test run (a wrapper PySide6 made may be
# invalidated when it is collected).
# What findChildren wrapped, kept for the test run (a wrapper PySide6 made may be
# invalidated when it is collected).
_KEEP: list[QtCore.QObject] = []


def find_in(root: QtCore.QObject) -> RustKeyboardPage | None:
    """The Keyboard page model a window's QML made (`KeyboardLayoutModel {}`)."""
    found = root.findChildren(QtCore.QAbstractListModel)
    _KEEP.extend(found)
    for child in found:
        if child.metaObject().className() == "KeyboardLayoutModel":
            return RustKeyboardPage(existing=child)
    return None
