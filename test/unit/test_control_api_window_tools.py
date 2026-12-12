# -*- coding: utf-8; -*-
# SPDX-License-Identifier: GPL-3.0-only

"""The control API's window tools for the screen tests (13 S38-S45,
D-RUST-J-WINDOW-TOOLS): window.key, window.click, window.drag,
window.resize, window.set, window.read with details and test.clipboard, on a
real QML window through the handlers rust_install registers (the rules and
the Qt work are window_plumbing/tools.rs and ui_shim/src/window_tools.cpp).

The window runs in a child process (this file as a script, through
test/proc_tree.py) on the off-screen platform, which the child asserts
before anything: never on the user's screen, never the user's clipboard.
Keys and clicks go into the window through Qt's in-process window-system
queue, never through Windows' input. The child prints one RESULT line.
"""

from __future__ import annotations

import json
import os
import sys
from collections.abc import Callable
from pathlib import Path
from typing import Any

import pytest

_ROOT = Path(__file__).resolve().parents[2]
_TITLE = "Tools Panel"
_QML = b"""
import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts

Window {
    id: root
    title: "Tools Panel"
    width: 400
    height: 420
    minimumWidth: 300
    visible: true
    property int picked: -1
    property string lastKey: ""
    property int searches: 0
    property int doubles: 0
    property int rightClicks: 0
    property string menuChose: ""
    property real dragTo: -1
    property string combo: ""
    property int spun: -1
    property real slid: -1

    Shortcut {
        sequence: "Ctrl+F"
        onActivated: { root.searches += 1; search.forceActiveFocus() }
    }

    ColumnLayout {
        anchors.fill: parent
        TextField {
            id: search
            objectName: "searchBox"
            placeholderText: "Search"
            Keys.onEscapePressed: text = ""
        }
        Button {
            objectName: "dangerButton"
            text: "Clear History"
            background: Rectangle { color: "#c0392b" }
            ToolTip.text: "Clears every entry"
            ToolTip.visible: hovered
        }
        Repeater {
            model: 3
            Rectangle {
                objectName: "row:" + index
                width: 200; height: 24
                color: root.picked === index ? "#3daee9" : "#ffffff"
                property bool selected: root.picked === index
                Text { text: "Entry " + index }
                MouseArea {
                    anchors.fill: parent
                    acceptedButtons: Qt.LeftButton | Qt.RightButton
                    onClicked: (mouse) => {
                        if (mouse.button === Qt.RightButton) {
                            root.rightClicks += 1
                            rowMenu.popup()
                        } else {
                            root.picked = index
                        }
                    }
                    onDoubleClicked: root.doubles += 1
                }
            }
        }
        Rectangle {
            objectName: "dragArea"
            width: 200; height: 60
            color: "#eeeeee"
            MouseArea {
                anchors.fill: parent
                onReleased: (mouse) => root.dragTo = mouse.x
            }
        }
        ComboBox {
            objectName: "modeBox"
            model: ["Default", "Flying", "Driving"]
            onActivated: (i) => root.combo = textAt(i)
        }
        SpinBox {
            objectName: "countBox"
            from: 0; to: 10; value: 3
            onValueModified: root.spun = value
        }
        Slider {
            objectName: "levelSlider"
            from: 0; to: 1; value: 0.5
            onMoved: root.slid = value
        }
        TabBar {
            objectName: "tabs"
            TabButton { text: "General" }
            TabButton { text: "Advanced" }
        }
        Item {
            focus: true
            Keys.onPressed: (event) => root.lastKey = event.text
        }
    }
    Menu {
        id: rowMenu
        objectName: "rowMenu"
        MenuItem { text: "Copy"; onTriggered: root.menuChose = "Copy" }
        MenuItem {
            text: "Restore Before"
            onTriggered: root.menuChose = "Restore Before"
        }
    }
}
"""


class _Registry:
    """Stands in for gremlin/control_api.py's register(): keeps the handlers."""

    def __init__(self) -> None:
        self.calls: dict[str, dict[str, Any]] = {}

    def register(
        self,
        name: str,
        handler: Callable[[dict], Any],
        *,
        main_thread: bool = False,
        timeout_s: float = 10.0,
        summary: str = "",
        args: dict | None = None,
    ) -> None:
        self.calls[name] = {
            "handler": handler,
            "main_thread": main_thread,
            "timeout_s": timeout_s,
            "summary": summary,
            "args": {k: v.describe() for k, v in (args or {}).items()},
        }

    def call(self, name: str, **args: Any) -> Any:  # noqa: ANN401
        from gremlin.control_api import CallError

        try:
            return {"ok": self.calls[name]["handler"](args)}
        except CallError as e:
            return {"error": str(e), "code": e.code}


