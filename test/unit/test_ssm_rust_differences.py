# -*- coding: utf-8; -*-
# SPDX-License-Identifier: GPL-3.0-only

"""Screen Saver Mode's Rust model against what the Python model did (12; the
differences the port introduced, closed 2026-12-11): the core's press and
activity listeners, configChanged and device_change_event take effect at once,
the Last time away row reads the trace and the local time each time it is
read, and the failures are logged as Python logged them (traceback, slot,
order). The core and the checks are stand-ins; no real device is touched."""

from __future__ import annotations

import logging
import pathlib
import sys
from types import SimpleNamespace

import pytest
import rust_models  # pyright: ignore[reportMissingImports]  (test/)
import rust_screen_saver  # pyright: ignore[reportMissingImports]  (test/)

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))

import ssm_ui_fakes  # noqa: E402


@pytest.fixture
def fakes(qapp: object, monkeypatch: pytest.MonkeyPatch):  # noqa: ANN201
    from gremlin.config import Configuration
    from gremlin.ui import screen_saver_mode_model as m

    manager, calls = ssm_ui_fakes.install(monkeypatch)
    calls.input_devices = list(ssm_ui_fakes.INPUT_DEVICES)
    m.register_options()
    cfg = Configuration()
    before = {n: cfg.value(m.SECTION, m.GROUP, n) for n in m.NAMES}
    for name, value in (
        (m.ENABLED, False),
        (m.DEVICES, []),
        (m.WAKE_PC, []),
    ):
        cfg.set(m.SECTION, m.GROUP, name, value)
    monkeypatch.setattr(m, "_helper_refused", False)
    monkeypatch.setattr(m, "_helper_starting", False)
    monkeypatch.setattr(m, "_off_timer_on", None)
    monkeypatch.setattr(m, "_ignored", {"programs": [], "system": []})
    made: list = []

    def model():  # noqa: ANN202
        obj = rust_screen_saver.ScreenSaverModeModel()
        made.append(obj)
        return obj

    yield manager, model, m, calls

    for obj in made:
        obj.setOpen(False)
        obj.delete()
    for n, v in before.items():
        cfg.set(m.SECTION, m.GROUP, n, v)


def _open_wake(ssm) -> None:  # noqa: ANN001
    ssm.setOpen(True)
    ssm.wakeTabOpen(True)
    rust_models.settle(60)


def test_a_press_takes_effect_at_once(fakes: tuple) -> None:
    manager, model, _m, _calls = fakes
    ssm = model()
    _open_wake(ssm)
    device = ssm_ui_fakes.INPUT_DEVICES[0].physical_id
    assert [r["ticked"] for r in ssm.property("wakeRows")] == [False, False]
    manager.press(device, "keyboard")
    # No event loop run between the press and the read: Python ticked the row inside
    # the listener call.
    rows = {r["id"]: r for r in ssm.property("wakeRows")}
    assert rows[device]["ticked"] is True
    # Any input lights the row at once too (S33).
    other = ssm_ui_fakes.INPUT_DEVICES[1].physical_id
    manager.activity(other)
    rows = {r["id"]: r for r in ssm.property("wakeRows")}
    assert rows[other]["inUse"] is True


def test_config_changed_takes_effect_at_once(fakes: tuple) -> None:
    from gremlin.config import Configuration
    from gremlin.signal import signal

    _manager, model, m, _calls = fakes
    ssm = model()
    assert ssm.property("devices") == []
    row = {
        "key": "k1",
        "name": "Pad",
        "instance_ids": ["HID\\VID_1&PID_2\\1"],
        "rate": 5.0,
        "choice": "automatic",
        "virtual": False,
        "last_seen": "2026-12-11T10:00:00",
    }
    Configuration().set(m.SECTION, m.GROUP, m.DEVICES, [row])
    signal.configChanged.emit()
    assert [d["key"] for d in ssm.property("devices")] == ["k1"]


def test_device_change_event_takes_effect_at_once(fakes: tuple) -> None:
    from gremlin import event_handler

    _manager, model, _m, calls = fakes
    ssm = model()
    _open_wake(ssm)
    assert ssm._reading_inputs is False
    reads = len(calls.input_reads)
    event_handler.EventListener().device_change_event.emit()
    assert ssm._reading_inputs is True
    rust_models.settle(60)
    assert len(calls.input_reads) == reads + 1


def test_last_time_away_reads_the_trace_and_time_each_time_the_row_is_read(
    fakes: tuple, monkeypatch: pytest.MonkeyPatch
) -> None:
    from gremlin import trace

    manager, model, m, _calls = fakes
    ssm = model()
    ssm.setEnabled(True)
    reads: list[str] = []
    monkeypatch.setattr(
        trace, "recent_lines", lambda: reads.append("lines") or [], raising=False
    )
    monkeypatch.setattr(m, "_second_of_day", lambda t: reads.append("second") or 0)
    manager.extra = {
        "last_away": {
            "off_s": 90.0,
            "wakes": 1,
            "start": 100.0,
            "end": 190.0,
            "devices_off": 0,
            "devices_back": 0,
        }
    }
    ssm.refreshStatus()
    assert reads == [], "the status read does not build the row"
    ssm.property("statusRows")
    ssm.property("statusRows")
    assert reads == ["lines", "second", "second"] * 2


