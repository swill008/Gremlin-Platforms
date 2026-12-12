# -*- coding: utf-8; -*-
# SPDX-License-Identifier: GPL-3.0-only

"""Test helper: the Export / Import Device window's Rust model (DevicePackModel,
Gremlin.Backend, native/crates/ui source device_pack_model.rs) made the way
DialogDevicePack.qml makes it, over the real Python owners
(gremlin.ui.rust_install._DevicePackBackend over the module store and
gremlin.device_pack). `DevicePackModel()` reads like the HardwareProfile pack
slots it replaced: `hw.exportPack(name, url, options)` and the other slots go
through QML expressions (see rust_models.py); `hw.packExporting` is the
property; `hw.wait_exported()` waits for the `packExported` signal and gives
its text."""

from __future__ import annotations

import json
import threading
import time
from typing import Any

import rust_models  # pyright: ignore[reportMissingImports]  (test/)
from PySide6 import QtCore


class DevicePackModel:
    """A Rust DevicePackModel made by QML, with the old model's calling style."""

    def __init__(self, backend: object | None = None) -> None:
        from gremlin.ui import rust_install

        rust_install.install_device_pack(backend)
        self._made = rust_models.Made("DevicePackModel")
        self.m: QtCore.QObject = self._made.m
        self.exported: list[str] = []
        # The thread each `packExported` arrived on, and `packExporting` at each
        # `packExportingChanged`.
        self.exported_on: list[threading.Thread] = []
        self.changes: list[bool] = []

        def arrived(text: str) -> None:
            self.exported.append(text)
            self.exported_on.append(threading.current_thread())

        QtCore.QObject.connect(
            self.m, QtCore.SIGNAL("packExported(QString)"), arrived
        )
        QtCore.QObject.connect(
            self.m,
            QtCore.SIGNAL("packExportingChanged()"),
            lambda: self.changes.append(self.packExporting),
        )

    def deleteLater(self) -> None:  # noqa: N802
        self.m.deleteLater()

    @property
    def packExporting(self) -> bool:  # noqa: N802
        return bool(self.m.property("packExporting"))

    def wait_exported(self, timeout: float = 10.0) -> str:
        """The next `packExported` text (the event loop runs meanwhile)."""
        end = time.monotonic() + timeout
        while not self.exported:
            rust_models.settle(20)
            if time.monotonic() > end:
                raise TimeoutError("packExported did not arrive")
        return self.exported.pop(0)

    def __getattr__(self, name: str) -> Any:  # noqa: ANN401
        if name.startswith("_"):
            raise AttributeError(name)

        def call(*args: object) -> object:
            literal = ", ".join(json.dumps(a) for a in args)
            return self._made.run(f"m.{name}({literal})")

        return call
