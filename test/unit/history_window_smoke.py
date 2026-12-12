# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""Off-screen run of the History window (test_history_window.py).

Two saves of a module file are made, then History opens filtered to that
device as Module Setup opens it: the list, a change before and after,
Restore Before through its confirm step, Show All, and the same change
picked again (read again). Prints RESULT
{json}.
"""

from __future__ import annotations

import copy
import importlib.util
import json
import sys
import time
from pathlib import Path

from smoke_exit import smoke_exit

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT))
sys.path.insert(0, str(ROOT / "test"))
spec = importlib.util.spec_from_file_location(
    "fake_hardware", ROOT / "test" / "fake_hardware.py"
)
fake_hardware = importlib.util.module_from_spec(spec)
spec.loader.exec_module(fake_hardware)
fake_hardware.install()

import gremlin.ui.update_model as um  # noqa: E402

um.startup = lambda *a, **k: None

from PySide6 import QtQml, QtQuick, QtTest  # noqa: E402
from qt_wait import wait_until  # noqa: E402  # pyright: ignore[reportMissingImports]

import joystick_gremlin  # noqa: E402
from gremlin import history  # noqa: E402
from gremlin.modules import module_file, store  # noqa: E402

app = joystick_gremlin.JoystickGremlinApp([sys.argv[0]])
win = app.main_window
shot = sys.argv[1] if len(sys.argv) > 1 else ""
out: dict = {}


def settle() -> None:
    deadline = time.monotonic() + 5
    while history._writer is not None and time.monotonic() < deadline:
        QtTest.QTest.qWait(20)
    history.flush()


path = store.module_file_in(store.ensure_device_dir("History Stick"))
module_file.write_json(path, {"device": "History Stick", "claim": {"buttons": [1]}})
settle()
module_file.write_json(path, {"device": "History Stick", "claim": {"buttons": [1, 2]}})
settle()


def ev(code: str) -> object:
    expr = QtQml.QQmlExpression(QtQml.qmlContext(win), win, code)
    value = expr.evaluate()[0]
    assert not expr.hasError(), expr.error().toString()
    return value


ev(
    'Helpers.createComponent("DialogHistory.qml", '
    '{ filter: JSON.stringify({ device: "History Stick" }) })'
)
hist = wait_until(
    lambda: next((
    w
    for w in app.topLevelWindows()
    if isinstance(w, QtQuick.QQuickWindow) and w.title() == "History" and w.isVisible()
    ), None),
    "the History window",
)
hist.resize(1100, 700)
QtTest.QTest.qWait(200)


def hv(code: str) -> object:
    expr = QtQml.QQmlExpression(QtQml.qmlContext(hist), hist, code)
    value = expr.evaluate()[0]
    assert not expr.hasError(), expr.error().toString()
    return value


def row_of(entry_id: str) -> int:
    """The row an entry shows on now (-1: not shown), from the page's model."""
    # The Rust HistoryModel has no Python rows: ask it through QML, by role.
    return int(
        hv(
            "(function(id) { for (var r = 0; r < _model.rowCount(); r++) "
            "{ if (_model.data(_model.index(r, 0), Qt.UserRole + 1) === id) "
            "return r } return -1 })(" + json.dumps(entry_id) + ")"
        )
    )


def item(name: str) -> QtQuick.QQuickItem | None:
    """By name: Repeater rows aren't object children, so walk the items."""
    pending = [hist.contentItem()]
    while pending:
        current = pending.pop()
        if current.objectName() == name:
            return current
        pending.extend(current.childItems())
    return hist.findChild(QtQuick.QQuickItem, name)


out["count"] = hv("_list.count")
out["about"] = item("historyAbout").property("text")
first = hv("_model.data(_model.index(0, 0), Qt.UserRole + 1)")
out["first-title"] = hv("_model.data(_model.index(0, 0), Qt.UserRole + 4)")
# The two saves of the same file fold into one run (D-TESTLIST-1 item 13):
# one row, group size 2; opening the run shows both.
out["group-size"] = hv("_model.data(_model.index(0, 0), Qt.UserRole + 9)")
group_key = hv("_model.data(_model.index(0, 0), Qt.UserRole + 8)")
count_closed = hv("_list.count")
hv(f'_model.toggleGroup("{group_key}")')
wait_until(
    lambda: hv("_list.count") != count_closed, "the run opened", fail=False
)
out["count-group-open"] = hv("_list.count")
hv(f'_model.toggleGroup("{group_key}")')
wait_until(
    lambda: hv("_list.count") == count_closed, "the run closed", fail=False
)
hv(f'pick("{first}")')
QtTest.QTest.qWait(200)
out["before"] = item("history:before").property("text")
out["after"] = item("history:after").property("text")
out["restore-enabled"] = item("historyRestoreBefore").property("enabled")
if shot:
    hist.grabWindow().save(shot)
# Restore Before, then its confirm step.
hv('restore("before")')
hv("_gate.confirmed()")
wait_until(lambda: hv("message"), "the restored message", fail=False)
settle()
out["message"] = item("historyMessage").property("text")
out["file-after-restore"] = json.loads(path.read_text(encoding="utf-8"))["claim"]
hv("_model.reload()")
out["count-after-restore"] = hv("_list.count")
# The restore is one hidden entry: no new row; the change restored shows
# the tag "Restored · HH:MM" (D-TESTLIST-1 item 13).
out["tag-after-restore"] = hv(
    f'_model.data(_model.index({row_of(first)}, 0), Qt.UserRole + 12)'
)
about_before = item("historyAbout").property("text")
hv("showAll()")
wait_until(
    lambda: item("historyAbout").property("text") != about_before,
    "the about line for all changes",
    fail=False,
)
out["about-after-show-all"] = item("historyAbout").property("text")
# The same change picked again is read again: its entry, changed since it
# was first shown, shows as it is now (the title here).
hv(f'pick("{first}")')
QtTest.QTest.qWait(100)
real_entries = history.entries


def edited_entries() -> list[dict]:
    entries = copy.deepcopy(real_entries())
    for entry in entries:
        if entry.get("id") == first:
            entry["title"] = "Changed since it was shown"
    return entries


history.entries = edited_entries
hv("_model.reload()")
hv(f'pick("{first}")')
QtTest.QTest.qWait(100)
out["repicked-title"] = hv("shown.title")
history.entries = real_entries
print("RESULT " + json.dumps(out), flush=True)
smoke_exit(0)  # threads started by the app would keep it alive