def _failing_set(m, monkeypatch: pytest.MonkeyPatch, only: str | None = None) -> None:  # noqa: ANN001
    real = m._set

    def fail(name: str, value: object) -> None:
        if only is None or name == only:
            raise OSError("disk full")
        real(name, value)

    monkeypatch.setattr(m, "_set", fail)


def test_a_failed_wake_save_is_logged_with_its_traceback(
    fakes: tuple, monkeypatch: pytest.MonkeyPatch, caplog: pytest.LogCaptureFixture
) -> None:
    manager, model, m, _calls = fakes
    ssm = model()
    _open_wake(ssm)
    _failing_set(m, monkeypatch, only=m.WAKE_PC)
    with caplog.at_level(logging.WARNING, logger="system"):
        manager.press(ssm_ui_fakes.INPUT_DEVICES[0].physical_id, "keyboard")
    records = [
        r
        for r in caplog.records
        if r.getMessage() == "Screen Saver Mode: the Wake PC list could not be saved"
    ]
    assert len(records) == 1
    assert records[0].levelno == logging.ERROR
    assert records[0].name == "system"
    assert records[0].exc_info is not None
    assert records[0].exc_info[0] is OSError


def test_a_failed_save_of_a_setting_is_logged_and_does_not_raise(
    fakes: tuple, monkeypatch: pytest.MonkeyPatch, caplog: pytest.LogCaptureFixture
) -> None:
    _manager, model, m, _calls = fakes
    ssm = model()
    _failing_set(m, monkeypatch)
    with caplog.at_level(logging.WARNING, logger="system"):
        ssm.setEnabled(True)
        assert ssm.setSaverWaitText("2") is False
    texts = [r.getMessage() for r in caplog.records if r.levelno == logging.ERROR]
    assert "setEnabled raised: OSError: disk full" in texts
    assert "setSaverWaitText raised: OSError: disk full" in texts
    assert ssm.property("enabled") is False


def test_a_thread_that_cannot_start_is_logged_with_a_traceback(
    qapp: object, caplog: pytest.LogCaptureFixture
) -> None:
    from gremlin.ui import rust_install

    with caplog.at_level(logging.ERROR, logger="system"):
        rust_install._ScreenSaverBackend.log_exception(
            "Screen Saver Mode: Screen Saver Mode devices could not start",
            "RuntimeError: can't start new thread",
        )
    (record,) = caplog.records
    assert record.getMessage().endswith("devices could not start")
    assert record.exc_info is not None and record.exc_info[0] is RuntimeError
    assert str(record.exc_info[1]) == "can't start new thread"


def _program(**fields: object) -> SimpleNamespace:
    return SimpleNamespace(
        name="x.exe", path="", kinds=["DISPLAY"], ignored=False, kind="PROCESS",
        detail="", also_awake=False, **fields,
    )  # fmt: skip


def test_rows_that_cannot_be_built_are_not_couldnt_be_listed(
    fakes: tuple, monkeypatch: pytest.MonkeyPatch
) -> None:
    from gremlin import power_requests
    from gremlin.ui import rust_install

    _manager, _model, _m, _calls = fakes
    backend = rust_install._ScreenSaverBackend

    class Bad:
        name = "x.exe"
        kinds = None

        @property
        def path(self) -> str:
            raise ValueError("bad row")

    monkeypatch.setattr(
        power_requests,
        "list_requests",
        lambda: SimpleNamespace(ok=True, programs=[Bad()]),
    )
    monkeypatch.setattr(power_requests, "split", lambda rows: (list(rows), []))
    # Python built the rows in the result slot, after the thread: the slot raised.
    assert backend.list_requests("programs") == ("raised", "ValueError: bad row", [])
    # A failure of the check itself is still "couldn't be listed".

    def boom(rows: list) -> tuple:
        raise RuntimeError("split broke")

    monkeypatch.setattr(power_requests, "split", boom)
    what, text, rows = backend.list_requests("programs")
    assert (what, rows) == ("message", [])
    assert text == "The programs couldn't be listed: split broke"


def test_the_wake_tab_looks_up_the_manager_before_its_trace_line(
    fakes: tuple, monkeypatch: pytest.MonkeyPatch, caplog: pytest.LogCaptureFixture
) -> None:
    _manager, model, m, _calls = fakes
    ssm = model()
    order: list[str] = []
    monkeypatch.setattr(m, "_trace", lambda text: order.append(f"trace: {text}"))

    class Listener(logging.Handler):
        def emit(self, record: logging.LogRecord) -> None:
            order.append(f"log: {record.getMessage()}")

    handler = Listener(logging.ERROR)
    logging.getLogger("system").addHandler(handler)
    try:

        def missing() -> object:
            raise RuntimeError("no core")

        monkeypatch.setattr(m, "_core", missing)
        ssm.wakeTabOpen(True)
    finally:
        logging.getLogger("system").removeHandler(handler)
    wanted = [
        "log: Screen Saver Mode: no manager for Wake PC",
        "trace: Wake PC tab opened",
    ]
    assert [o for o in order if o in wanted] == wanted
