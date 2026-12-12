# -*- coding: utf-8; -*-
# SPDX-License-Identifier: GPL-3.0-only

"""Test helper: the Drivers window's Rust model (DriversModel, Gremlin.Backend,
native/crates/ui source drivers_model.rs) made the way the QML windows
make it, over a fake Python backend (the same methods as
gremlin.ui.rust_install._DriversBackend). Nothing real is touched: no registry,
no vJoyConfig, no elevation and no Windows restart.

`DriversModel(...)` takes the arguments the old Python model took
(`status_source`, `app`, `launcher`, `vjoy_reader`, `busy_reader`,
`lost_reader`, `restarter`, `temp_dir`, `poll_ms`) so a test reads as before;
properties and slots go through QML expressions (see rust_models.py) and
`finished` / `changed` / `inUseRead` connect like signals. The job, results
and pending files are real files; the window's reads of vJoy run inline and
the results file is polled every `poll_ms`."""

from __future__ import annotations

import json
from collections.abc import Callable
from pathlib import Path
from typing import Any

import rust_models  # pyright: ignore[reportMissingImports]  (test/)
from PySide6 import QtCore

PROPERTIES = frozenset(
    {
        "rows",
        "presets",
        "vjoyPreset",
        "vjoyDevices",
        "addPreview",
        "vjoyLost",
        "vjoyAxes",
        "vjoyCurrent",
        "vjoyInUse",
        "runActive",
        "vjoyEdited",
        "vjoyWarning",
        "busy",
        "progress",
        "results",
        "restartNeeded",
        "pendingHidHide",
        "pendingVersion",
    }
)


class FakeBackend:
    """The methods gremlin_ui.set_drivers_backend takes, over callables."""

    def __init__(
        self,
        *,
        status_source: Callable[[], list],
        app: Callable[[], Path | None],
        launcher: Callable[[str, str], Any],
        vjoy_reader: Callable[[], list] | None,
        busy_reader: Callable[[], list] | None,
        lost_path: Path | None,
        restarter: Callable[[], None] | None,
        temp_dir: Path,
    ) -> None:
        self._status_source = status_source
        self._app = app
        self._launcher = launcher
        self._vjoy_reader = vjoy_reader
        self._busy_reader = busy_reader
        self._lost_path = lost_path
        self._restarter = restarter
        self._temp_dir = temp_dir

    def installed_versions(self) -> list[tuple[str, str]]:
        return [(s.key, s.installed) for s in self._status_source()]

    def app_dir(self) -> str | None:
        app = self._app()
        return str(app) if app else None

    def temp_dir(self) -> str:
        return str(self._temp_dir)

    def lost_path(self) -> str:
        if self._lost_path is not None:
            return str(self._lost_path)
        from gremlin import drivers

        return str(drivers.lost_path())

    def vjoy_devices(self) -> list[tuple[int, list[str], int, int]]:
        found = self._vjoy_reader() if self._vjoy_reader else []
        return [(d.id, list(d.axes), d.buttons, d.hats) for d in found or []]

    def busy_ids(self) -> list[int]:
        return [int(i) for i in (self._busy_reader() if self._busy_reader else [])]

    def launch(self, file: str, params: str) -> object:
        return self._launcher(file, params)

    def restart(self) -> None:
        if self._restarter is not None:
            self._restarter()


class _NoTimer:
    """The old model's poll timer; the Rust model's poll chain ends with the run."""

    def stop(self) -> None:
        return None


class _Signal:
    def __init__(self, model: QtCore.QObject, signature: str) -> None:
        self._model = model
        self._signature = signature

    def connect(self, slot: Callable[[], None]) -> None:
        QtCore.QObject.connect(self._model, QtCore.SIGNAL(self._signature), slot)


class DriversModel:
    """A Rust DriversModel made by QML, with the old model's calling style."""

    def __init__(
        self,
        *,
        status_source: Callable[[], list],
        app: Callable[[], Path | None],
        launcher: Callable[[str, str], Any],
        temp_dir: Path | None = None,
        vjoy_reader: Callable[[], list] | None = None,
        busy_reader: Callable[[], list] | None = None,
        lost_path: Path | None = None,
        lost_reader: Callable[[], list] | None = None,
        restarter: Callable[[], None] | None = None,
        poll_ms: int = 5,
        inline_reads: bool = True,
        **ignored: object,
    ) -> None:
        """`results_reader`, `background`, `lost_pruner` and `monotonic` of the
        old model are accepted and ignored: the Rust model reads the results
        file itself, reads on its own worker (or inline for a test) and uses
        the program's clock."""
        import tempfile

        from gremlin.ui import rust_install

        if temp_dir is None:
            temp_dir = Path(tempfile.mkdtemp(prefix="gremlin-drivers-test-"))
        from gremlin import drivers

        if lost_path is None and lost_reader is not drivers.read_lost:
            # A test's own readers mean its own lost devices (none unless it names
            # some), in a file of its own; drivers.read_lost means the real file,
            # which the helper writes (the end-to-end tests).
            lost_path = Path(temp_dir) / "vjoy_lost.json"
            if lost_reader is not None:
                drivers.write_lost(list(lost_reader()), lost_path)

        backend = FakeBackend(
            status_source=status_source,
            app=app,
            launcher=launcher,
            vjoy_reader=vjoy_reader,
            busy_reader=busy_reader,
            lost_path=lost_path,
            restarter=restarter,
            temp_dir=temp_dir,
        )
        rust_install.install_drivers(backend)
        from gremlin import rust_ui

        rust_ui.load().set_drivers_test_hooks(poll_ms, inline_reads)
        object.__setattr__(self, "_made", rust_models.Made("DriversModel"))
        object.__setattr__(self, "m", self._made.m)
        object.__setattr__(self, "backend", backend)
        object.__setattr__(self, "_launcher", launcher)
        object.__setattr__(self, "_timer", _NoTimer())
        rust_models.settle(20)

    def __getattr__(self, name: str) -> Any:  # noqa: ANN401
        if name in ("changed", "finished", "inUseRead"):
            return _Signal(self.m, f"{name}()")
        if name in PROPERTIES:
            return self._made.run(f"m.{name}")
        if name.startswith("_"):
            raise AttributeError(name)

        def call(*args: object) -> object:
            text = ", ".join(json.dumps(a) for a in args)
            return self._made.run(f"m.{name}({text})")

        return call

    def __setattr__(self, name: str, value: object) -> None:
        if name == "runActive":
            self._made.run(f"m.runActive = {json.dumps(bool(value))}")
            rust_models.settle(20)
            return
        object.__setattr__(self, name, value)
