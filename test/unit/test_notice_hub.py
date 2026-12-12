# -*- coding: utf-8; -*-
# SPDX-License-Identifier: GPL-3.0-only

"""J1-B: `gremlin.signal` joined to the Rust notice hub (gremlin_ui
facade/notices.rs, D-RUST-J-HANDOVER). Python's slots must be called exactly
as before: the same order, threads and queueing (the golden below is what the
program's PySide does today, and it is checked before and after the hub is
joined). On top, each emit reaches the hub's Rust subscribers once, a Rust
owner's notice reaches Python's slots once, and nothing is echoed back.

The hub is one per process and stays joined, so the checks run in a child
process."""

from __future__ import annotations

import json
import os
import sys
from pathlib import Path

import pytest

_REPO = Path(__file__).resolve().parents[2]

_CHILD = r"""
import json
import sys
import threading

REPO = sys.argv[1]
sys.path[:0] = [REPO, REPO + "/test"]

import rust_models
from PySide6 import QtCore, QtQml

from gremlin import signal as signal_module

app = rust_models.app()
hub = signal_module.signal
out = {}
log = []


def here():
    return threading.current_thread().name


class Receiver(QtCore.QObject):
    poke = QtCore.Signal()

    def method(self, *args):
        log.append(["method", here(), list(args)])


def settle():
    for _ in range(5):
        app.processEvents()


def worker(target):
    thread = threading.Thread(target=target, name="worker")
    thread.start()
    thread.join(10)
    assert not thread.is_alive()


def python_slots():
    # One of each kind of slot the program connects, on one signal.
    receiver = Receiver()
    receiver.poke.connect(lambda: log.append(["via-signal", here(), []]))

    def function(*args):
        log.append(["function", here(), list(args)])

    def boom(*args):
        log.append(["boom", here(), list(args)])
        raise ValueError("slot error")

    slots = [
        receiver.method,
        function,
        lambda *a: log.append(["lambda", here(), list(a)]),
        boom,
        receiver.poke,
    ]
    return receiver, slots


def golden():
    result = {}
    for name, args in (("profileChanged", ()), ("modeRenamed", ("Old", "New"))):
        sig = getattr(hub, name)
        receiver, slots = python_slots()
        for slot in slots:
            sig.connect(slot)
        log.clear()
        sig.emit(*args)
        result[name + ":main"] = list(log)
        log.clear()
        worker(lambda: sig.emit(*args))
        result[name + ":worker-before-loop"] = list(log)
        settle()
        result[name + ":worker-after-loop"] = list(log)
        log.clear()
        for slot in slots:
            sig.disconnect(slot)
    # A queued call posted before disconnect() is still made.
    receiver = Receiver()
    hub.configChanged.connect(receiver.method)
    worker(hub.configChanged.emit)
    hub.configChanged.disconnect(receiver.method)
    settle()
    result["disconnect-after-post"] = list(log)
    log.clear()
    return result


out["golden_before"] = golden()

signal_module.attach_hub()
import gremlin.rust_ui

ui = gremlin.rust_ui.load()
signal_module.attach_hub()  # a second join changes nothing
out["golden_after"] = golden()

# Python emits reach Rust subscribers once, each by its delivery.
ids = [
    ui.notice_test_subscribe("profileChanged", kind, "rust-" + kind)
    for kind in ("auto", "direct", "queued")
]
ui.notice_test_take()
seen_by_python = []


def peek():
    seen_by_python.append([row[0] for row in ui.notice_test_take()])


hub.profileChanged.connect(peek)
hub.profileChanged.emit()
hub.profileChanged.disconnect(peek)
out["py_main_at_once"] = seen_by_python[-1]
settle()
out["py_main_after_loop"] = ui.notice_test_take()
worker(hub.profileChanged.emit)
out["py_worker_before_loop"] = ui.notice_test_take()
settle()
out["py_worker_after_loop"] = ui.notice_test_take()
for id_ in ids:
    ui.notice_test_unsubscribe(id_)

# A Rust owner's notice reaches Python's slots once, on the main thread, and is
# not echoed back to the Rust subscribers.
rust_id = ui.notice_test_subscribe("modeRenamed", "auto", "rust")
py_heard = []
hub.modeRenamed.connect(lambda old, new: py_heard.append([old, new, here()]))
ui.notice_test_take()
assert ui.notice_test_send("modeRenamed", ("A", "B"))
out["rust_main_python"] = list(py_heard)
out["rust_main_rust"] = ui.notice_test_take()
py_heard.clear()
worker(lambda: ui.notice_test_send("modeRenamed", ("C", "D")))
out["rust_worker_python_before_loop"] = list(py_heard)
settle()
out["rust_worker_python_after_loop"] = list(py_heard)
out["rust_worker_rust"] = ui.notice_test_take()
ui.notice_test_unsubscribe(rust_id)

# A Python slot that emits again during a Rust notice: the nested emit is
# Python's and reaches Rust once; the Rust notice itself is not echoed.
nested_id = ui.notice_test_subscribe("actionsChanged", "auto", "rust")
depth = []


def again():
    if not depth:
        depth.append(1)
        hub.actionsChanged.emit()


hub.actionsChanged.connect(again)
ui.notice_test_take()
ui.notice_test_send("actionsChanged", ())
out["nested_rust"] = ui.notice_test_take()
hub.actionsChanged.disconnect(again)
ui.notice_test_unsubscribe(nested_id)

# The hub matches it: a queued Rust notice posted before the unsubscribe
# still arrives; one sent after does not.
gone = ui.notice_test_subscribe("configChanged", "queued", "gone")
ui.notice_test_take()
ui.notice_test_send("configChanged", ())
ui.notice_test_unsubscribe(gone)
settle()
ui.notice_test_send("configChanged", ())
settle()
out["unsubscribe_after_post"] = ui.notice_test_take()

# Every signal, both ways, with its arguments.
args_for = {
    "inputItemChanged": (7,),
    "setInputIndex": (2,),
    "modeRenamed": ("x", "y"),
    "modeDeleted": ("x",),
    "openOscModuleSetupAt": ("Feedback",),
    "showError": ("message", "details"),
    "showNotification": ("title", "text"),
}
names = [n for n, v in vars(type(hub)).items() if isinstance(v, QtCore.Signal)]
out["names"] = names
round_trip = {}
for name in names:
    args = args_for.get(name, ())
    sub = ui.notice_test_subscribe(name, "direct", "rust")
    heard = []

    def listen(*a, heard=heard):
        heard.append(list(a))

    getattr(hub, name).connect(listen)
    ui.notice_test_take()
    getattr(hub, name).emit(*args)
    from_python = ui.notice_test_take()
    ui.notice_test_send(name, args)
    from_rust_rust = ui.notice_test_take()
    round_trip[name] = [list(args), heard, from_python, from_rust_rust]
    getattr(hub, name).disconnect(listen)
    ui.notice_test_unsubscribe(sub)
out["round_trip"] = round_trip

# QML's emits (signal.openOscPage() in a page) are forwarded too.
qml_id = ui.notice_test_subscribe("openOscPage", "direct", "rust")
ui.notice_test_take()
engine = QtQml.QQmlEngine()
engine.rootContext().setContextProperty("signal", hub)
component = QtQml.QQmlComponent(engine)
component.setData(
    b"import QtQml\nQtObject { Component.onCompleted: signal.openOscPage() }",
    QtCore.QUrl(),
)
root = component.create()
assert root is not None, [e.toString() for e in component.errors()]
out["qml"] = ui.notice_test_take()
ui.notice_test_unsubscribe(qml_id)

# Program end: nothing more is sent from Rust; Python's slots still work.
closed_heard = []
hub.uiScaleChanged.connect(lambda: closed_heard.append("python"))
ui.notice_test_subscribe("uiScaleChanged", "queued", "rust")
ui.notice_test_send("uiScaleChanged", ())  # bridge at once, Rust queued
ui.notice_close()
settle()
out["close_rust"] = ui.notice_test_take()
ui.notice_test_send("uiScaleChanged", ())
hub.uiScaleChanged.emit()
settle()
out["close_python"] = closed_heard
out["close_rust_after"] = ui.notice_test_take()

print("CHILD-JSON " + json.dumps(out), flush=True)
"""

