# -*- coding: utf-8; -*-
# SPDX-License-Identifier: GPL-3.0-only

"""Test helper: the module models on Rust (Gremlin.Backend, native/crates/ui
module_model.rs): ModuleListModel (Home's cards), DriverInputModel
(Configure Module's list), ModuleFileWatch and CardSizes, made the way the
pages make them (`ModuleListModel {}` in QML) over the real Python backend
(gremlin.ui.rust_install._ModulesBackend).

The wrappers read like the old Python models: the item-model calls
(`rowCount`, `index`, `data`, `roleNames`), the properties, the signals
(`.connect` like a Qt signal) and every slot by its QML name (called through
a QML expression, as the pages call it). `_rows` gives the rows as objects
with the old attribute names; `_focus`, `_reload()`, `_refresh_inplace()`
and the notices (`notice(kind)`) stand in for the old private parts."""

from __future__ import annotations

import json
import types
from typing import Any

import rust_models  # pyright: ignore[reportMissingImports]  (test/)
import shiboken6
from PySide6 import QtCore

USER_ROLE = int(QtCore.Qt.ItemDataRole.UserRole)

CARD_ROLES = (
    "slug",
    "name",
    "rawName",
    "guid",
    "direction",
    "status",
    "bus",
    "buttons",
    "axes",
    "hats",
    "photo",
    "isStub",
    "isModule",
    "tab",
    "target",
    "vid",
    "pid",
    "lastLine",
    "lastHardware",
    "focused",
    "damaged",
    "cantSendCount",
    "cantSendTip",
    "hasImage",
)
# The old ModuleRow attribute of each role.
_CARD_ATTR = {
    "rawName": "raw_name",
    "isStub": "is_stub",
    "isModule": "is_module",
    "lastLine": "last_friendly",
    "lastHardware": "last_hardware",
    "cantSendCount": "cant_send_count",
    "cantSendTip": "cant_send_tip",
    "hasImage": "has_image",
}
INPUT_ROLES = ("kind", "hwId", "label", "claimed", "friendly", "lit")

_SIGNALS = {
    "ModuleListModel": {
        "lastChanged",
        "focusChanged",
        "panesChanged",
        "claimsChanged",
        "targetsChanged",
        "cantSendChanged",
        "namesChanged",
        "stepsChanged",
        "viewChanged",
        "dataChanged",
        "modelReset",
    },
    "DriverInputModel": {
        "changed",
        "rowActivated",
        "userEdited",
        "undoChanged",
        "dataChanged",
        "modelReset",
        "rowsInserted",
    },
    "ModuleFileWatch": {"changed"},
    "CardSizes": set(),
}
_PROPERTIES = {
    "ModuleListModel": {
        "focusedSlug",
        "canUndo",
        "canRedo",
        "compactView",
        "splitMode",
        "splitRatio",
    },
    "DriverInputModel": {"canUndo", "canRedo", "isOsc"},
    "ModuleFileWatch": set(),
    "CardSizes": set(),
}


def install(backend: object | None = None) -> None:
    """The backend, as the app installs it at start-up (kept when one is in:
    a test may have changed it)."""
    from gremlin.ui import rust_install

    if backend is None and rust_install._modules_backend is not None:
        return
    rust_install.install_modules(backend)


def settle(ms: int = 60) -> None:
    rust_models.settle(ms)


def notice(cls: int, kind: str, a: str = "", b: str = "", n: float = 0.0) -> None:
    """A program notice as Python's signals send it (0 Home, 1 Configure
    Module, 2 file watch)."""
    from gremlin import rust_ui

    rust_ui.load().modules_notice(cls, kind, a, b, n, False)


_ITEM_SIGNALS = frozenset({"dataChanged", "modelReset", "rowsInserted"})


class _Signal:
    def __init__(self, item: QtCore.QAbstractListModel, name: str) -> None:
        self._item = item
        self._name = name

    def _signature(self) -> str:
        return (
            "rowActivated(int)" if self._name == "rowActivated" else f"{self._name}()"
        )

    def connect(self, slot: Any) -> None:  # noqa: ANN401
        if self._name in _ITEM_SIGNALS:
            getattr(self._item, self._name).connect(slot)
        else:
            QtCore.QObject.connect(self._item, QtCore.SIGNAL(self._signature()), slot)

    def disconnect(self, slot: Any) -> None:  # noqa: ANN401
        if self._name in _ITEM_SIGNALS:
            getattr(self._item, self._name).disconnect(slot)
        else:
            QtCore.QObject.disconnect(
                self._item, QtCore.SIGNAL(self._signature()), slot
            )


