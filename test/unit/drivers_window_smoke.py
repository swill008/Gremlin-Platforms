# -*- coding: utf-8; -*-
# ruff: noqa: ANN001, ANN201, ANN202
# SPDX-License-Identifier: GPL-3.0-only

"""Opens qml/WindowDrivers.qml, DialogDriverPrompt, XboxDriverCheck and the
Home page off-screen with the real Rust DriversModel (Gremlin.Backend) over a
fake Python backend (a world of installed versions, vJoy devices, busy ids and
a helper that finishes at once), presses the buttons and prints what happened
as JSON, for test_drivers_window.py."""

from __future__ import annotations

import importlib.util
import json
import sys
import time
from pathlib import Path

from smoke_exit import smoke_exit

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT))

spec = importlib.util.spec_from_file_location(
    "fake_hardware", ROOT / "test" / "fake_hardware.py"
)
assert spec is not None and spec.loader is not None
fake_hardware = importlib.util.module_from_spec(spec)
spec.loader.exec_module(fake_hardware)
fake_hardware.install()

from PySide6 import QtCore, QtGui, QtQml, QtQuick  # noqa: E402

import gremlin.ui.device_names  # noqa: E402, F401  (Gremlin.Device)
import gremlin.ui.folder_memory  # noqa: E402, F401  (FilePicker)
from gremlin.ui import rust_install as _osc_install  # noqa: E402

_osc_install.install_osc_card()  # the Rust OscCardStatus (Gremlin.Backend)
import gremlin.ui.window_placement  # noqa: E402, F401  (Gremlin.UI)

calls: list[str] = []


ALL_AXES = ["x", "y", "z", "rx", "ry", "rz", "sl0", "sl1"]


class World:
    """What the fake Windows has: versions, vJoy devices, busy ids, lost
    devices, and what the helper was asked to do."""

    def __init__(self) -> None:
        import tempfile

        self.app = Path(tempfile.mkdtemp(prefix="gremlin-drivers-smoke-"))
        (self.app / "drivers").mkdir()
        self.versions = {"vjoy": "", "vigembus": "1.21.442.0", "hidhide": "1.5.230"}
        self.current: list = []
        self.busy: list[int] = []
        self.lost_result: list = []  # reported lost by the next vJoy update / set-up
        self.launches: list[list] = []  # the jobs of each helper start
        self.restarts = 0

    @property
    def lost_file(self) -> Path:
        return self.app / "vjoy_lost.json"

    def ops(self) -> list[str]:
        return [j.op for jobs in self.launches for j in jobs]


world = World()


class Process:
    def running(self) -> bool:
        return True

    def close(self) -> None:
        pass


class PyDrivers:
    """The Python side the Rust DriversModel is given."""

    def installed_versions(self):
        return list(world.versions.items())

    def app_dir(self):
        return str(world.app)

    def temp_dir(self):
        return str(world.app)

    def lost_path(self):
        return str(world.lost_file)

    def vjoy_devices(self):
        return [(d.id, list(d.axes), d.buttons, d.hats) for d in world.current]

    def busy_ids(self):
        return list(world.busy)

    def launch(self, file, params):
        from gremlin import drivers

        parts = params.split('"')
        jobs = drivers.read_jobs(parts[1])
        world.launches.append(jobs)
        results = []
        for i, job in enumerate(jobs):
            result = drivers.JobResult(
                "done",
                "Installed 2.2.2.0"
                if (job.op, job.driver) == ("install", "vjoy")
                else "",
                restart=(i == 0),
            )
            if job.driver == "vjoy" and job.op in ("update", "vjoy_setup"):
                result.lost = list(world.lost_result)
            results.append(result)
        drivers.write_results(parts[3], results, True)
        return Process()

    def restart(self):
        world.restarts += 1


class FakeBackend(QtCore.QObject):
    changed = QtCore.Signal()
    activityChanged = QtCore.Signal()
    uiScale = QtCore.Property(int, fget=lambda self: 100, notify=changed)
    active = False
    gremlinActive = QtCore.Property(bool, fget=lambda self: self.active,
                                    notify=activityChanged)

    def set_active(self, on: bool) -> None:
        self.active = on
        self.activityChanged.emit()

    @QtCore.Slot()
    def toggleActiveState(self):
        calls.append(f"toggle {not self.active}")
        self.set_active(not self.active)


app = QtGui.QGuiApplication([sys.argv[0]])
from gremlin import rust_ui  # noqa: E402
from gremlin.ui import rust_install  # noqa: E402