def _child() -> dict:  # noqa: PLR0915
    import logging

    sys.path.insert(0, str(_ROOT))
    from PySide6 import QtCore, QtGui, QtQml, QtQuick

    app = QtGui.QGuiApplication(sys.argv[:1])
    out: dict[str, Any] = {"platform": QtGui.QGuiApplication.platformName()}
    # QT TEST PLATFORM rule: nothing below runs on a real screen or clipboard.
    if out["platform"] != "offscreen":
        return out
    from gremlin.ui import rust_install

    logged: list[str] = []

    class _Keep(logging.Handler):
        def emit(self, record: logging.LogRecord) -> None:
            logged.append(record.getMessage())

    system = logging.getLogger("system")
    system.setLevel(logging.INFO)
    system.addHandler(_Keep())

    def pump(ms: int = 50) -> None:
        deadline = QtCore.QDeadlineTimer(ms)
        while not deadline.hasExpired():
            app.processEvents(QtCore.QEventLoop.ProcessEventsFlag.AllEvents, 10)

    reg = _Registry()
    rust_install.register_window_api_calls(reg, object())
    out["registered"] = {
        name: {k: v for k, v in entry.items() if k != "handler"}
        for name, entry in reg.calls.items()
        if name in ("window.key", "window.click", "window.drag", "window.resize",
                    "window.set", "window.read")
    }  # fmt: skip
    engine = QtQml.QQmlEngine()
    component = QtQml.QQmlComponent(engine)
    component.setData(_QML, QtCore.QUrl())
    window = component.create()
    if not isinstance(window, QtQuick.QQuickWindow):
        out["load-error"] = component.errorString()
        return out
    pump()

    def prop(name: str) -> Any:  # noqa: ANN401
        return window.property(name)

    out["read-plain"] = reg.call("window.read", window=_TITLE)
    out["read"] = reg.call("window.read", window=_TITLE, details=True)
    # W1 keys
    out["key-type"] = reg.call("window.key", window=_TITLE, keys="h i")
    out["typed"] = prop("lastKey")
    out["key-ctrl-f"] = reg.call("window.key", window=_TITLE, keys="Ctrl+F")
    out["searches"] = prop("searches")
    out["key-into-search"] = reg.call("window.key", window=_TITLE, keys="a b",
                                      item="searchBox")  # fmt: skip
    out["search-text"] = window.findChild(QtQuick.QQuickItem, "searchBox").property(
        "text"
    )
    out["key-esc"] = reg.call("window.key", window=_TITLE, keys="Esc")
    out["search-after-esc"] = window.findChild(
        QtQuick.QQuickItem, "searchBox"
    ).property("text")
    out["key-bad"] = reg.call("window.key", window=_TITLE, keys="Ctrl+Nope")
    # W2 clicks and drags
    out["click-row"] = reg.call("window.click", window=_TITLE, at="row:1")
    out["picked"] = prop("picked")
    out["click-double"] = reg.call("window.click", window=_TITLE, at="row:2", count=2)
    out["doubles"] = prop("doubles")
    out["click-right"] = reg.call("window.click", window=_TITLE, at="row:0",
                                  button="right")  # fmt: skip
    pump()
    out["right-clicks"] = prop("rightClicks")
    out["read-menu"] = reg.call("window.read", window=_TITLE, details=True)
    out["press-menu"] = reg.call("window.press", window=_TITLE, button="Restore Before")
    pump()
    out["menu-chose"] = prop("menuChose")
    out["click-outside"] = reg.call("window.click", window=_TITLE, at=[9999, 1])
    area = window.findChild(QtQuick.QQuickItem, "dragArea")
    corner = area.mapToScene(QtCore.QPointF(5, 30))
    ends = {"from": [corner.x(), corner.y()], "to": [corner.x() + 120, corner.y()]}
    out["drag"] = reg.call("window.drag", window=_TITLE, **ends)
    out["drag-to"] = prop("dragTo")
    # W5 selectors
    out["set-combo"] = reg.call(
        "window.set", window=_TITLE, item="modeBox", value="flying"
    )
    out["combo"] = prop("combo")
    out["set-combo-missing"] = reg.call("window.set", window=_TITLE, item="modeBox",
                                        value="Swimming")  # fmt: skip
    out["set-spin"] = reg.call("window.set", window=_TITLE, item="countBox", value=42)
    out["spun"] = prop("spun")
    out["set-slider"] = reg.call("window.set", window=_TITLE, item="levelSlider",
                                 value=0.25)  # fmt: skip
    out["slid"] = prop("slid")
    out["set-tab"] = reg.call(
        "window.set", window=_TITLE, item="tabs", value="Advanced"
    )
    out["set-button"] = reg.call("window.set", window=_TITLE, item="dangerButton",
                                 value=1)  # fmt: skip
    # W4 resize
    out["resize"] = reg.call("window.resize", window=_TITLE, width=200, height=500)
    pump()
    out["size"] = [window.width(), window.height()]
    out["read-after"] = reg.call("window.read", window=_TITLE, details=True)
    # W11 the clipboard, off-screen only (this process is off-screen).
    from gremlin import test_api

    out["clip-set"] = test_api._clipboard({"text": "copied by test"})
    out["clip-get"] = test_api._clipboard({})
    out["clip-qt"] = QtGui.QGuiApplication.clipboard().text()
    out["logged"] = logged
    window.deleteLater()
    pump()
    return out