class _Made:
    """A Rust module model made by QML, with the old model's calling style."""

    TYPE = ""
    m: QtCore.QObject
    _item: QtCore.QAbstractListModel

    def __init__(
        self, parent: object | None = None, made: QtCore.QObject | None = None
    ) -> None:
        del parent
        if made is None:
            install()
            self._made = rust_models.Made(self.TYPE)
            made = self._made.m
        self.m = made
        self._item = shiboken6.wrapInstance(
            shiboken6.getCppPointer(self.m)[0], QtCore.QAbstractListModel
        )

    def __getattr__(self, name: str) -> Any:  # noqa: ANN401
        if name.startswith("__"):
            raise AttributeError(name)
        if name in _PROPERTIES[self.TYPE]:
            return self.m.property(name)
        if name in _SIGNALS[self.TYPE]:
            return _Signal(self._item, name)

        def slot(*args: object) -> Any:  # noqa: ANN401
            return self.call(name, *args)

        return slot

    def call(self, name: str, *args: object) -> Any:  # noqa: ANN401
        """`name(args)` as a QML expression on the model; its value as Python
        sees it."""
        from PySide6 import QtQml

        code = ", ".join(json.dumps(a) for a in args)
        context = QtQml.QQmlEngine.contextForObject(self.m)
        expr = QtQml.QQmlExpression(context, self.m, f"{name}({code})")
        value, _undefined = expr.evaluate()
        if expr.hasError():
            raise RuntimeError(f"{self.TYPE}.{name}: {expr.error().toString()}")
        if hasattr(value, "toVariant"):
            value = value.toVariant()  # type: ignore[union-attr]
        return value

    def deleteLater(self) -> None:  # noqa: N802
        self.m.deleteLater()

    # The item model, as the view uses it.
    def rowCount(self, parent: object | None = None) -> int:  # noqa: N802
        del parent
        return self._item.rowCount()

    def index(self, row: int, column: int = 0) -> QtCore.QModelIndex:
        return self._item.index(row, column)

    def data(self, index: QtCore.QModelIndex, role: int) -> Any:  # noqa: ANN401
        return self._item.data(index, role)

    def roleNames(self) -> dict:  # noqa: N802
        return self._item.roleNames()

    def _value(self, row: int, roles: tuple[str, ...], name: str) -> Any:  # noqa: ANN401
        return self._item.data(
            self._item.index(row, 0), USER_ROLE + 1 + roles.index(name)
        )


class ModuleListModel(_Made):
    TYPE = "ModuleListModel"

    @property
    def _rows(self) -> list[types.SimpleNamespace]:
        """The cards as they are now (a copy: read again after a change)."""
        from gremlin.modules.registry import vjoy_id_from_name

        rows = []
        for i in range(self.rowCount()):
            row = types.SimpleNamespace()
            for role in CARD_ROLES:
                if role == "focused":
                    continue
                setattr(
                    row, _CARD_ATTR.get(role, role), self._value(i, CARD_ROLES, role)
                )
            row.vjoy_id = (
                vjoy_id_from_name(row.raw_name or row.name)
                if row.direction == "dest" and row.tab == "physical"
                else 0
            )
            rows.append(row)
        return rows

    @property
    def _undo_steps(self) -> list[tuple[str]]:
        """The Undo steps by label, oldest first (as `(label,)`)."""
        return [(str(x),) for x in self.call("_stepLabels")["undo"]]

    @property
    def _redo_steps(self) -> list[tuple[str]]:
        return [(str(x),) for x in self.call("_stepLabels")["redo"]]

    # Python's no-argument forms ("any device") are the empty id and name.
    def importCanUndo(self, guid: str = "", device_name: str = "") -> bool:  # noqa: N802
        return bool(self.call("importCanUndo", guid, device_name))

    def dropImportUndo(self, guid: str = "", device_name: str = "") -> None:  # noqa: N802
        self.call("dropImportUndo", guid, device_name)

    def undoLastImport(self, guid: str = "", device_name: str = "") -> str:  # noqa: N802
        return str(self.call("undoLastImport", guid, device_name))

    def _dest_target(self, row: types.SimpleNamespace) -> tuple[int, dict]:
        """An output card's vJoy id and claim copy (the backend keeps it per list)."""
        from gremlin.ui import rust_install

        backend = rust_install._modules_backend
        model = int(self.call("_modelId"))
        name = row.raw_name or row.name
        return backend.dest_target(model, row.slug, name, row.guid)  # type: ignore[union-attr]

    @property
    def _focus(self) -> str:
        return str(self.m.property("focusedSlug"))

    @property
    def _last(self) -> dict[str, tuple[str, str]]:
        return {
            r.slug: (r.last_friendly, r.last_hardware)
            for r in self._rows
            if r.last_friendly or r.last_hardware
        }

    def _reload(self) -> None:
        self.call("reload")

    def _refresh_inplace(self) -> None:
        self.call("notifyClaims")

    # Python's notices, delivered as the program's signals deliver them.
    def _follow_bindings(self) -> None:
        notice(0, "bindings")

    def _follow_names(self) -> None:
        notice(0, "names")

    def _follow_cant_send(self) -> None:
        notice(0, "cantsend")

    def _follow_module_files(self) -> None:
        notice(0, "files")

    def _logical_reloaded(self) -> None:
        notice(0, "logical")

    def _set_card_photo(self, slug: str) -> None:
        """The card's photo read again (the Logical Device's notice reads it)."""
        assert slug == "logical", slug
        notice(0, "logical")

    def _on_joy(self, event: object) -> None:
        """An input event as InputModuleRuntime sends it."""
        from gremlin.ui import rust_install

        rust_install._home_joy(event)
        settle(30)