rust_install.install_drivers(PyDrivers())
# Short polls, and the vJoyConfig reads on the Qt thread.
rust_ui.load().set_drivers_test_hooks(5, True)
engine = QtQml.QQmlEngine()
_backend = FakeBackend()
engine.rootContext().setContextProperty("backend", _backend)
engine.addImportPath(str(ROOT / "theme"))
engine.addImportPath(str(ROOT / "qml"))
QtQml.qmlRegisterSingletonType(
    QtCore.QUrl.fromLocalFile(str(ROOT / "qml" / "Style.qml")),
    "Gremlin.Style", 1, 0, "Style",
)
errors: list[str] = []
_keep: list[object] = []


def settle(ms: int = 200) -> None:
    end = time.monotonic() + ms / 1000
    while time.monotonic() < end:
        app.processEvents(QtCore.QEventLoop.ProcessEventsFlag.AllEvents, 20)


def create(name: str, props: dict | None = None) -> QtCore.QObject:
    component = QtQml.QQmlComponent(
        engine, QtCore.QUrl.fromLocalFile(str(ROOT / "qml" / name))
    )
    _keep.append(component)
    obj = component.createWithInitialProperties(props or {}) if props \
        else component.create()
    if obj is None:
        errors.extend(e.toString() for e in component.errors())
        print("RESULT " + json.dumps({"errors": errors}), flush=True)
        smoke_exit(1)
    return obj


def _visual(item: QtCore.QObject, name: str) -> QtCore.QObject | None:
    if item.objectName() == name:
        return item
    for sub in item.childItems():
        found = _visual(sub, name)
        if found is not None:
            return found
    return None


def child(root: QtCore.QObject, name: str) -> QtCore.QObject | None:
    """By object name: the visual tree first (a Repeater's items hang only
    from it, and rows it has replaced but not yet deleted are off it), then
    the QObject tree (the prompt, in the overlay)."""
    top = root.contentItem() if isinstance(root, QtQuick.QQuickWindow) else root
    found = _visual(top, name)
    if found is not None:
        return found
    return root.findChild(QtCore.QObject, name)


def prop(root: QtCore.QObject, name: str, what: str, default=None):
    item = child(root, name)
    return item.property(what) if item is not None else default


def click(root: QtCore.QObject, name: str) -> None:
    item = child(root, name)
    assert item is not None, name
    QtCore.QMetaObject.invokeMethod(item, "clicked")


class Model:
    """The window's DriversModel (the Rust one), driven through QML like the
    window drives it."""

    def __init__(self, root: QtCore.QObject) -> None:
        self.root = root

    def run(self, code: str):
        expression = QtQml.QQmlExpression(
            QtQml.QQmlEngine.contextForObject(self.root), self.root, code
        )
        value, _ = expression.evaluate()
        assert not expression.hasError(), expression.error().toString()
        return value

    @property
    def vjoyDevices(self):
        return self.run("drivers.vjoyDevices")

    def reload(self):
        self.run("drivers.reload()")

    def setPreset(self, name):
        self.run(f"drivers.setPreset({json.dumps(name)})")

    def setDeviceCount(self, n):
        self.run(f"drivers.setDeviceCount({n})")

    def setDevice(self, index, axes, buttons, hats):
        names = json.dumps(list(axes))
        self.run(f"drivers.setDevice({index}, {names}, {buttons}, {hats})")

    def setAxis(self, index, name, on):
        self.run(f"drivers.setAxis({index}, {json.dumps(name)}, {json.dumps(on)})")

    def setTicked(self, key, on):
        self.run(f"drivers.setTicked({json.dumps(key)}, {json.dumps(on)})")


def apply_through() -> None:
    """Apply, OK, and Yes on the box that follows."""
    click(win, "driversApply")
    settle(300)
    click(win, "driverPromptOk")
    settle(300)
    click(win, "driverPromptOk")
    settle(500)