def main() -> None:
    try:
        out = _child()
    except BaseException as e:  # noqa: BLE001
        import traceback

        out = {"error": f"{type(e).__name__}: {e}", "tb": traceback.format_exc()}
    print("RESULT " + json.dumps(out, default=str), flush=True)
    os._exit(0)  # Qt's threads never hold the process


# +-------------------------------------------------------------------------
# | The pytest side


@pytest.fixture(scope="module")
def run(tmp_path_factory: pytest.TempPathFactory) -> dict:
    import proc_tree  # pyright: ignore[reportMissingImports]  (test/)

    home = tmp_path_factory.mktemp("window-tools")
    env = dict(os.environ, USERPROFILE=str(home), QT_QPA_PLATFORM="offscreen")
    done = proc_tree.run(
        [sys.executable, __file__],
        cwd=_ROOT,
        env=env,
        text=True,
        encoding="utf-8",
        errors="replace",
        timeout=60,
    )
    lines = [ln for ln in done.stdout.splitlines() if ln.startswith("RESULT ")]
    assert lines, (done.returncode, done.stdout[-2000:], done.stderr[-4000:])
    out = json.loads(lines[-1][len("RESULT ") :])
    assert "error" not in out, out.get("tb")
    assert "load-error" not in out, out["load-error"]
    return out


def _rows(answer: dict, kind: str | None = None) -> list[dict]:
    rows = answer["ok"]["items"]
    return [r for r in rows if kind is None or r["kind"] == kind]


def _row(answer: dict, name: str) -> dict:
    found = [r for r in _rows(answer) if r["name"] == name or r["text"] == name]
    assert found, (name, _rows(answer))
    return found[0]


def test_the_window_is_off_screen(run: dict) -> None:
    assert run["platform"] == "offscreen"


def test_the_tools_are_registered_on_the_main_thread_with_their_arguments(
    run: dict,
) -> None:
    reg = run["registered"]
    for name in ("window.key", "window.click", "window.drag", "window.resize",
                 "window.set"):  # fmt: skip
        assert reg[name]["main_thread"] is True, name
        assert reg[name]["args"]["window"]["required"] is True
    assert reg["window.key"]["args"]["keys"]["required"] is True
    assert reg["window.click"]["args"]["button"]["choices"] == [
        "left",
        "right",
        "middle",
    ]
    assert reg["window.click"]["args"]["count"]["max"] == 2
    assert reg["window.resize"]["args"]["width"]["max"] == 10000
    assert reg["window.read"]["args"]["details"]["required"] is False


def test_read_without_details_is_unchanged(run: dict) -> None:
    rows = run["read-plain"]["ok"]["items"]
    assert set(run["read-plain"]["ok"]) == {"title", "items"}
    for row in rows:
        assert set(row) <= {"kind", "name", "text", "enabled", "checked", "placeholder"}


