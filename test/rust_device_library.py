# -*- coding: utf-8; -*-
# SPDX-License-Identifier: GPL-3.0-only

"""Test helper: the Device Library window's Rust model (DeviceLibraryModel,
`deviceLibrary` in QML, native/crates/ui device_library_model.rs) made the way
the app makes it (gremlin.ui.rust_install.new_device_library_model) over the
owners in `api` (a fake namespace, or the program's own when None).

`DeviceLibraryModel(api=..., watch_devices=False)` reads as the old Python
model: a property is an attribute (`m.busy`, `m.details`), a slot a call
(`m.copy(...)`, through a QML expression as the pages call it), and the
signals (`result`, `changed`, `busyChanged`, `stepsChanged`,
`planningChanged`) are this object's own, re-sent at once when the Rust model
sends them (a QML Connections, as the window listens). `m.rust` is the Rust
QObject; `_devices` is the Library's list now, `_rows` the rows."""

from __future__ import annotations

import builtins
import json
import time
from typing import Any

import shiboken6
from PySide6 import QtCore, QtGui, QtQml

_QML = b"""
import QtQml
QtObject {
    property Connections c: Connections {
        target: deviceLibrary
        function onResult(value) { relay.takeResult(value) }
        function onChanged() { relay.takeChanged() }
        function onBusyChanged() { relay.takeBusy() }
        function onStepsChanged() { relay.takeSteps() }
        function onPlanningChanged() { relay.takePlanning() }
    }
}
"""


def app() -> QtCore.QCoreApplication:
    found = QtCore.QCoreApplication.instance()
    if found is None:
        found = QtGui.QGuiApplication(["rust_device_library"])
    return found


def settle(ms: int = 50) -> None:
    """Runs the event loop: queued work and refreshes arrive."""
    application = app()
    end = time.monotonic() + ms / 1000
    while time.monotonic() < end:
        application.processEvents(QtCore.QEventLoop.ProcessEventsFlag.AllEvents, 10)


def _js(value: object) -> str:
    if isinstance(value, QtCore.QUrl):
        value = value.toString()
    return json.dumps(value, default=str)


class DeviceLibraryModel(QtCore.QObject):
    """A Rust DeviceLibraryModel with the old Python model's calling style."""

    result = QtCore.Signal(dict)
    changed = QtCore.Signal()
    busyChanged = QtCore.Signal()
    stepsChanged = QtCore.Signal()
    planningChanged = QtCore.Signal()

    def __init__(
        self,
        parent: QtCore.QObject | None = None,
        api: object | None = None,
        watch_devices: bool = True,
    ) -> None:
        super().__init__(parent)
        from gremlin import rust_ui
        from gremlin.ui import rust_install

        app()
        module = rust_ui.load()
        self._api = api
        self.rust = rust_install.new_device_library_model(self, api, watch_devices)
        self._engine = QtQml.QQmlEngine(self)
        assert module.set_context_property(
            shiboken6.getCppPointer(self._engine)[0],
            "deviceLibrary",
            shiboken6.getCppPointer(self.rust)[0],
        )
        self._engine.rootContext().setContextProperty("relay", self)
        self._component = QtQml.QQmlComponent(self._engine)
        self._component.setData(_QML, QtCore.QUrl())
        self._root = self._component.create()
        assert self._root is not None, [e.toString() for e in self._component.errors()]
        self._root.setParent(self)

    # The Rust model's signals, re-sent as this object's.

    @QtCore.Slot("QVariant")
    def takeResult(self, value: object) -> None:
        self.result.emit(_plain(value))

    @QtCore.Slot()
    def takeChanged(self) -> None:
        self.changed.emit()

    @QtCore.Slot()
    def takeBusy(self) -> None:
        self.busyChanged.emit()

    @QtCore.Slot()
    def takeSteps(self) -> None:
        self.stepsChanged.emit()

    @QtCore.Slot()
    def takePlanning(self) -> None:
        self.planningChanged.emit()

    # Reading and calling as QML does.

    def run(self, code: str) -> object:
        """A QML expression with the model as `deviceLibrary`."""
        expression = QtQml.QQmlExpression(self._engine.rootContext(), None, code)
        value, _ = expression.evaluate()
        assert not expression.hasError(), expression.error().toString()
        return _plain(value)

    def property(self, name: str) -> Any:  # type: ignore[override]  # noqa: ANN401
        return _plain(self.rust.property(name))

    @builtins.property
    def api(self) -> Any:  # noqa: ANN401
        """The owners the model calls (the program's own when made with None)."""
        from gremlin.ui import rust_install

        return rust_install._DeviceLibraryBackend(self._api).api  # noqa: SLF001

    @builtins.property
    def _devices(self) -> list[dict]:
        """The Library's list now (the old model's last read)."""
        from gremlin.ui import rust_install

        backend = rust_install._DeviceLibraryBackend(self._api)  # noqa: SLF001
        return backend.devices()

    @builtins.property
    def _rows(self) -> list[dict]:
        return list(self.property("rows") or [])

    def __getattr__(self, name: str) -> Any:  # noqa: ANN401
        if name.startswith("_") or name == "rust":
            raise AttributeError(name)
        meta = self.rust.metaObject()
        if meta.indexOfProperty(name) >= 0:
            return self.property(name)

        def call(*args: object) -> object:
            text = ", ".join(_js(a) for a in args)
            return self.run(f"deviceLibrary.{name}({text})")

        return call


def _plain(value: object) -> object:
    """QML's values as Python ones (a QJSValue becomes its variant)."""
    if isinstance(value, QtQml.QJSValue):
        value = value.toVariant()
    if isinstance(value, dict):
        return {str(k): _plain(v) for k, v in value.items()}
    if isinstance(value, list):
        return [_plain(v) for v in value]
    return value