win = create("WindowDrivers.qml")
win.show()
settle(400)
out: dict[str, object] = {}
out["title"] = win.property("title")
keys = ["vjoy", "vigembus", "hidhide"]
out["labels"] = {k: prop(win, f"driverLabel_{k}", "text") for k in keys}
out["names"] = {k: prop(win, f"driverName_{k}", "text") for k in keys}
out["tickVisible"] = {k: prop(win, f"driverTick_{k}", "visible") for k in keys}
out["tickChecked"] = {k: prop(win, f"driverTick_{k}", "checked") for k in keys}
out["oldNowLines"] = child(win, "vjoyCurrentTitle") is not None
out["heading"] = prop(win, "vjoyHeading", "text")
# The rows show for a preset too (not only Custom).
out["presetFirst"] = prop(win, "vjoyPreset", "currentText")
out["rowBeforeCustom"] = prop(win, "vjoyRow_0", "visible")
out["rowName0"] = prop(win, "vjoyName_0", "text")
out["heads"] = [prop(win, f"vjoyHead_{i}", "text") for i in range(8)] + [
    prop(win, "vjoyHeadButtons", "text"), prop(win, "vjoyHeadHats", "text")]
out["hint"] = prop(win, "vjoyHint", "text")
out["showingOne"] = prop(win, "vjoyShowing", "text")
out["warning"] = prop(win, "vjoyWarning", "text")
out["warningVisible"] = prop(win, "vjoyWarning", "visible")
out["applyText"] = prop(win, "driversApply", "text")

out["rowOrder"] = [c.objectName() for c in child(win, "driverRow_vjoy").parentItem()
                   .childItems() if c.objectName().startswith("driverRow_")]

# Tick box.
tick = child(win, "driverTick_vigembus")
assert tick is not None
QtCore.QMetaObject.invokeMethod(tick, "click")
settle()
fake = Model(win)
out["rowsTicked"] = {r["key"]: r["ticked"] for r in fake.run("drivers.rows")}
# Preset to Custom through the model, then the editor shows.
fake.setPreset("Custom")
settle(300)
out["customAfter"] = prop(win, "vjoyRow_0", "visible")
out["oldAxesBox"] = child(win, "vjoyAxes_0") is not None
names = ALL_AXES
out["axisBoxes"] = [prop(win, f"vjoyAxis_0_{n}", "text") for n in names]
out["axisChecked"] = [prop(win, f"vjoyAxis_0_{n}", "checked") for n in names]
QtCore.QMetaObject.invokeMethod(child(win, "vjoyAxis_0_rx"), "click")
settle(300)
out["axisCheckedAfter"] = [prop(win, f"vjoyAxis_0_{n}", "checked") for n in names]
out["deviceAxesAfter"] = list(fake.vjoyDevices[0]["axes"])
out["presetAfterAxis"] = prop(win, "vjoyPreset", "currentText")
out["buttonsMax"] = prop(win, "vjoyButtons_0", "count")
out["hatsMax"] = prop(win, "vjoyHats_0", "count")
out["countRange"] = [prop(win, "vjoyDeviceCount", "from"),
                     prop(win, "vjoyDeviceCount", "to")]
# Apply: prompt first, OK runs apply().
click(win, "driversApply")
settle(300)
prompt = child(win, "driverPrompt")
out["promptOpen"] = bool(prompt.property("opened")) if prompt else False
out["promptBody"] = prop(win, "driverPromptBody", "text")
out["describe"] = fake.run("drivers.describe()")
out["applyBeforeOk"] = bool(world.launches)
click(win, "driverPromptOk")
settle(500)
out["applyAfterOk"] = bool(world.launches)
out["applyOps"] = world.ops()
out["result0"] = prop(win, "driverResult_0", "text")
out["restartVisible"] = prop(win, "driversRestart", "visible")
click(win, "driversRestartNow")
click(win, "driversRestartLater")
settle()
out["restartHidden"] = not prop(win, "driversRestart", "visible", True)
out["restarts"] = world.restarts

# Alike devices (D-01-VJOY-COUNTDOWN): after OK a Yes/No box; No keeps the
# editor and runs nothing, Yes applies.
fake.setDeviceCount(2)
first = fake.vjoyDevices[0]
fake.setDevice(1, list(first["axes"]), first["buttons"], first["hats"])
settle(300)
calls.clear()
launched0 = len(world.launches)
click(win, "driversApply")
settle(300)
click(win, "driverPromptOk")
settle(300)
out["alikeOpen"] = bool(prompt.property("opened")) if prompt else False
out["alikeTitle"] = prop(win, "driverPromptTitle", "text")
out["alikeBody"] = prop(win, "driverPromptBody", "text")
out["alikeOk"] = prop(win, "driverPromptOk", "text")
out["alikeCancel"] = prop(win, "driverPromptCancel", "text")
out["alikeApplyBefore"] = len(world.launches) > launched0
click(win, "driverPromptCancel")
settle(300)
out["alikeNoClosed"] = not (prompt.property("opened") if prompt else True)
out["alikeNoApply"] = len(world.launches) > launched0
out["alikeNoEditor"] = prop(win, "vjoyRow_1", "visible")
out["alikeNoDevices"] = len(fake.vjoyDevices)
click(win, "driversApply")
settle(300)
click(win, "driverPromptOk")
settle(300)
click(win, "driverPromptOk")
settle(300)
out["alikeYesApply"] = len(world.launches) - launched0

