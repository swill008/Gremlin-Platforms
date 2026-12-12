# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""01 S134/S135 (D-01-LEAVE-TEXT, D-01-ONE-RENAME) for the Device Mapping Editor's
rename boxes, off-screen in the real program (started as joystick_gremlin.py
starts it, so the program-wide leave-text owner is in place): the saved style
and template renames in Options > Library and the template rename in File >
Templates > Manage Templates. Real clicks and keys: Rename (the box opens
focused with the whole name selected, no click into it), typing, then a
click away, Esc or Enter. Prints "RESULT name json" per check and
"done". test_leave_text_device_mapping_editor.py runs it.

    python test/unit/leave_text_device_mapping_editor_smoke.py
"""

from __future__ import annotations

import importlib.util
import json
import os
import sys
import time
from pathlib import Path

from smoke_exit import smoke_exit

os.environ["QT_QPA_PLATFORM"] = "offscreen"
ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT))
_spec = importlib.util.spec_from_file_location(
    "fake_hardware", ROOT / "test" / "fake_hardware.py"
)
assert _spec and _spec.loader
fake_hardware = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(fake_hardware)
fake = fake_hardware.install()

import gremlin.ui.update_model as um  # noqa: E402

um.startup = lambda *a, **k: None

import shiboken6  # noqa: E402
from PySide6 import QtCore, QtGui, QtQml, QtQuick, QtTest  # noqa: E402

import dill  # noqa: E402
import joystick_gremlin  # noqa: E402
from gremlin.ui import device_map_options  # noqa: E402

GUID = str(dill.GUID(fake.devices[0].device_guid).uuid)
Key = QtCore.Qt.Key
NoMod = QtCore.Qt.KeyboardModifier.NoModifier
Ctrl = QtCore.Qt.KeyboardModifier.ControlModifier
Left = QtCore.Qt.MouseButton.LeftButton

# Every style rename that reaches the store (one per leave, never two): the
# Library's Rust options model writes the style list through its backend;
# a write that swaps one name for another is a rename.
style_calls: list = []
from gremlin.ui import rust_install  # noqa: E402

_real_cfg_set = rust_install._DeviceMapBackend.cfg_set


def _counted_cfg_set(section: str, group: str, name: str, value: tuple) -> None:
    if (group, name) != ("internal", "styles"):
        _real_cfg_set(section, group, name, value)
        return
    before = {(s["kind"], s["name"]) for s in device_map_options.styles()}
    _real_cfg_set(section, group, name, value)
    after = {(s["kind"], s["name"]) for s in device_map_options.styles()}
    gone = sorted(n for _, n in before - after)
    came = sorted(n for _, n in after - before)
    if len(gone) == 1 and len(came) == 1:
        style_calls.append([gone[0], came[0]])


rust_install._DeviceMapBackend.cfg_set = staticmethod(_counted_cfg_set)


def result(name: str, value: object) -> None:
    print(f"RESULT {name} {json.dumps(value)}", flush=True)


def call(obj: QtCore.QObject, name: str, *args: object) -> object:
    return QtCore.QMetaObject.invokeMethod(
        obj, name, QtCore.Q_RETURN_ARG("QVariant"),
        *[QtCore.Q_ARG("QVariant", a) for a in args],
    )


def wait_until(check, timeout: float = 5.0):  # noqa: ANN001, ANN201
    deadline = time.monotonic() + timeout
    while True:
        value = check()
        if value:
            return value
        if time.monotonic() > deadline:
            return None
        QtTest.QTest.qWait(20)


def items(item: QtQuick.QQuickItem) -> list:
    found = [item]
    for c in item.childItems():
        found += items(c)
    return found


def centre(item: QtQuick.QQuickItem) -> QtCore.QPoint:
    return item.mapToScene(
        QtCore.QPointF(item.width() / 2, item.height() / 2)
    ).toPoint()


def main() -> None:
    app = joystick_gremlin.JoystickGremlinApp([sys.argv[0]])
    root = wait_until(lambda: app.engine.rootObjects(), 10)[0]
    card = {"rawName": "pJoy Pro", "name": "pJoy Pro", "guid": GUID}
    call(root, "openDeviceMappingEditorForCard", card)
    win = wait_until(
        lambda: (w := call(root, "deviceMappingEditorWindow")) is not None
        and w.property("visible") and w,
        10,
    )
    win.setProperty("width", 1200)
    win.setProperty("height", 800)
    QtTest.QTest.qWait(300)
    win.requestActivate()
    wait_until(lambda: QtGui.QGuiApplication.focusWindow() is win, 3)

    def ev(code: str) -> object:
        expr = QtQml.QQmlExpression(QtQml.qmlContext(win), win, code)
        value = expr.evaluate()
        if expr.hasError():
            return "error: " + expr.error().toString()
        value = value[0] if isinstance(value, tuple) else value
        return value.toVariant() if hasattr(value, "toVariant") else value

    # The window the clicks and keys go to: Device Map Options while its
    # Library is checked (its own window, 07 S98), then the Device Mapping Editor.
    surface = [win]

    def click(point: QtCore.QPoint) -> None:
        QtTest.QTest.mouseClick(surface[0], Left, NoMod, point)
        QtTest.QTest.qWait(200)

    def type_text(text: str) -> None:
        for ch in text:
            QtTest.QTest.keyClick(surface[0], ch)
        QtTest.QTest.qWait(50)

    def key(code: QtCore.Qt.Key) -> None:
        QtTest.QTest.keyClick(surface[0], code, NoMod)
        QtTest.QTest.qWait(250)

    def row_of(scope: QtQuick.QQuickItem, starts: str) -> QtQuick.QQuickItem | None:
        """The row whose label shows a name (a template's label adds its
        item count after the name)."""
        for it in items(scope):
            text = it.property("text") if it.inherits("QQuickText") else None
            if it.isVisible() and isinstance(text, str) and (
                text == starts or text.startswith(starts + "  ·  ")
            ):
                return it.parentItem()
        return None

    def start_rename(scope: QtQuick.QQuickItem, name: str, new: str) -> dict:
        """Rename on the row, then the new name typed straight away: the box
        opens focused with the whole old name selected (S135), so typing
        replaces it with no click into the box."""
        row = row_of(scope, name)
        if row is None:
            return {"row": False}
        button = next(
            c for c in items(row)
            if c.inherits("QQuickAbstractButton") and c.property("text") == "Rename"
        )
        click(centre(button))

        def open_box():  # noqa: ANN202
            return next(
                (c for c in items(row)
                 if c.inherits("QQuickTextInput") and c.isVisible()),
                None,
            )

        box = wait_until(open_box, 3)
        if box is None:
            return {"row": True, "shown": False, "focused": False}
        wait_until(box.hasActiveFocus, 2)
        focused = bool(box.hasActiveFocus())
        selected = box.property("selectedText") == name
        type_text(new)
        return {"row": True, "shown": True, "focused": focused,
                "selected": selected, "typed": box.property("text"), "box": box}

    def outcome(started: dict, renaming: object) -> dict:
        box = started.pop("box", None)
        started["renaming"] = renaming
        # Esc ends the rename, never the window it is in.
        started["window"] = surface[0].isVisible()
        # A saved rename rebuilds the row (the box goes with it).
        started["focus"] = bool(
            box is not None and shiboken6.isValid(box) and box.hasActiveFocus()
        )
        return started

    # --- Seed one saved style and two templates ---------------------------
    # Through the window's options (it tells every open Library).
    ev("_opts.saveStyle('Style A', 'chip', JSON.stringify({fill: '#ff0000'}))")
    nodes = json.dumps([{"id": "n1", "kind": "chip", "x": 0.1, "y": 0.1}])
    for name in ("Tmpl A", "Esc A", "Enter A", "Away A"):
        ev(f"_hw.saveTemplate({json.dumps(name)}, {json.dumps(nodes)}, 'pJoy Pro')")

    def style_names() -> list:
        return sorted(s["name"] for s in device_map_options.styles())

    def template_names() -> list:
        value = ev("JSON.stringify(_hw.templates().map(function(t){ return t.name }))")
        return sorted(json.loads(value)) if isinstance(value, str) else [value]

    # --- Options > Library ------------------------------------------------
    ev("_opts.paneGroup = 'library'")
    ev("_editorWin.openOptions()")
    options = wait_until(
        lambda: (o := ev("_optionsWin")) is not None and o.isVisible() and o, 3)
    QtTest.QTest.qWait(400)
    surface[0] = options
    library = next(
        (c for c in items(options.contentItem())
         if c.metaObject().className().startswith("OptionDeviceMapLibrary")),
        None,
    )
    if library is None:
        result("library", False)
        print("done", flush=True)
        smoke_exit(0)
    QtCore.QMetaObject.invokeMethod(library, "refreshTemplates")
    QtTest.QTest.qWait(200)
    heading = next(
        c for c in items(library)
        if c.inherits("QQuickText") and c.property("text") == "Styles"
    )
    # A blank spot left of the rows' boxes: the heading (now the shared
    # SectionHeading, full width) near its left end.
    blank = heading.mapToScene(QtCore.QPointF(8, heading.height() / 2)).toPoint()

    def lib_failed() -> bool:
        notice = next(
            (c for c in library.children() if c.objectName() == ""
             and c.metaObject().className().startswith("DismissibleDialog")
             and c.property("titleText") == "Rename Failed"),
            None,
        )
        return bool(notice is not None and notice.property("visible"))

    # Style: click away saves.
    s = start_rename(library, "Style A", "Style B")
    click(blank)
    QtTest.QTest.qWait(200)
    result("style-click-away", outcome(s, library.property("renaming"))
           | {"names": style_names(), "calls": list(style_calls)})
    # Style: Esc cancels (S135): the old name stays, nothing is saved.
    style_calls.clear()
    s = start_rename(library, "Style B", "Style C")
    key(Key.Key_Escape)
    result("style-esc", outcome(s, library.property("renaming"))
           | {"names": style_names(), "calls": list(style_calls),
              "window": options.isVisible()})
    # Style: Enter saves once.
    style_calls.clear()
    s = start_rename(library, "Style B", "Style D")
    key(Key.Key_Return)
    result("style-enter", outcome(s, library.property("renaming"))
           | {"names": style_names(), "calls": list(style_calls)})

    # Template in the Library: click away, Esc, Enter.
    for tag, new, how in (("click-away", "Tmpl B", None),
                          ("esc", "Tmpl C", Key.Key_Escape),
                          ("enter", "Tmpl D", Key.Key_Return)):
        # Esc cancels, so Enter starts from the name Esc left.
        old = {"Tmpl B": "Tmpl A", "Tmpl C": "Tmpl B", "Tmpl D": "Tmpl B"}[new]
        s = start_rename(library, old, new)
        if how is None:
            click(blank)
        else:
            key(how)
        QtTest.QTest.qWait(200)
        result(f"lib-template-{tag}", outcome(s, library.property("renaming"))
               | {"names": template_names(), "failed": lib_failed()})

    # --- File > Templates > Manage Templates --------------------------------
    options.close()
    surface[0] = win
    win.requestActivate()
    wait_until(lambda: QtGui.QGuiApplication.focusWindow() is win, 3)
    ev("_templatesDlg.open()")
    note = wait_until(lambda: next(
        (c for c in items(win.contentItem())
         if c.inherits("QQuickText") and c.isVisible()
         and str(c.property("text") or "").startswith("Each template is kept")),
        None,
    ), 5)
    if note is None:
        result("dialog", False)
        print("done", flush=True)
        smoke_exit(0)
    dlg_blank = centre(note)
    scope = win.contentItem()

    def dlg_failed() -> bool:
        # The Templates window's own message line (01 S142).
        shown = "_templatesMessage.failed"
        return ev(shown) is True

    # One template each, so one way of leaving can't upset the next.
    for tag, old, new, how in (("esc", "Esc A", "Esc B", Key.Key_Escape),
                               ("enter", "Enter A", "Enter B", Key.Key_Return),
                               ("click-away", "Away A", "Away B", None)):
        s = start_rename(scope, old, new)
        if how is None:
            click(dlg_blank)
        else:
            key(how)
        QtTest.QTest.qWait(200)
        result(f"dlg-template-{tag}", outcome(s, ev("_templatesDlg.renaming"))
               | {"names": template_names(), "failed": dlg_failed(),
                  "open": ev("_templatesDlg.visible")})
        ev("_templatesDlg.renaming = ''")
        QtTest.QTest.qWait(100)

    print("done", flush=True)
    smoke_exit(0)


if __name__ == "__main__":
    try:
        main()
    except Exception as error:  # noqa: BLE001
        print(f"ERROR {error!r}", flush=True)
    smoke_exit(1)
