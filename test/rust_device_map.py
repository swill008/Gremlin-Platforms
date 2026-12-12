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
from PySide6 import QtCore, QtGui, QtQml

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


def _signature(model: QtCore.QObject, name: str) -> str:
    meta = model.metaObject()
    for i in range(meta.methodCount()):
        method = meta.method(i)
        if (
            method.methodType() == QtCore.QMetaMethod.MethodType.Signal
            and bytes(method.name()).decode() == name
        ):
            return bytes(method.methodSignature()).decode()
    raise AttributeError(name)


_PROXY_TYPES: dict[tuple[str, ...], type] = {}


def _proxy(model: QtCore.QObject, names: frozenset[str]) -> QtCore.QObject:
    """A Python QObject whose signals of these names re-send the model's, so a
    test can connect to them or qtbot.waitSignal them as Python signals."""
    signatures = {n: _signature(model, n) for n in sorted(names)}
    key = tuple(signatures.values())
    cls = _PROXY_TYPES.get(key)
    if cls is None:
        attrs: dict[str, object] = {}
        for name, sig in signatures.items():
            inner = sig[sig.index("(") + 1 : -1]
            types = [
                {"QString": str, "bool": bool, "int": int, "::std::int32_t": int}[t]
                for t in inner.split(",")
                if t
            ]
            attrs[name] = QtCore.Signal(*types)
        cls = type("RustSignals", (QtCore.QObject,), attrs)
        _PROXY_TYPES[key] = cls
    proxy = cls(model)
    for sig in signatures.values():
        QtCore.QObject.connect(model, QtCore.SIGNAL(sig), proxy, QtCore.SIGNAL(sig))
    return proxy


class _Signal:
    def __init__(self, model: QtCore.QObject, name: str) -> None:
        self._model = model
        self._name = name

    def connect(self, slot: Any) -> None:  # noqa: ANN401
        sig = _signature(self._model, self._name)
        QtCore.QObject.connect(self._model, QtCore.SIGNAL(sig), slot)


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