def test_read_details_give_geometry_colour_tooltip_and_named_rows(run: dict) -> None:
    read = run["read"]["ok"]
    assert read["geometry"]["width"] == 400
    assert read["geometry"]["height"] == 420
    danger = _row(run["read"], "dangerButton")
    assert danger["kind"] == "button"
    assert danger["color"] == "#c0392b"
    assert danger["tooltip"] == "Clears every entry"
    assert danger["width"] > 0
    assert danger["height"] > 0
    rows = [r for r in _rows(run["read"], "item") if r["name"].startswith("row:")]
    assert [r["text"] for r in rows] == ["Entry 0", "Entry 1", "Entry 2"]
    assert all(r["selected"] is False for r in rows)
    assert _row(run["read"], "modeBox")["value"] == "Default"
    assert _row(run["read"], "countBox")["value"] == 3
    assert _row(run["read"], "levelSlider")["value"] == 0.5
    assert _row(run["read"], "tabs")["value"] == "General"


def test_window_key_types_into_the_focused_item(run: dict) -> None:
    assert run["key-type"]["ok"]["keys"] == ["h", "i"]
    assert run["typed"] == "i"


def test_window_key_shortcuts_reach_the_windows_shortcuts(run: dict) -> None:
    assert run["searches"] == 1
    assert run["key-ctrl-f"]["ok"]["focused"] == "searchBox"


def test_window_key_with_an_item_focuses_it_first_and_esc_reaches_it(run: dict) -> None:
    assert run["search-text"] == "ab"
    assert run["key-into-search"]["ok"]["focused"] == "searchBox"
    assert run["search-after-esc"] == ""


def test_window_key_refuses_an_unknown_key(run: dict) -> None:
    assert run["key-bad"] == {"error": "No key called 'Ctrl+Nope'.", "code": "bad_args"}


def test_window_click_presses_a_row_with_no_button(run: dict) -> None:
    assert run["click-row"]["ok"]["clicked"] == "row:1"
    assert run["picked"] == 1
    # The double click on row 2 (its first click) picked row 2 afterwards.
    after = {r["name"]: r for r in _rows(run["read-after"], "item")}
    assert after["row:2"]["selected"] is True
    assert after["row:2"]["color"] == "#3daee9"
    assert after["row:1"]["selected"] is False


def test_window_click_double_and_right_click_and_the_menu_reads(run: dict) -> None:
    assert run["doubles"] == 1
    assert run["right-clicks"] == 1
    menu = [r for r in _rows(run["read-menu"]) if r["popup"] == "rowMenu"]
    assert [r["text"] for r in menu if r["kind"] == "button"] == [
        "Copy",
        "Restore Before",
    ]
    assert run["menu-chose"] == "Restore Before"


def test_window_click_refuses_a_point_outside_the_window(run: dict) -> None:
    assert run["click-outside"]["code"] == "bad_args"
    assert "is outside 'Tools Panel'" in run["click-outside"]["error"]


def test_window_drag_moves_and_lets_go_where_asked(run: dict) -> None:
    assert run["drag"]["ok"]["to"][0] - run["drag"]["ok"]["from"][0] == 120
    assert run["drag-to"] == pytest.approx(125, abs=1)


def test_window_set_runs_the_controls_user_signals(run: dict) -> None:
    assert run["set-combo"] == {"ok": {"value": "Flying"}}
    assert run["combo"] == "Flying"
    assert run["set-combo-missing"] == {
        "error": "'Swimming' isn't in 'modeBox' in 'Tools Panel'.",
        "code": "not_found",
    }
    assert run["set-spin"] == {"ok": {"value": 10}}  # clamped by the spin box
    assert run["spun"] == 10
    assert run["set-slider"] == {"ok": {"value": 0.25}}
    assert run["slid"] == 0.25
    assert run["set-tab"] == {"ok": {"value": "Advanced"}}
    assert run["set-button"]["code"] == "refused"


def test_window_resize_keeps_the_minimum(run: dict) -> None:
    assert run["resize"] == {"ok": {"width": 300, "height": 500}}
    assert run["size"] == [300, 500]


def test_changes_write_by_api_lines(run: dict) -> None:
    logged = run["logged"]
    assert "Pressed keys 'h i' in 'Tools Panel' by API" in logged
    assert "Clicked 'row:1' in 'Tools Panel' by API" in logged
    assert "Set 'modeBox' to 'Flying' in 'Tools Panel' by API" in logged
    assert "Resized 'Tools Panel' to 300x500 by API" in logged
    assert not any(line.startswith("Read") for line in logged)


def test_the_clipboard_tool_uses_the_programs_own_clipboard(run: dict) -> None:
    assert run["clip-set"] == {"text": "copied by test"}
    assert run["clip-get"] == {"text": "copied by test"}
    assert run["clip-qt"] == "copied by test"


if __name__ == "__main__":
    main()