# Grow, then scroll inside the list: 16 devices don't fit at 720 px; the
# window doesn't scroll and Apply stays in view.
from gremlin import drivers  # noqa: E402

win.setProperty("height", 720)
fake.setDeviceCount(16)
settle(400)
rows = child(win, "vjoyRows")
out["rowsScroll"] = rows.property("contentHeight") > rows.property("height") + 1
out["showing16"] = prop(win, "vjoyShowing", "text")
apply_btn = child(win, "driversApply")
pos = apply_btn.mapToItem(win.contentItem(), QtCore.QPointF(0, 0))
out["applyInView"] = 0 <= pos.y() and pos.y() + apply_btn.height() <= win.height()
rows.setProperty("contentY", rows.property("contentHeight") - rows.property("height"))
settle(300)
out["showingEnd"] = prop(win, "vjoyShowing", "text")
fake.setDeviceCount(4)
settle(300)

# The "+ Add device" row: the last row inside the list, scrolls with it,
# gone at 16 devices.
add_row = child(win, "vjoyAddRow")
fake.setDeviceCount(4)
settle(300)
add_row = child(win, "vjoyAddRow")
last_dev = child(win, "vjoyRow_3")
out["addRowVisible4"] = bool(add_row.property("visible"))
out["addRowBelowLast"] = (
    add_row.property("y")
    >= last_dev.property("y") + last_dev.property("height") - 1
)
out["addRowInColumn"] = (
    rows.property("contentHeight")
    >= add_row.property("y") + add_row.property("height") - 1
)
out["addPreview4"] = prop(win, "vjoyAddPreview", "text")
_cur = child(win, "vjoyAddMouse").property("cursorShape")
out["addRowCursor"] = (
    getattr(_cur, "value", _cur) == QtCore.Qt.CursorShape.PointingHandCursor.value
)
fake.setDeviceCount(16)
settle(400)
rows.setProperty("contentY", 0)
settle(200)
out["addRowHidden16"] = not child(win, "vjoyAddRow").property("visible")
out["addPreview16"] = prop(win, "vjoyAddPreview", "text")
fake.setDeviceCount(15)
settle(400)
rows.setProperty("contentY", rows.property("contentHeight") - rows.property("height"))
settle(300)
add_row = child(win, "vjoyAddRow")
p0 = add_row.mapToItem(
    win.contentItem(),
    QtCore.QPointF(add_row.width() / 2, add_row.height() / 2),
)
out["addRowScrolledIn"] = 0 <= p0.y() <= win.height()
out["addPreview15"] = prop(win, "vjoyAddPreview", "text")
from PySide6 import QtTest  # noqa: E402

QtTest.QTest.mouseClick(win, QtCore.Qt.MouseButton.LeftButton,
                        QtCore.Qt.KeyboardModifier.NoModifier,
                        QtCore.QPoint(int(p0.x()), int(p0.y())))
settle(300)
out["addIdsAfter"] = [d["id"] for d in fake.vjoyDevices]
out["addNewButtons"] = fake.vjoyDevices[-1]["buttons"]
fake.setDeviceCount(4)
settle(300)

# The row's ✕ removes that device; lowering Devices removes the highest.
click(win, "vjoyRemove_1")
settle(300)
out["idsAfterRemove"] = [d["id"] for d in fake.vjoyDevices]
fake.setDeviceCount(2)
settle(300)
out["idsAfterLower"] = [d["id"] for d in fake.vjoyDevices]
out["showing2"] = prop(win, "vjoyShowing", "text")
out["listFits2"] = not (rows.property("contentHeight") > rows.property("height") + 1)

# The last ticked axis can't be unticked.
fake.setDevice(0, ["x"], 120, 0)
settle(300)
out["lastAxisEnabled"] = prop(win, "vjoyAxis_0_x", "enabled")
out["otherAxisEnabled"] = prop(win, "vjoyAxis_0_y", "enabled")
fake.setAxis(0, "x", False)
settle(300)
out["lastAxisStill"] = prop(win, "vjoyAxis_0_x", "checked")

