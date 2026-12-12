# -*- coding: utf-8; -*-
# SPDX-License-Identifier: GPL-3.0-only

"""Test helper: the Device Mapping Editor's Rust models (Gremlin.Backend,
native/crates/ui sources mapped_model.rs and device_map/) made the way
DeviceMapCard.qml makes them, over a fake of the Python backend
(gremlin.ui.rust_install._DeviceMapBackend) or the real one.

`mapped(kind)` makes a MappedAxisModel / MappedButtonModel / MappedHatModel in
QML; `rows(model)` reads its rows through the item-model calls Python had."""

from __future__ import annotations

from typing import Any

import rust_models  # pyright: ignore[reportMissingImports]  (test/)
import shiboken6
from PySide6 import QtCore, QtQml

ROLES = ("identifier", "label", "vjoyId", "vjoyInput", "vjoyLabel", "vjoyGuid")
TYPES = {
    "axis": "MappedAxisModel",
    "button": "MappedButtonModel",
    "hat": "MappedHatModel",
}


class FakeBackend:
    """The _DeviceMapBackend methods over plain data: `items[guid]` is a list
    of item tuples (type value, id, refs, seqs) as items_for_guid returns."""

    def __init__(self) -> None:
        self.items: dict[str, list] = {}
        self.modules: dict[int, str] = {}
        self.claims: dict[int, dict] = {}
        self.vjoy_guids: dict[int, str] = {}
        self.calls: list[str] = []
        self.watched = 0
        self.on_items: Any = None
        self.errors: list[str] = []

    def watch_bindings(self) -> None:
        self.watched += 1

    def items_for_guid(self, guid: str) -> list:
        self.calls.append(guid)
        if self.on_items is not None:
            self.on_items(guid)
        return list(self.items.get(guid, []))

    def vjoy_guid(self, vjoy_id: int) -> str:
        return self.vjoy_guids.get(vjoy_id, "")

    def device_name(self, guid: str) -> str:
        return guid

    def vjoy_module_name(self, vjoy_id: int) -> str:
        return self.modules.get(vjoy_id, "")

    def vjoy_claim(self, vjoy_id: int) -> str:
        import json

        return json.dumps(self.claims.get(vjoy_id, {}))

    def gremlin_error(self, text: str) -> None:
        self.errors.append(text)


def vjoy_ref(vjoy_id: int, type_value: int, control: int) -> tuple:
    return (
        "sends-output",
        True,
        "map-to-vjoy",
        ("vjoy", vjoy_id, type_value, control, ""),
    )


def xbox_ref(pad: int, value: str) -> tuple:
    return ("sends-output", True, "map-to-xbox", ("xbox", pad, 0, 0, value))


def install(backend: object | None = None) -> None:
    from gremlin import rust_ui
    from gremlin.ui import rust_install

    rust_ui.load()
    rust_install.install_device_map(backend)


def mapped(kind: str) -> rust_models.Made:
    return rust_models.Made(TYPES[kind])


def item_model(model: QtCore.QObject) -> QtCore.QAbstractListModel:
    return shiboken6.wrapInstance(  # type: ignore[no-any-return]
        shiboken6.getCppPointer(model)[0], QtCore.QAbstractListModel
    )


def rows(model: QtCore.QObject) -> list[dict]:
    items = item_model(model)
    names = {bytes(v).decode(): int(k) for k, v in items.roleNames().items()}
    out = []
    for r in range(items.rowCount()):
        index = items.index(r, 0)
        out.append({name: items.data(index, names[name]) for name in ROLES})
    return out


# ---- DeviceMapOptions -------------------------------------------------------------

OPTION_PROPERTIES = frozenset(
    {
        "favourites",
        "favouritesShown",
        "values",
        "groups",
        "entries",
        "paneGroup",
        "styles",
    }
)
OPTION_SIGNALS = frozenset(
    {"changed", "panelsChanged", "favouritesChanged", "favouritesShownChanged"}
)


class _Signal:
    def __init__(self, model: QtCore.QObject, name: str) -> None:
        self._model = model
        self._name = name

    def connect(self, slot: Any) -> None:  # noqa: ANN401
        QtCore.QObject.connect(self._model, QtCore.SIGNAL(f"{self._name}()"), slot)


class Options:
    """A Rust DeviceMapOptions made by QML that reads like the old Python
    object: its properties as attributes, its signals' `connect`, and its
    slots as methods (called through QML, as the pages call them)."""

    def __init__(self) -> None:
        install()
        self._made = rust_models.Made("DeviceMapOptions")
        self.m = self._made.m

    def __getattr__(self, name: str) -> Any:  # noqa: ANN401
        if name in OPTION_PROPERTIES:
            return self.m.property(name)
        if name in OPTION_SIGNALS:
            return _Signal(self.m, name)
        if name.startswith("_"):
            raise AttributeError(name)

        def call(*args: object) -> object:
            import json

            text = ", ".join(json.dumps(a) for a in args)
            return self._made.run(f"m.{name}({text})")

        return call

    def set_property(self, name: str, value: object) -> None:
        self.m.setProperty(name, value)


# ---- HardwareProfile (H23 slice a: made by Python until the QML switch) ------------

PROFILE_PROPERTIES = frozenset({"path", "text", "recentColours"})
PROFILE_SIGNALS = frozenset(
    {"documentChanged", "pathChanged", "recentColoursChanged", "profileLabelsChanged"}
)

_engine: QtQml.QQmlEngine | None = None


class HardwareProfile:
    """A Rust HardwareProfile made the way the tests made the Python one
    (gremlin_ui.new_hardware_profile, owned here), read like it: properties
    as attributes, signals' `connect`, and slots as methods (called through a
    QML expression, as the pages call them)."""

    def __init__(self, parent: QtCore.QObject | None = None) -> None:
        global _engine
        from gremlin import rust_ui

        install()
        module = rust_ui.load()
        rust_models.app()
        self.m = shiboken6.wrapInstance(module.new_hardware_profile(), QtCore.QObject)
        if parent is not None:
            self.m.setParent(parent)
        if _engine is None:
            _engine = QtQml.QQmlEngine()
        self._context = QtQml.QQmlContext(_engine.rootContext())
        self._context.setContextProperty("m", self.m)

    def run(self, code: str) -> object:
        expression = QtQml.QQmlExpression(self._context, None, code)
        value, _undefined = expression.evaluate()
        assert not expression.hasError(), (code, expression.error().toString())
        if isinstance(value, QtQml.QJSValue):
            return value.toVariant()
        return value

    def __getattr__(self, name: str) -> Any:  # noqa: ANN401
        if name in PROFILE_PROPERTIES:
            return self.m.property(name)
        if name in PROFILE_SIGNALS:
            return _Signal(self.m, name)
        if name.startswith("_"):
            raise AttributeError(name)

        def call(*args: object) -> object:
            import json

            text = ", ".join(json.dumps(a) for a in args)
            return self.run(f"m.{name}({text})")

        return call

    def deleteLater(self) -> None:  # noqa: N802 - the Qt name the tests call
        self.m.deleteLater()
