# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""The Device Library window's pages (10 S77, S80): one at a time, leaving one
with something typed asks first, the change's result closes it, and Edit
Bindings on a configuration that isn't active goes on to Device Bindings.

Runs WindowDeviceLibrary.qml's own functions in a JavaScript engine with
stand-ins for the pages and the question; the window itself is driven by
test/parity_ui/test_library_configurations.py.

Spec: none (test-only).
"""

from __future__ import annotations

import json
from pathlib import Path
from typing import cast

from PySide6 import QtCore, QtQml

_QML = Path(__file__).resolve().parents[2] / "qml"
_FUNCTIONS = (
    "openPage",
    "closePage",
    "leavePage",
    "leaveThen",
    "acceptPage",
    "_pageResult",
    "editBindings",
    "openSave",
)


def _function(text: str, name: str) -> str:
    start = text.index(f"    function {name}(")
    line = text[start : text.index("\n", start)]
    return line if line.endswith("}") else text[start : text.index("\n    }\n", start) + 6]


def _run(steps: str) -> list:
    text = (_QML / "WindowDeviceLibrary.qml").read_text(encoding="utf-8")
    script = (
        """
        var log = [], question = null
        function newPage(name) {
            return { dirty: false, mainEnabled: true,
                     openFor: function(d) { this.dirty = false; log.push("open " + name + " " + (d ? d.kind + ":" + d.key : "")) },
                     accept: function() { log.push("accept " + name) } }
        }
        var _pages = { save: newPage("save"), active: newPage("active"), copy: newPage("copy") }
        var pageKey = "", _sent = false, _editAfter = "", busy = false
        Object.defineProperty(this, "pageOpen", { get: function() { return pageKey.length > 0 } })
        Object.defineProperty(this, "page", { get: function() { return _pages[pageKey] || null } })
        var Confirm = { ask: function(host, options) { question = options; log.push("ask") } }
        var Qt = { callLater: function(f) { f() } }
        function toMain(action, key) { log.push(action + " " + key) }
        var hasSel = true, isDevice = false, isActive = false, isAutosave = false
        var details = { kind: "setup", key: "s2", deviceKey: "d1", deviceName: "Stick", guid: "g", module: "m" }
        """
        + "\n".join(_function(text, name) for name in _FUNCTIONS)
        + "\nvar _lib = { closePage: closePage, toMain: toMain }\n"
        + steps
        + "\nJSON.stringify(log)"
    )
    engine = QtQml.QJSEngine()
    got = cast(QtQml.QJSValue, engine.evaluate(script))
    assert not got.isError(), got.toString()
    return json.loads(got.toString())


def test_leaving_a_changed_page_asks_first(qapp: QtCore.QCoreApplication) -> None:
    assert _run("""
        openPage("copy", details)
        openPage("save", null)
        page.dirty = true
        openPage("active", details)
        log.push(pageKey)
        question.onAccept()
        log.push(pageKey)
        leavePage()
        log.push(pageKey)
    """) == ["open copy setup:s2", "open save ", "ask", "save", "open active setup:s2", "active", ""]


def test_only_its_own_good_result_closes_a_page(qapp: QtCore.QCoreApplication) -> None:
    assert _run("""
        openPage("copy", details)
        _pageResult("copy", true)
        log.push(pageKey)
        page.dirty = true
        acceptPage()
        _pageResult("describe", true)
        _pageResult("copy", false)
        log.push(pageKey + _sent)
        acceptPage()
        _pageResult("copy", true)
        log.push(pageKey)
    """) == ["open copy setup:s2", "copy", "accept copy", "copyfalse", "accept copy", ""]


def test_edit_bindings_makes_it_active_first(qapp: QtCore.QCoreApplication) -> None:
    assert _run("""
        editBindings()
        acceptPage()
        _pageResult("makeActive", true)
        editBindings()
        leavePage()
        isActive = true
        editBindings()
    """) == ["open active setup:s2", "accept active", "editBindings d1",
             "open active setup:s2", "editBindings d1"]


def test_save_takes_the_device_or_the_autosaved_one(qapp: QtCore.QCoreApplication) -> None:
    assert _run("openSave(); isAutosave = true; openSave()") == [
        "open save device:d1", "open save setup:s2"]


def test_keys_are_off_while_a_page_is_open() -> None:
    text = (_QML / "WindowDeviceLibrary.qml").read_text(encoding="utf-8")
    for key in ('sequence: "F2"', "sequence: StandardKey.Delete"):
        assert f"Shortcut {{ {key}; enabled: !_lib.pageOpen;" in text, key
    for key in ("[StandardKey.Undo]", '["Ctrl+Y", "Ctrl+Shift+Z"]'):
        assert f"sequences: {key}; enabled: !_lib.pageOpen && " in text, key