# In use by another program: vJoy 2 busy.
world.versions["vjoy"] = "2.2.2.0"
world.current = [drivers.new_device(1), drivers.new_device(2)]
world.busy = [2]
fake.reload()
fake.setPreset("2 devices, full")
settle(300)
out["inUseRow"] = [prop(win, f"vjoyName_{i}", "inUse") for i in (0, 1)]
out["inUseColor"] = [prop(win, f"vjoyName_{i}", "color").name() for i in (0, 1)]
out["inUseBold"] = [prop(win, f"vjoyName_{i}", "font").bold() for i in (0, 1)]
out["inUseText"] = prop(win, "vjoyName_1", "text")
out["inUseTip"] = [prop(win, f"vjoyName_{i}", "tip") for i in (0, 1)]
out["oldInUseLabel"] = child(win, "vjoyInUse_1") is not None
_style = engine.singletonInstance("Gremlin.Style", "Style")
out["styleDanger"] = _style.property("danger").name() if _style else None
out["styleFg"] = _style.property("fg").name() if _style else None
fake.setDevice(1, list(drivers.VJOY_AXES), 100, 2)  # vJoy 2 changed
settle(300)
launched0 = len(world.launches)
click(win, "driversApply")
settle(300)
click(win, "driverPromptOk")
settle(300)
out["inUseTitle"] = prop(win, "driverPromptTitle", "text")
out["inUseBody"] = prop(win, "driverPromptBody", "text")
out["inUseButtons"] = [prop(win, "driverPromptOk", "text"),
                       prop(win, "driverPromptCancel", "text")]
click(win, "driverPromptCancel")
settle(300)
out["inUseNoApplied"] = len(world.launches) > launched0
click(win, "driversApply")
settle(300)
click(win, "driverPromptOk")
settle(300)
click(win, "driverPromptOk")  # Yes on the in-use box
settle(500)
out["inUseYesApplied"] = len(world.launches) - launched0

# Our own Run is on: vJoy 2 isn't marked; Apply asks to stop Run first,
# Yes stops it, the busy ids are read again, then the in-use box.
_backend.set_active(True)
settle(300)
out["runHidesInUse"] = prop(win, "vjoyName_1", "inUse")
calls.clear()
launched0 = len(world.launches)
click(win, "driversApply")
settle(300)
click(win, "driverPromptOk")
settle(300)
out["runTitle"] = prop(win, "driverPromptTitle", "text")
out["runBody"] = prop(win, "driverPromptBody", "text")
out["runButtons"] = [prop(win, "driverPromptOk", "text"),
                     prop(win, "driverPromptCancel", "text")]
click(win, "driverPromptCancel")  # No: nothing happens
settle(300)
out["runNoCalls"] = list(calls)
out["runNoApplied"] = len(world.launches) > launched0
calls.clear()
click(win, "driversApply")
settle(300)
click(win, "driverPromptOk")
settle(300)
click(win, "driverPromptOk")  # Yes: Run stops
settle(500)
out["runYesCalls"] = list(calls)
out["runYesApplied"] = len(world.launches) > launched0
out["runYesNext"] = prop(win, "driverPromptTitle", "text")
out["runYesBackend"] = _backend.active
click(win, "driverPromptCancel")
settle(300)

# A vJoy update keeps the devices (06 S185). The information box (OK only)
# comes after the what-will-happen prompt, before the in-use box.
_v2 = drivers.VJoyDevice(2, ("x", "y", "z"), 32, 0)
_v4 = drivers.VJoyDevice(4, drivers.VJOY_AXES, 32, 0)
world.versions["vjoy"] = "2.1.9.1"
world.current = [_v2, _v4]
fake.reload()
fake.setTicked("vjoy", True)
settle(300)
launched0 = len(world.launches)
click(win, "driversApply")
settle(300)
click(win, "driverPromptOk")
settle(300)
out["infoOpen"] = bool(prompt.property("opened"))
out["infoTitle"] = prop(win, "driverPromptTitle", "text")
out["infoBody"] = prop(win, "driverPromptBody", "text")
out["infoOk"] = prop(win, "driverPromptOk", "text")
out["infoCancelVisible"] = prop(win, "driverPromptCancel", "visible")
out["infoLaunchedBefore"] = len(world.launches) > launched0
click(win, "driverPromptOk")
settle(300)
out["infoNext"] = prop(win, "driverPromptTitle", "text")
out["infoLaunchedAfter"] = len(world.launches) > launched0
click(win, "driverPromptCancel")
settle(300)
world.versions["vjoy"] = "2.2.2.0"
fake.reload()
settle(300)
click(win, "driversApply")
settle(300)
click(win, "driverPromptOk")
settle(300)
out["noInfoNext"] = prop(win, "driverPromptTitle", "text")
click(win, "driverPromptCancel")
settle(300)

