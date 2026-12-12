# -*- coding: utf-8; -*-
# SPDX-License-Identifier: GPL-3.0-only

"""Test helper: the Xbox page's Rust types (Gremlin.Backend, native/crates/ui source
xbox_device_model.rs: XboxDriverStatus, XboxOutputListModel, XboxPadSectionsModel,
XboxPadChipsModel, XboxPadLive) made the way the QML pages make them, over the
program's real Python backend (gremlin.ui.rust_install._XboxBackend). That backend
reads the open profile (gremlin.shared_state), the Map to Xbox usages and the output
module (gremlin.modules.output) by module attribute, so a test fakes those by patching
them (never the real ViGEm driver).

Each class reads like the old Python model: `.padId` reads a property, `.padId = 2`
sets it, any other name is a QML call (`.setFilter("", "all", False)`), and the item
model's `rowCount`, `index`, `data` and `roleNames` work too. The events the old tests
fed to a model (the signal hub's notices, the input module feed) go through the same
Python functions the app connects (`rust_install.install_xbox`)."""

from __future__ import annotations

import json
from typing import Any

import rust_models  # pyright: ignore[reportMissingImports]  (test/)
import shiboken6
from PySide6 import QtCore

_PROPS = {
    "XboxDriverStatus": {"installed", "ready", "driverVersion", "statusText", "hint"},
    "XboxOutputListModel": {
        "padId", "liveActive", "stamp", "parentCount", "canUndo", "canRedo",
        "undoTip", "redoTip", "lastChange", "undone", "typeChoices", "filters",
    },
    "XboxPadSectionsModel": {"count", "typeChoices", "filters"},
    "XboxPadChipsModel": {"padId", "count", "axisLines", "buttonLines"},
    "XboxPadLive": {"padId", "active", "axisStamp", "buttonStamp", "xboxStamp"},
}
_ITEM_MODELS = {"XboxOutputListModel", "XboxPadSectionsModel", "XboxPadChipsModel"}


class _Rust:
    """A Rust Xbox page type made by QML, with the old model's calling style."""

    _type = ""

    def __init__(self, backend: object | None = None) -> None:
        from gremlin.ui import rust_install

        rust_install.install_xbox(backend)
        made = rust_models.Made(self._type)
        object.__setattr__(self, "_made", made)
        object.__setattr__(self, "m", made.m)
        if self._type in _ITEM_MODELS:
            object.__setattr__(
                self,
                "_item",
                shiboken6.wrapInstance(
                    shiboken6.getCppPointer(made.m)[0], QtCore.QAbstractListModel
                ),
            )

    # The item model, as the view uses it.
    def rowCount(self) -> int:  # noqa: N802
        return self._item.rowCount()  # type: ignore[attr-defined, no-any-return]

    def index(self, row: int, column: int = 0) -> QtCore.QModelIndex:
        return self._item.index(row, column)  # type: ignore[attr-defined, no-any-return]

    def data(self, index: QtCore.QModelIndex, role: int) -> object:
        return self._item.data(index, role)  # type: ignore[attr-defined]

    def roleNames(self) -> dict[int, QtCore.QByteArray]:  # noqa: N802
        return self._item.roleNames()  # type: ignore[attr-defined, no-any-return]

    def rows(self) -> list[dict]:
        """Every row as {role name: value}."""
        names = {int(k): bytes(v).decode() for k, v in self.roleNames().items()}
        return [
            {n: self.data(self.index(r, 0), role) for role, n in names.items()}
            for r in range(self.rowCount())
        ]

    def deleteLater(self) -> None:  # noqa: N802
        """The page closed: the model goes (QML frees it with the page)."""
        self.m.deleteLater()
        self._made.root.deleteLater()
        QtCore.QCoreApplication.sendPostedEvents(
            None, QtCore.QEvent.Type.DeferredDelete.value
        )

    def __getattr__(self, name: str) -> Any:  # noqa: ANN401
        if name.startswith("_"):
            raise AttributeError(name)
        if name in _PROPS[self._type]:
            value = self.m.property(name)
            if name in ("typeChoices", "filters"):
                return list(value or [])
            return value
        if name in ("modelReset", "dataChanged", "rowsInserted", "rowsRemoved"):
            return getattr(self._item, name)  # type: ignore[attr-defined]

        def call(*args: object) -> object:
            text = ", ".join(json.dumps(a) for a in args)
            return self._made.run(f"m.{name}({text})")

        return call

    def __setattr__(self, name: str, value: object) -> None:
        if name in _PROPS[self._type]:
            self._made.run(f"m.{name} = {json.dumps(value)}")
            return
        object.__setattr__(self, name, value)


class XboxDriverStatus(_Rust):
    _type = "XboxDriverStatus"


class XboxOutputListModel(_Rust):
    _type = "XboxOutputListModel"


class XboxPadSectionsModel(_Rust):
    _type = "XboxPadSectionsModel"


class XboxPadChipsModel(_Rust):
    _type = "XboxPadChipsModel"


class XboxPadLive(_Rust):
    _type = "XboxPadLive"


class FakeBackend:
    """A stand-in for gremlin.ui.rust_install._XboxBackend: what the open profile and
    the output module say, as plain data a test sets. `bound_rows` and `state_rows` may
    be callables (read on each call)."""

    def __init__(
        self,
        devices: list | None = None,
        bound: object = None,
        pads_on: list | None = None,
        state: object = None,
        driver: tuple | None = None,
    ) -> None:
        self._devices = devices or []
        self._bound = bound or []
        self._pads_on = pads_on if pads_on is not None else [1]
        self._state = state or {}
        self._driver = driver or (True, "1.22.0.0", ("", ""))
        self.opened: list[str] = []

    def devices(self) -> list:
        return list(self._devices)

    def bound(self) -> list:
        return list(self._bound() if callable(self._bound) else self._bound)

    def pads_on(self) -> list[int]:
        return list(self._pads_on)

    def pad_label(self, pad: int) -> str:
        return f"Xbox 360 {pad}"

    def state(self, pad: int) -> dict:
        return dict(self._state() if callable(self._state) else self._state)

    def driver(self) -> tuple:
        return self._driver

    def open_download(self) -> None:
        self.opened.append("download")

    def open_game_controllers(self) -> None:
        self.opened.append("joy.cpl")


def feed_axis(guid: str, identifier: int, value: float) -> None:
    """One input module event, as the app's feed hands it to the Rust page."""
    from gremlin import rust_ui

    rust_ui.load().xbox_live_event(guid, identifier, "axis", value, False)


def feed_button(guid: str, identifier: int, pressed: bool) -> None:
    from gremlin import rust_ui

    rust_ui.load().xbox_live_event(guid, identifier, "button", None, pressed)
