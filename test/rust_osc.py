# -*- coding: utf-8; -*-
# SPDX-License-Identifier: GPL-3.0-only

"""Test helper: the OSC Monitor's list, the Home OSC card line and the Add window's
Listening text as Rust models (Gremlin.Backend, native/crates/ui source
osc_monitor_model.rs and osc_card_model.rs), made the way the QML pages make them, over
the real Python owners (gremlin.ui.rust_install._OscMonitorBackend, _OscCardBackend,
_OscInfoBackend).

`OscMonitorModel()` reads like the old Python model: `rowCount`, `index`, `data`,
`roleNames`, the properties `active`, `paused`, `filterText`, `showOutgoing` and
`count` (readable and, but `count`, writable), the slots `clear`, `release`,
`addSettings` and `allowSender`. `OscCardStatus(runtime)` has `text`, `warn` and
`changed`; messages and listen changes reach it through the runtime's signals and a
short pump of the event loop (`pump`). `OscSettingsInfo().summary()`.
`patch_runtime(monkeypatch, runtime)` stands in for `OscRuntime()` where the Monitor
asks for it."""

from __future__ import annotations

import json
from typing import Any

import rust_models  # pyright: ignore[reportMissingImports]  (test/)
import shiboken6
from PySide6 import QtCore

MONITOR_PROPERTIES = frozenset(
    {"active", "paused", "filterText", "showOutgoing", "count"}
)


def pump(ms: int = 60) -> None:
    """Runs the event loop so queued messages reach the models."""
    rust_models.settle(ms)


def patch_runtime(monkeypatch: Any, runtime: object | None) -> None:  # noqa: ANN401
    """The Monitor's OscRuntime() is `runtime` (None: OSC can't load)."""
    from gremlin.ui import rust_install

    monkeypatch.setattr(rust_install, "_osc_runtime", lambda: runtime)


class _Signal:
    def __init__(self, model: QtCore.QObject, signature: str) -> None:
        self._model = model
        self._signature = signature

    def connect(self, slot: Any) -> None:  # noqa: ANN401
        QtCore.QObject.connect(self._model, QtCore.SIGNAL(self._signature), slot)


class OscMonitorModel:
    """A Rust OscMonitorModel made by QML, with the old model's calling style."""

    def __init__(self, backend: object | None = None) -> None:
        from gremlin.ui import rust_install

        rust_install.install_osc_monitor(backend)
        made = rust_models.Made("OscMonitorModel")
        self._made = made
        self.m: QtCore.QObject = made.m
        self._item: QtCore.QAbstractListModel = shiboken6.wrapInstance(
            shiboken6.getCppPointer(made.m)[0], QtCore.QAbstractListModel
        )

    def rowCount(self) -> int:  # noqa: N802
        return self._item.rowCount()

    def index(self, row: int, column: int = 0) -> QtCore.QModelIndex:
        return self._item.index(row, column)

    def data(self, index: QtCore.QModelIndex, role: int) -> object:
        return self._item.data(index, role)

    def roleNames(self) -> dict[int, QtCore.QByteArray]:  # noqa: N802
        return self._item.roleNames()

    def deleteLater(self) -> None:  # noqa: N802
        self.m.deleteLater()

    def setProperty(self, name: str, value: object) -> None:  # noqa: N802
        setattr(self, name, value)

    def property(self, name: str) -> object:
        return self.m.property(name)

    def __getattr__(self, name: str) -> Any:  # noqa: ANN401
        if name in MONITOR_PROPERTIES:
            return self.m.property(name)
        if name.endswith("Changed"):
            return _Signal(self.m, f"{name}()")
        if name.startswith("_"):
            raise AttributeError(name)

        def call(*args: object) -> object:
            text = ", ".join(json.dumps(a) for a in args)
            return self._made.run(f"m.{name}({text})")

        return call

    def __setattr__(self, name: str, value: object) -> None:
        if name in MONITOR_PROPERTIES:
            self._made.run(f"m.{name} = {json.dumps(value)}")
        else:
            super().__setattr__(name, value)


class OscCardStatus:
    """A Rust OscCardStatus made by QML over a runtime (its listenInfo, listenChanged
    and incoming)."""

    def __init__(self, runtime: QtCore.QObject) -> None:
        from gremlin.ui import rust_install

        rust_install.install_osc_card(rust_install._OscCardBackend(runtime))
        made = rust_models.Made("OscCardStatus")
        self._made = made
        self.m: QtCore.QObject = made.m
        self.changed = _Signal(made.m, "changed()")

    @property
    def text(self) -> str:
        return str(self.m.property("text"))

    @property
    def warn(self) -> bool:
        return bool(self.m.property("warn"))


class OscSettingsInfo:
    """A Rust OscSettingsInfo made by QML over OSC's file."""

    def __init__(self) -> None:
        from gremlin.ui import rust_install

        rust_install.install_osc_info()
        self._made = rust_models.Made("OscSettingsInfo")
        self.m: QtCore.QObject = self._made.m

    def summary(self) -> str:
        return str(self._made.run("m.summary()"))


class OscServerModel:
    """A Rust OscServerModel made by QML (OSC's Module Setup Server section), with the
    old model's calling style: `property(name)`, the signals (`changed`,
    `pcAddressesChanged`, ...) and the slots through QML expressions."""

    def __init__(self, backend: object | None = None) -> None:
        from gremlin.ui import rust_install

        rust_install.install_osc_server(backend)
        self._made = rust_models.Made("OscServerModel")
        self.m: QtCore.QObject = self._made.m

    def property(self, name: str) -> object:
        return self.m.property(name)

    def deleteLater(self) -> None:  # noqa: N802
        self.m.deleteLater()

    def __getattr__(self, name: str) -> Any:  # noqa: ANN401
        if name == "changed" or name.endswith("Changed"):
            return _Signal(self.m, f"{name}()")
        if name.startswith("_"):
            raise AttributeError(name)

        def call(*args: object) -> object:
            text = ", ".join(json.dumps(a) for a in args)
            return self._made.run(f"m.{name}({text})")

        return call


class OscCompanionCheck:
    """A Rust OscCompanionCheck made by QML; `run()` and `lines`."""

    def __init__(self) -> None:
        from gremlin.ui import rust_install

        rust_install.install_osc_companion()
        self._made = rust_models.Made("OscCompanionCheck")
        self.m: QtCore.QObject = self._made.m

    @property
    def lines(self) -> list[dict]:
        return list(self.m.property("lines") or [])

    @property
    def linesChanged(self) -> _Signal:  # noqa: N802
        return _Signal(self.m, "linesChanged()")

    def run(self) -> None:
        self._made.run("m.run()")


class OscFeedbackModel:
    """A Rust OscFeedbackModel made by QML (OSC's Module Setup Feedback section), with
    the old model's calling style: `property(name)`, the signals and the slots through
    QML expressions."""

    def __init__(self, backend: object | None = None) -> None:
        from gremlin.ui import rust_install

        rust_install.install_osc_feedback(backend)
        self._made = rust_models.Made("OscFeedbackModel")
        self.m: QtCore.QObject = self._made.m

    def property(self, name: str) -> object:
        return self.m.property(name)

    def deleteLater(self) -> None:  # noqa: N802
        self.m.deleteLater()

    def __getattr__(self, name: str) -> Any:  # noqa: ANN401
        if name == "changed" or name.endswith("Changed"):
            return _Signal(self.m, f"{name}()")
        if name.startswith("_"):
            raise AttributeError(name)

        def call(*args: object) -> object:
            text = ", ".join(json.dumps(a) for a in args)
            return self._made.run(f"m.{name}({text})")

        return call
