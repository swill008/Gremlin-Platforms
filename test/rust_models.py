# -*- coding: utf-8; -*-
# SPDX-License-Identifier: GPL-3.0-only

"""Test helper: makes a Rust QML type (Gremlin.Backend, native/crates/ui) the
way a QML page does and drives it through QML expressions. PySide6 cannot
call a Rust slot that takes an int directly (std::int32_t is not a name it
knows), so every call goes through QML, as the pages do."""

from __future__ import annotations

import time

from PySide6 import QtCore, QtGui, QtQml

_engine: QtQml.QQmlEngine | None = None


def app() -> QtCore.QCoreApplication:
    found = QtCore.QCoreApplication.instance()
    if found is None:
        found = QtGui.QGuiApplication(["rust_models"])
    return found


def settle(ms: int = 100) -> None:
    """Runs the event loop so queued refreshes of live models arrive."""
    application = app()
    end = time.monotonic() + ms / 1000
    while time.monotonic() < end:
        application.processEvents(QtCore.QEventLoop.ProcessEventsFlag.AllEvents, 20)


class Made:
    """One Rust QML type made by QML; `m` is the model."""

    def __init__(self, type_name: str) -> None:
        global _engine
        import gremlin.ui.ui_scale_option  # noqa: F401  (installs the option models)
        from gremlin import rust_ui

        rust_ui.load()
        app()
        if _engine is None:
            _engine = QtQml.QQmlEngine()
        self._component = QtQml.QQmlComponent(_engine)
        self._component.setData(
            (
                "import QtQml\nimport Gremlin.Backend\n"
                f"QtObject {{ property QtObject m: {type_name} {{}} }}"
            ).encode(),
            QtCore.QUrl(),
        )
        root = self._component.create()
        assert root is not None, [e.toString() for e in self._component.errors()]
        self.root = root
        self.m: QtCore.QObject = root.property("m")

    def prop(self, name: str) -> object:
        return self.m.property(name)

    def run(self, code: str) -> object:
        value, _ = QtQml.QQmlExpression(
            QtQml.QQmlEngine.contextForObject(self.root), self.root, code
        ).evaluate()
        return value

    def call(self, code: str) -> None:
        """`m.name(args)` as a QML expression."""
        self.run(f"m.{code}")
        settle()