class DriverInputModel(_Made):
    TYPE = "DriverInputModel"

    def __init__(
        self, parent: object | None = None, made: QtCore.QObject | None = None
    ) -> None:
        super().__init__(parent, made)
        # The device loadDevice was given (the model keeps it; QML never reads it).
        self.__dict__["_guid"] = ""

    def loadDevice(self, guid: str, device_name: str) -> None:  # noqa: N802
        self.__dict__["_guid"] = guid or ""
        self.call("loadDevice", guid or "", device_name or "")

    def _is_keyboard(self) -> bool:
        from gremlin.modules.ids import guid_key
        from gremlin.ui import module_model

        return guid_key(self._guid) == guid_key(module_model.KEYBOARD_GUID)

    def _is_osc(self) -> bool:
        from gremlin.modules.ids import guid_key
        from gremlin.ui import module_model

        return guid_key(self._guid) == guid_key(module_model.OSC_GUID)

    def _load_keyboard(self, claim: dict) -> None:
        """Keyboard's rows from `claim` (its module file reads as that)."""
        from gremlin.ui import module_model

        real = module_model._load_module_doc
        module_model._load_module_doc = lambda _name, _guid="": {"claim": dict(claim)}  # type: ignore[assignment]
        try:
            self.loadDevice(module_model.KEYBOARD_GUID, "Keyboard")
        finally:
            module_model._load_module_doc = real  # type: ignore[assignment]

    def _on_key(self, event: object) -> None:
        """A key event as the keyboard hook sends it (queued, as before)."""
        from gremlin.ui import rust_install

        rust_install._input_key(event)
        settle(30)

    def _on_joy(self, event: object) -> None:
        """A joystick event as the event listener sends it (queued, as before)."""
        from gremlin.ui import rust_install

        rust_install._input_joy(event)
        settle(30)

    @property
    def _rows(self) -> list[dict]:
        return [
            {role: self._value(i, INPUT_ROLES, role) for role in INPUT_ROLES}
            for i in range(self.rowCount())
        ]

    def saveClaim(  # noqa: N802
        self,
        device_name: str,
        direction: str,
        image: str = "",
        removeImage: bool = False,  # noqa: N803
    ) -> bool:
        return bool(self.call("saveClaim", device_name, direction, image, removeImage))

    def _device_list_changed(self) -> None:
        notice(1, "devices")


class ModuleFileWatch(_Made):
    TYPE = "ModuleFileWatch"


class CardSizes(_Made):
    TYPE = "CardSizes"


def wrap(model: QtCore.QObject) -> Any:  # noqa: ANN401
    """A module model a page made (`_moduleModel`, a window's `_driver`) with
    the old model's calling style."""
    name = model.metaObject().className()
    kinds = {
        "ModuleListModel": ModuleListModel,
        "DriverInputModel": DriverInputModel,
        "ModuleFileWatch": ModuleFileWatch,
        "CardSizes": CardSizes,
    }
    return kinds[name](made=model)


def find(parent: QtCore.QObject, type_name: str) -> Any:  # noqa: ANN401
    """The module model of `type_name` a window made (its child), wrapped; None
    when there is none yet."""
    for child in parent.findChildren(QtCore.QObject):
        if child.metaObject().className() == type_name:
            return wrap(child)
    return None
