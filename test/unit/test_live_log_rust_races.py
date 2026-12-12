# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""The Live Log Reader's, Save Diagnostics' and red debug mode's Rust models
(native/crates/ui live_debug_model.rs, diagnostics_model.rs, trace_model.rs,
debug_mode_model.rs) where threads and closing windows meet, made
deterministic: Live lines arriving after the Debug view has gone, a zip
finishing after its window closed, and the trace owner's change notices from
the Qt thread (at once, as Python's signal did) and from another thread
(queued to the Qt thread, dropped for a model already deleted)."""

from __future__ import annotations

import threading

import pytest
import rust_live_log  # pyright: ignore[reportMissingImports]  (test/)
import rust_models  # pyright: ignore[reportMissingImports]  (test/)
import shiboken6
from PySide6 import QtCore, QtQml

from gremlin import rust_ui

WAIT_S = 10.0


def _on_thread(fn: object) -> None:
    """Runs fn on a plain worker thread and waits for it (bounded)."""
    done = threading.Event()

    def run() -> None:
        try:
            fn()  # type: ignore[operator]
        finally:
            done.set()

    threading.Thread(target=run, name="h16-race").start()
    assert done.wait(WAIT_S)


def test_live_lines_after_the_view_has_gone_log_python_s_raise(
    caplog: pytest.LogCaptureFixture,
) -> None:
    feed: list[tuple[int, str, str, int]] = []
    rust_live_log.install(log={
        "logging_on": lambda: True, "start_empty": lambda: True,
        "feed_last_seq": lambda: 0, "feed_start": lambda: None,
        "feed_stop": lambda: None, "hms": lambda: "12:00:00",
        "feed_entries_after": lambda seq: [e for e in feed if e[3] > seq],
    })
    rust_models.app()
    engine = QtQml.QQmlEngine()
    component = QtQml.QQmlComponent(engine)
    component.setData(
        b"import QtQuick\nimport Gremlin.Backend\n"
        b"Item { property QtObject log: DebugLog {}\n"
        b"  property QtObject view: TextEdit { textFormat: TextEdit.RichText } }",
        QtCore.QUrl(),
    )
    root = component.create()
    assert root is not None, [e.toString() for e in component.errors()]

    def run(code: str) -> object:
        value, _ = QtQml.QQmlExpression(
            QtQml.QQmlEngine.contextForObject(root), root, code
        ).evaluate()
        return value

    run("log.live = true")
    run("log.attachView(view.textDocument)")
    events: list[str] = []
    log = root.property("log")
    for name in ("changed", "appended"):
        QtCore.QObject.connect(
            log, QtCore.SIGNAL(f"{name}()"), lambda n=name: events.append(n)
        )
    # A line from another thread while the view is there: added to the view.
    _on_thread(lambda: feed.append((1, "System", "first", 1)))
    run("log.refresh()")
    assert events == ["appended"]
    # The window closes: the view goes first, then a line arrives.
    view = root.property("view")
    shiboken6.delete(view)
    rust_models.settle(20)
    _on_thread(lambda: feed.append((1, "System", "second", 2)))
    events.clear()
    caplog.clear()
    run("log.refresh()")
    # Python's textDocument() on the deleted view raised out of refresh: logged, nothing
    # written to the dead view and no signal.
    assert events == []
    assert (
        "Live Log Reader: refresh raised: RuntimeError: Internal C++ object "
        "(PySide6.QtQuick.QQuickTextDocument) already deleted."
    ) in caplog.messages
    run("log.live = false")


class _BlockedSave:
    def __init__(self) -> None:
        self.entered = threading.Event()
        self.release = threading.Event()
        self.done = threading.Event()

    def __call__(self, plan: object, dest: str) -> tuple[bool, str]:
        self.entered.set()
        self.release.wait(WAIT_S)  # bounded
        self.done.set()
        return True, f"Diagnostics saved to {dest}."


def test_a_zip_finishing_after_its_window_closed_is_dropped(tmp_path: object) -> None:
    save = _BlockedSave()
    diag = rust_live_log.Model("Diagnostics", diagnostics={
        "collect": lambda include: object(), "save": save,
    })
    told: list[bool] = []
    diag.signal("saved(bool,QString)").connect(lambda ok, _m: told.append(ok))
    assert diag.saveAsync(f"file:///{tmp_path}/x.zip", False)
    assert save.entered.wait(WAIT_S)
    diag.delete()  # the window closed while the zip is written
    save.release.set()
    assert save.done.wait(WAIT_S)
    rust_models.settle(100)
    assert told == []  # nobody left to tell, and no crash


def test_a_second_window_finishes_its_own_zip(tmp_path: object) -> None:
    save = _BlockedSave()
    save.release.set()
    diag = rust_live_log.Model("Diagnostics", diagnostics={
        "collect": lambda include: object(), "save": save,
    })
    told: list[tuple[bool, str, bool]] = []
    diag.signal("saved(bool,QString)").connect(
        lambda ok, msg: told.append(
            (ok, msg, threading.current_thread() is threading.main_thread())
        )
    )
    assert diag.saveAsync(f"file:///{tmp_path}/y", False)
    for _ in range(50):
        if told:
            break
        rust_models.settle(20)
    assert told and told[0][0] and told[0][1].endswith("y.zip.") and told[0][2]
    assert not diag.busy


def test_trace_notices_are_direct_on_the_qt_thread_and_queued_from_another() -> None:
    state = {"on": False}
    switch = rust_live_log.Model("TraceSwitch", trace_backend={
        "enabled": lambda: state["on"], "connected_devices": lambda: [],
    })
    told: list[bool] = []
    switch.signal("changed").connect(
        lambda: told.append(threading.current_thread() is threading.main_thread())
    )
    module = rust_ui.load()
    module.trace_changed()  # on the Qt thread: at once, like Python's emit
    assert told == [True]
    _on_thread(module.trace_changed)  # another thread: queued
    assert told == [True]
    rust_models.settle(50)
    assert told == [True, True]


def test_a_queued_trace_notice_for_a_deleted_view_is_dropped() -> None:
    view = rust_live_log.Model(
        "TraceView", trace_backend={"connected_devices": lambda: []}
    )
    module = rust_ui.load()
    _on_thread(module.trace_changed)
    view.delete()  # the window closed before the notice arrived
    rust_models.settle(50)  # no crash: Qt drops the queued call


def test_debug_mode_notice_from_another_thread_is_queued() -> None:
    mode = rust_live_log.Model("DebugMode", debug_mode={
        "feed_active": lambda: False, "tracing": lambda: False,
        "saved_level": lambda: None,
    })
    told: list[int] = []
    mode.signal("activeChanged").connect(lambda: told.append(1))
    module = rust_ui.load()
    _on_thread(module.debug_mode_changed)
    assert told == []
    rust_models.settle(50)
    assert told == [1]
    assert mode.active is False