# What PySide does today for each kind of slot on gremlin.signal (a QObject's
# method, a plain function, a lambda, a slot that raises, another signal): all
# run on the main thread, in connection order, at once for an emit there and
# queued for an emit on another thread; a raising slot doesn't stop the rest.
_ORDER = ["method", "function", "lambda", "boom", "via-signal"]


def _golden_rows(args: list) -> list:
    return [
        [label, "MainThread", args if label != "via-signal" else []] for label in _ORDER
    ]


@pytest.fixture(scope="module")
def child(tmp_path_factory: pytest.TempPathFactory) -> dict:
    tmp = tmp_path_factory.mktemp("notice_hub")
    script = tmp / "child.py"
    script.write_text(_CHILD, encoding="utf-8")
    home = tmp / "home"
    home.mkdir()
    env = {
        **os.environ,
        "QT_QPA_PLATFORM": "offscreen",
        "USERPROFILE": str(home),
        "PYTHONUNBUFFERED": "1",
    }
    import proc_tree  # pyright: ignore[reportMissingImports]  (test/)

    done = proc_tree.run(
        [sys.executable, str(script), _REPO.as_posix()],
        cwd=_REPO,
        env=env,
        text=True,
        encoding="utf-8",
        errors="replace",
        timeout=90,
    )
    output = done.stdout + done.stderr
    assert done.returncode == 0, f"child exited {done.returncode:#x}\n{output}"
    lines = [x for x in done.stdout.splitlines() if x.startswith("CHILD-JSON ")]
    assert lines, output
    return json.loads(lines[-1][len("CHILD-JSON ") :])


