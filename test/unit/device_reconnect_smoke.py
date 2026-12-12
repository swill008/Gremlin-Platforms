# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""Starts the program off-screen (stand-in hardware) and plugs a stick in
and out under the screens that show it; prints what each one holds as JSON.
test_device_reconnect.py runs it in its own process with a fresh user
folder.

    python test/unit/device_reconnect_smoke.py
"""

from __future__ import annotations

import importlib.util
import json
import sys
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
fake = fake_hardware.install()

import gremlin.ui.update_model as um  # noqa: E402

um.startup = lambda *a, **k: None

from PySide6 import QtCore, QtQml, QtQuick, QtTest  # noqa: E402

import dill  # noqa: E402
import joystick_gremlin  # noqa: E402
from gremlin import event_handler  # noqa: E402
from gremlin.input_cache import Joystick  # noqa: E402

stick = fake.devices[0]  # "pJoy Pro": 6 axes, 64 buttons, 2 hats
GUID = str(dill.GUID(stick.device_guid).uuid)
UUID = dill.GUID(stick.device_guid).uuid

# The stick's input module (its axes claimed), as Module Setup saves one.
from qt_wait import wait_until  # noqa: E402  # pyright: ignore[reportMissingImports]

from gremlin.modules import store  # noqa: E402

# Its own device folder (03 S128): <modules>/pJoy Pro/module.json.
_module = store.module_file_in(store.ensure_device_dir("pJoy Pro", GUID))
_module.write_text(
    json.dumps({
        "kind": "control.hardware",
        "device": "pJoy Pro",
        "direction": "source",
        "boundGuidLocal": GUID,
        "boundName": "pJoy Pro",
        "claim": {"buttons": [1, 2, 3], "axes": [1, 2, 3, 4, 5, 6], "hats": [1]},
        "nodes": [],
    }),
    encoding="utf-8",
)


def device_change() -> None:
    # What the device thread does after a plug or unplug (on its timer).
    event_handler.EventListener()._run_device_list_update()
    QtTest.QTest.qWait(400)


def unplug() -> None:
    fake.devices.remove(stick)
    device_change()


def plug() -> None:
    fake.devices.insert(0, stick)
    device_change()


def _items(item: QtQuick.QQuickItem) -> list:
    """Every item under this one (list rows have no QObject parent)."""
    found = []
    for child in item.childItems():
        found.append(child)
        found.extend(_items(child))
    return found


def main() -> None:
    app = joystick_gremlin.JoystickGremlinApp([sys.argv[0]])
    wait_until(lambda: app.engine.rootObjects(), "the main window")
    out: dict = {}

    import rust_calibration  # pyright: ignore[reportMissingImports]  (test/)
    from rust_modules import (
        DriverInputModel,  # pyright: ignore[reportMissingImports]  (test/)
    )
    from rust_viewer import (  # pyright: ignore[reportMissingImports]  (test/)
        DeviceLiveState,
        ModuleClaimedInputModel,
    )

    from gremlin.ui import device_models

    # Calibration's list while the stick is there (its module's slug).
    modules = rust_calibration.Sticks()
    slugs = modules.slugs()
    out["calibration-modules-plugged"] = len(slugs)
    slug = slugs[0] if slugs else ""

    # The screens set to the stick while it is unplugged.
    unplug()
    device = device_models.new_device()
    device.setProperty("guid", GUID)
    series = device_models.new_axis_series()
    series.setProperty("guid", GUID)
    live = DeviceLiveState()
    live.guid = GUID
    claimed = ModuleClaimedInputModel()
    claimed.guid = GUID
    setup = DriverInputModel()
    setup.loadDevice(GUID, "pJoy Pro")
    calibration = rust_calibration.Axes(slug)

    def look() -> dict:
        return {
            "input-configuration": device.rowCount(),
            "axis-graph": (
                series.property("axisCount") if series.property("guid") else 0
            ),
            "live-values": sum(1 for i in range(200) if live.kindAt(i)),
            "claimed": claimed._device is not None,
            "module-setup-rows": setup.rowCount(),
            "module-setup-save-refused": bool(setup.saveBlockedReason()),
            "calibration-axes": calibration.rows(),
            "calibration-modules": modules.rows(),
        }

    out["unplugged"] = look()
    plug()
    out["plugged-in"] = look()
    unplug()
    out["unplugged-again"] = look()
    plug()
    out["back"] = look()

    # A button held and a hat pushed as the stick goes: let go of.
    wrapper = Joystick()[UUID]
    wrapper.button(3).update(True)
    from gremlin.types import HatDirection

    wrapper.hat(1).update(HatDirection.North)
    seen: list = []
    event_handler.EventListener().joystick_event.connect(
        lambda e: seen.append(
            (e.event_type.name, e.identifier, e.is_pressed, str(e.value))
        )
        if e.device_guid == UUID
        else None,
        QtCore.Qt.ConnectionType.DirectConnection,
    )
    unplug()
    out["let-go"] = sorted(seen)
    out["held-after"] = [wrapper.button(3).is_pressed, str(wrapper.hat(1).direction)]
    plug()

    # HidHide re-reads its list when a stick comes or goes (its reading of
    # the PC's devices stood in for: counted, not run).
    from rust_hidhide import (
        HidHideModel,  # pyright: ignore[reportMissingImports]  (test/)
    )

    from gremlin import hidhide_driver

    reads: list[int] = []
    real_list = hidhide_driver.list_hid_devices
    real_present = hidhide_driver.driver_present
    hidhide_driver.list_hid_devices = lambda *a: reads.append(1) or []  # type: ignore[assignment]
    hidhide_driver.driver_present = lambda: False  # type: ignore[assignment]
    hide = HidHideModel()
    unplug()
    plug()
    import rust_models  # pyright: ignore[reportMissingImports]  (test/)

    rust_models.settle(100)
    out["hidhide-reads"] = len(reads)
    hidhide_driver.list_hid_devices = real_list  # type: ignore[assignment]
    hidhide_driver.driver_present = real_present  # type: ignore[assignment]
    hide.delete()

    # Auto Mapping Tool: a tick stays when a stick plugged in or out rebuilds the list.
    engine = app.engine
    component = QtQml.QQmlComponent(
        engine,
        QtCore.QUrl.fromLocalFile(str(ROOT / "qml" / "DialogAutoMappingTool.qml")),
    )
    mapper = component.create()
    if mapper is None:
        out["auto-mapping-tool"] = "failed: " + component.errorString()
    else:
        # Rows are made only for a window on screen (off-screen here).
        mapper.setProperty("visible", True)
        wait_until(
            lambda: any("CheckBox" in o.metaObject().className()
                        for o in _items(mapper.contentItem())),
            "the tool's rows", 5000, fail=False,
        )
        boxes = [
            o for o in _items(mapper.contentItem())
            if "CheckBox" in o.metaObject().className()
            and o.property("text") not in (None, "")
            and "claim" not in str(o.property("text")).lower()
        ]
        first = boxes[0] if boxes else None
        name = first.property("text") if first else ""
        if first is not None:
            first.setProperty("checked", True)
        unplug()
        plug()
        QtTest.QTest.qWait(300)
        again = [
            o for o in _items(mapper.contentItem())
            if "CheckBox" in o.metaObject().className()
            and o.property("text") == name
        ]
        out["auto-mapping-tool"] = {
            "box": bool(name),
            "ticked-after-replug": [bool(o.property("checked")) for o in again],
        }
        mapper.close()

    print("RESULT " + json.dumps(out), flush=True)
    smoke_exit(0)


if __name__ == "__main__":
    main()