PROFILE_PROPERTIES = frozenset(
    {
        "path",
        "text",
        "recentColours",
        "exporting",
        "clipboardSerial",
        "clipboardHasImage",
    }
)
PROFILE_SIGNALS = frozenset(
    {
        "documentChanged",
        "pathChanged",
        "recentColoursChanged",
        "profileLabelsChanged",
        "exportingChanged",
        "areaSaved",
        "clipboardChanged",
    }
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
        self._signals = _proxy(self.m, PROFILE_SIGNALS)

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
            return getattr(self._signals, name)
        if name.startswith("_"):
            raise AttributeError(name)

        def call(*args: object) -> object:
            import json
            from pathlib import PurePath

            # Python's optional last arguments ("" as Python's default).
            if name in ("layoutNodes", "templateNodes") and len(args) == 1:
                args = (args[0], "")
            parts = []
            for i, a in enumerate(args):
                if isinstance(a, PurePath):
                    a = str(a)
                elif isinstance(a, QtCore.QUrl):
                    a = a.toString()
                if isinstance(a, (QtCore.QObject, QtGui.QImage)):
                    # A picture or a window: handed over as a context value.
                    self._context.setContextProperty(f"a{i}", a)
                    parts.append(f"a{i}")
                else:
                    parts.append(json.dumps(a))
            return self.run(f"m.{name}({', '.join(parts)})")

        return call

    def deleteLater(self) -> None:  # noqa: N802 - the Qt name the tests call
        self.m.deleteLater()


# ---- DevicePhotoMaker (H23 slice b: made by Python until the switch) ---------------


class _PhotoSignals(QtCore.QObject):
    renderWanted = QtCore.Signal(str, str, str, int, str)  # noqa: N815
    hostReadyChanged = QtCore.Signal()  # noqa: N815

    @QtCore.Slot(str, str, str, int, str)
    def forward(
        self, token: str, nodes: str, pictures: str, side: int, out: str
    ) -> None:
        self.renderWanted.emit(token, nodes, pictures, side, out)

    @QtCore.Slot()
    def ready(self) -> None:
        self.hostReadyChanged.emit()


class _PhotoRelay(_PhotoSignals):
    """The maker's signals as Python signals, through QML as DevicePhotoHost.qml
    hears them (PySide6 can't read a ::std::int32_t argument itself)."""

    def __init__(self, maker: QtCore.QObject) -> None:
        global _engine
        super().__init__()
        if _engine is None:
            _engine = QtQml.QQmlEngine()
        self._context = QtQml.QQmlContext(_engine.rootContext())
        self._context.setContextProperty("maker", maker)
        self._context.setContextProperty("relay", self)
        self._component = QtQml.QQmlComponent(_engine)
        self._component.setData(
            b"import QtQml\n"
            b"QtObject { property var c: Connections {"
            b" target: maker;"
            b" function onRenderWanted(t, n, p, s, o) { relay.forward(t, n, p, s, o) }"
            b" function onHostReadyChanged() { relay.ready() } } }",
            QtCore.QUrl(),
        )
        self._root = self._component.create(self._context)
        assert self._root is not None, [e.toString() for e in self._component.errors()]


class PhotoMaker:
    """A Rust DevicePhotoMaker made as the program makes it
    (rust_install.new_device_photo_maker), read like the Python one:
    renderWanted / hostReadyChanged connect like Python signals, rendered,
    request, check_all, _timed_out and close are methods, hostReady a
    property set with setProperty."""

    def __init__(self) -> None:
        from gremlin.ui import rust_install

        rust_models.app()
        self.m = rust_install.new_device_photo_maker()
        self._signals = _PhotoRelay(self.m)

    @property
    def renderWanted(self) -> Any:  # noqa: ANN401, N802
        return self._signals.renderWanted

    @property
    def hostReadyChanged(self) -> Any:  # noqa: ANN401, N802
        return self._signals.hostReadyChanged

    def setProperty(self, name: str, value: object) -> None:  # noqa: N802
        self.m.setProperty(name, value)

    def property(self, name: str) -> object:
        return self.m.property(name)

    def rendered(self, token: str, ok: bool) -> None:
        QtCore.QMetaObject.invokeMethod(
            self.m, "rendered", QtCore.Q_ARG(str, token), QtCore.Q_ARG(bool, ok)
        )

    def request(self, name: str, guid: str) -> None:
        QtCore.QMetaObject.invokeMethod(
            self.m, "request", QtCore.Q_ARG(str, name), QtCore.Q_ARG(str, guid)
        )

    def check_all(self) -> None:
        QtCore.QMetaObject.invokeMethod(self.m, "check_all")

    def _timed_out(self) -> None:
        QtCore.QMetaObject.invokeMethod(self.m, "_timed_out")

    def close(self) -> None:
        from gremlin.ui import rust_install

        rust_install.close_device_photo_maker(self.m)


def frozen(name: str) -> Any:  # noqa: ANN401
    """A frozen copy of a Python module that moved to Rust (H23), from
    native/crates/ui/src/device_map/testdata: the Python reference the parity
    tests compare the Rust objects with."""
    import importlib.util
    import sys
    from pathlib import Path

    found = sys.modules.get(name)
    if found is not None:
        return found
    path = (
        Path(__file__).resolve().parents[1]
        / "native"
        / "crates"
        / "ui"
        / "src"
        / "device_map"
        / "testdata"
        / f"{name}.py"
    )
    spec = importlib.util.spec_from_file_location(name, path)
    assert spec is not None and spec.loader is not None
    module = importlib.util.module_from_spec(spec)
    sys.modules[name] = module
    # Not registered as a QML type: the Rust type of the same name is the one QML
    # gets (two would make the name ambiguous for the pages loaded after).
    import gremlin.ui.type_aliases as ta

    register = ta.QmlElement
    ta.QmlElement = lambda cls: cls  # type: ignore[assignment]
    try:
        spec.loader.exec_module(module)
    finally:
        ta.QmlElement = register  # type: ignore[assignment]
    return module
