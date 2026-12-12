# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""10 Device Library: the Rust model (native/crates/ui device_library_model.rs)
does what the Python model did at the same moment: refreshes at once on a
name or device change and says History's Clear at once, sends busyChanged
before the list is read again, logs a slot's raise as PySide printed it, lists
its background work in gremlin.threads, and runs its timers on the clock the
tests step (over device_library_LU_fake_smoke.py's stand-in Library)."""

from __future__ import annotations

import importlib.util
import logging
import pathlib
import threading
from collections.abc import Iterator

import pytest
from pytestqt.qtbot import QtBot
from rust_device_library import (  # pyright: ignore[reportMissingImports]  (test/)
    DeviceLibraryModel,
    settle,
)

from gremlin import rust_ui, threads
from gremlin.signal import signal
from gremlin.ui import rust_install

_HERE = pathlib.Path(__file__).parent
_spec = importlib.util.spec_from_file_location(
    "device_library_LU_fake_smoke", _HERE / "device_library_LU_fake_smoke.py"
)
assert _spec and _spec.loader
fake_mod = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(fake_mod)


class _Lines(logging.Handler):
    def __init__(self) -> None:
        super().__init__(logging.DEBUG)
        self.lines: list[str] = []

    def emit(self, record: logging.LogRecord) -> None:
        self.lines.append(record.getMessage())


@pytest.fixture
def lines() -> Iterator[list[str]]:
    handler = _Lines()
    logger = logging.getLogger("system")
    logger.addHandler(handler)
    try:
        yield handler.lines
    finally:
        logger.removeHandler(handler)


@pytest.fixture
def lib() -> object:
    return fake_mod.FakeLibrary()


@pytest.fixture
def model(qtbot: QtBot, lib: object) -> DeviceLibraryModel:
    m = DeviceLibraryModel(api=lib.api(), watch_devices=False)  # type: ignore[attr-defined]
    m.refresh()
    qtbot.waitUntil(lambda: "Library:" in m.statusText, timeout=5000)
    return m


def test_a_name_change_refreshes_the_list_at_once(
    model: DeviceLibraryModel, lib: object
) -> None:
    lib.devs[0]["name"] = "Renamed elsewhere"  # type: ignore[attr-defined]
    signal.deviceNamesChanged.emit()
    # No event loop turn: read at once, as the Python model's connection did.
    assert model.rows[0]["name"] == "Renamed elsewhere"


def test_a_rename_that_tells_names_changed_refreshes_at_its_end(
    model: DeviceLibraryModel, lib: object, lines: list[str]
) -> None:
    real = lib.rename  # type: ignore[attr-defined]

    def rename(key: str, name: str) -> dict:
        out = real(key, name)
        # The owner tells the hub while the model is part way through its step.
        signal.deviceNamesChanged.emit()
        return out

    lib.rename = rename  # type: ignore[attr-defined]
    results: list[dict] = []
    model.result.connect(results.append)
    assert model.rename("dev-00000001", "Throttle")
    assert model.rows[0]["name"] == "Throttle"
    assert results[-1]["op"] == "rename" and results[-1]["ok"]
    assert not [line for line in lines if "came back" in line]


def test_a_name_change_inside_another_models_call_refreshes_it_safely(
    model: DeviceLibraryModel, lib: object
) -> None:
    # Model `other` renames; its owner tells the hub during that call. `model` (and the
    # app's own) refresh at once, from Python code a Rust call started: PySide let the
    # GIL go in between, and the Rust side takes it back before calling Python.
    other_lib = fake_mod.FakeLibrary()
    other = DeviceLibraryModel(api=other_lib.api(), watch_devices=False)
    other.refresh()
    real = other_lib.rename

    def rename(key: str, name: str) -> dict:
        out = real(key, name)
        lib.devs[0]["name"] = "Seen at once"  # type: ignore[attr-defined]
        signal.deviceNamesChanged.emit()
        return out

    other_lib.rename = rename
    assert other.rename("dev-00000001", "Throttle")
    assert model.rows[0]["name"] == "Seen at once"
    assert other.rows[0]["name"] == "Throttle"


def test_history_clear_says_so_at_once(model: DeviceLibraryModel) -> None:
    told: list[int] = []
    model.stepsChanged.connect(lambda: told.append(1))
    rust_install._library_history_cleared()  # noqa: SLF001
    assert told == [1]
    assert model.undoText == ""


def test_busy_off_is_sent_before_the_list_is_read_again(
    qtbot: QtBot, model: DeviceLibraryModel
) -> None:
    seen: list[tuple[bool, bool]] = []

    def on_busy() -> None:
        keys = [r["key"] for r in model.rows]
        seen.append((model.busy, "set-00000006" in keys))

    model.setAllOpen(True)
    assert any(r["key"] == "set-00000006" for r in model.rows)
    model.busyChanged.connect(on_busy)
    with qtbot.waitSignal(model.result, timeout=5000):
        assert model.deleteItem("set-00000006")
    # Python's _finish: busy went off before refresh(): the handler still saw the row.
    assert seen == [(True, True), (False, True)]
    assert all(r["key"] != "set-00000006" for r in model.rows)


def test_a_slot_that_python_let_raise_logs_its_exception(
    model: DeviceLibraryModel, lines: list[str], lib: object
) -> None:
    assert model.setSettings({"keep": "abc"}) == 0
    assert model.changeOutput("dev-00000001", {"x": 2}, False, []) == 0
    assert model.exportSetup("set-00000001", "file:///C:/") == 0
    settle(50)
    assert (
        "setSettings raised: ValueError: invalid literal for int() with base 10: 'abc'"
        in lines
    )
    assert (
        "changeOutput raised: ValueError: invalid literal for int() with base 10: 'x'"
        in lines
    )
    assert (
        "exportSetup raised: ValueError: WindowsPath('C:/') has an empty name" in lines
    )
    assert not model.busy
    assert not [c for c in lib.calls if c[0] in ("set_settings", "change_output")]  # type: ignore[attr-defined]


def test_background_work_is_listed_while_it_runs(
    qtbot: QtBot, model: DeviceLibraryModel, lib: object
) -> None:
    gate = threading.Event()
    real = lib.saved_profiles_using  # type: ignore[attr-defined]

    def slow(guids: list[str], open_path: str = "") -> list[dict]:
        gate.wait(5)
        return real(guids, open_path)

    lib.saved_profiles_using = slow  # type: ignore[attr-defined]
    try:
        assert model.profilesUsing(["{AAAA-0001}"])
        name = threads.PREFIX + "Device Library profiles"
        qtbot.waitUntil(lambda: name in threads.running(), timeout=5000)
    finally:
        gate.set()
    qtbot.waitUntil(lambda: name not in threads.running(), timeout=5000)


def test_the_settle_timer_runs_on_the_clock_the_test_steps(
    model: DeviceLibraryModel,
) -> None:
    module = rust_ui.load()
    module.device_library_use_virtual_clock(True)
    try:
        results: list[dict] = []
        model.result.connect(results.append)
        for _ in range(3):
            model.planCopy("set-00000001", "dev-00000002", ["setup"], [], [])
            module.device_library_step_clock(100)
            settle(30)
        assert not results, "the ticks have not settled"
        module.device_library_step_clock(60)
        settle(50)
        plans = [r for r in results if r["op"] == "planCopy"]
        assert len(plans) == 1 and plans[0]["ticket"] == 3
        assert not model.planning
    finally:
        module.device_library_use_virtual_clock(False)