def test_pysides_delivery_today_is_the_golden(child: dict) -> None:
    before = child["golden_before"]
    for name, args in (("profileChanged", []), ("modeRenamed", ["Old", "New"])):
        assert before[name + ":main"] == _golden_rows(args)
        assert before[name + ":worker-before-loop"] == []
        assert before[name + ":worker-after-loop"] == _golden_rows(args)


def test_a_queued_call_posted_before_a_removal_still_arrives(child: dict) -> None:
    assert child["golden_before"]["disconnect-after-post"] == [
        ["method", "MainThread", []]
    ]
    assert child["unsubscribe_after_post"] == [["gone", "configChanged", [], True]]


def test_joining_the_hub_changes_nothing_for_pythons_slots(child: dict) -> None:
    assert child["golden_after"] == child["golden_before"]


def test_a_python_emit_reaches_rust_subscribers_once_by_their_delivery(
    child: dict,
) -> None:
    # On the main thread: the forwarder is the first slot, so Auto and Direct
    # have run before Python's next slot; Queued waits for the event loop.
    assert child["py_main_at_once"] == ["rust-auto", "rust-direct"]
    assert [r[0] for r in child["py_main_after_loop"]] == ["rust-queued"]
    assert child["py_main_after_loop"][0][3] is True
    # From another thread: Direct on that thread, the others on the main one.
    before = child["py_worker_before_loop"]
    assert [(r[0], r[3]) for r in before] == [("rust-direct", False)]
    after = child["py_worker_after_loop"]
    assert [(r[0], r[3]) for r in after] == [("rust-auto", True), ("rust-queued", True)]


def test_a_rust_notice_reaches_python_once_and_is_not_echoed(child: dict) -> None:
    assert child["rust_main_python"] == [["A", "B", "MainThread"]]
    assert child["rust_main_rust"] == [["rust", "modeRenamed", ["A", "B"], True]]
    assert child["rust_worker_python_before_loop"] == []
    assert child["rust_worker_python_after_loop"] == [["C", "D", "MainThread"]]
    assert child["rust_worker_rust"] == [["rust", "modeRenamed", ["C", "D"], True]]


def test_a_python_emit_inside_a_rust_notice_is_forwarded_once(child: dict) -> None:
    rows = child["nested_rust"]
    assert [r[1] for r in rows] == ["actionsChanged", "actionsChanged"], rows


def test_every_signal_crosses_both_ways_with_its_arguments(child: dict) -> None:
    assert len(child["names"]) == 27
    for name, (args, heard, from_python, from_rust) in child["round_trip"].items():
        text = [str(a) for a in args]
        # Python's emit: Python's slot once, the Rust subscriber once.
        # The Rust send: the Rust subscriber once, Python's slot once more.
        assert heard == [args, args], name
        assert from_python == [["rust", name, text, True]], name
        assert from_rust == [["rust", name, text, True]], name


def test_a_qml_emit_is_forwarded(child: dict) -> None:
    assert child["qml"] == [["rust", "openOscPage", [], True]]


def test_after_close_rust_sends_nothing_and_python_still_works(child: dict) -> None:
    assert child["close_rust"] == []
    assert child["close_rust_after"] == []
    # The first send's bridge ran at once (before close); after close only
    # Python's own emit is heard.
    assert child["close_python"] == ["python", "python"]