# After the results: the update lost a device (the helper's result names it).
world.lost_result = [_v4]
launched0 = len(world.launches)
apply_through()
out["lostOpen"] = bool(prompt.property("opened"))
out["lostTitle"] = prop(win, "driverPromptTitle", "text")
out["lostBody"] = prop(win, "driverPromptBody", "text")
out["lostButtons"] = [prop(win, "driverPromptOk", "text"),
                      prop(win, "driverPromptCancel", "text")]
launched1 = len(world.launches)
click(win, "driverPromptOk")  # Repair Now
settle(500)
out["lostNowRuns"] = len(world.launches) - launched1
out["lostNowOps"] = [j.op for j in world.launches[-1]]
out["lostNowDevices"] = [d.id for d in world.launches[-1][0].devices]
apply_through()
launched1 = len(world.launches)
click(win, "driverPromptCancel")  # Repair Later
settle(500)
out["lostLaterRuns"] = len(world.launches) - launched1
world.lost_result = []
apply_through()
out["nothingLostOpen"] = bool(prompt.property("opened"))

# Remembered lost devices: rows marked "lost in the vJoy update", Repair.
out["lostRowBefore"] = child(win, "vjoyLostRow_0") is not None
world.current = [drivers.new_device(1)]
drivers.write_lost([_v4], world.lost_file)
fake.reload()
settle(300)
out["lostRowName"] = prop(win, "vjoyLostName_0", "text")
out["lostRowSummary"] = prop(win, "vjoyLostSummary_0", "text")
out["lostRowMark"] = prop(win, "vjoyLostMark_0", "text")
out["lostRowMarkColor"] = prop(win, "vjoyLostMark_0", "color").name()
out["styleWarn"] = _style.property("warn").name() if _style else None
out["lostRowRepair"] = prop(win, "vjoyLostRepair_0", "text")
launched1 = len(world.launches)
click(win, "vjoyLostRepair_0")
settle(500)
ran = world.launches[launched1:]
out["lostRowOps"] = [j.op for j in ran[-1]] if ran else []
out["lostRowDevices"] = [d.id for d in ran[-1][0].devices] if ran else []
world.lost_file.unlink()
fake.reload()
settle(300)
out["lostRowGone"] = not prop(win, "vjoyLostRow_0", "visible", False)

# Step 2 through the window property: install from pending.json, then the
# restart prompt.
drivers.write_pending(world.app, {"hidhide": {
    "version": "1.5.231", "file": str(world.app / "drivers" / "hh.exe"),
    "kind": "bundled"}})
launched1 = len(world.launches)
win2 = create("WindowDrivers.qml", {"finishHidHideOnOpen": True})
win2.show()
settle(700)
ran = world.launches[launched1:]
out["finishOps"] = [(j.op, j.driver) for j in ran[-1]] if ran else []
out["restartPromptTitle"] = prop(win2, "driverPromptTitle", "text")
out["restartPromptBody"] = prop(win2, "driverPromptBody", "text")
out["restartPromptOk"] = prop(win2, "driverPromptOk", "text")
out["restartPromptCancel"] = prop(win2, "driverPromptCancel", "text")
# The update's step 2 put off: pending.json is back for Home's line.
drivers.write_pending(world.app, {"hidhide": {
    "version": "1.5.231", "file": str(world.app / "drivers" / "hh.exe"),
    "kind": "bundled"}})

# Xbox driver check.
check = create("XboxDriverCheck.qml")
signals: list[str] = []
check.driversRequested.connect(lambda: signals.append("driversRequested"))
settle()
out["openDrivers"] = prop(check, "xboxOpenDrivers", "text")
out["testButton"] = prop(check, "xboxTestDriver", "text")
click(check, "xboxOpenDrivers")
out["xboxSignals"] = signals

# Home line.
home = create("StatusPage.qml")
settle(300)
out["homeNotice"] = prop(home, "homeHidHideNotice", "visible")
out["homeText"] = prop(home, "homeHidHideNoticeText", "text")
out["homeButton"] = prop(home, "homeFinishUpdate", "text")

out["errors"] = errors
print("RESULT " + json.dumps(out), flush=True)
smoke_exit(0)
