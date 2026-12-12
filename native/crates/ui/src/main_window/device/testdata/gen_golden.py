# -*- coding: utf-8; -*-
# SPDX-License-Identifier: GPL-3.0-only
"""Writes golden.json: what the real Python InputIdentifier, DeviceListModel and
Device (gremlin/ui/device.py) do for scripted calls over fakes, so the Rust rules
(main_window/device.rs) can be compared with them.

Run from the repo root with the Poetry interpreter and a temporary USERPROFILE:
    python native/crates/ui/src/main_window/device/testdata/gen_golden.py

The fakes (the Rust test repeats their formulas):
  osc_label(t, id)            "OSC - {type} {id}"
  shown_name(guid)            "Stick {first 8}"; ValueError("no name") for BAD_NAME
  references.input_label      "{type} {id} on {first 8}"; RuntimeError for id 77
  hardware.device_info(guid)  STICK or EMPTY below; ValueError otherwise
Every fake call is recorded as text; the Rust fakes record the same texts.
"""

from __future__ import annotations

import json
import pathlib
import sys
import uuid
from types import SimpleNamespace
from typing import Any

ROOT = pathlib.Path(__file__).resolve().parents[7]
sys.path.insert(0, str(ROOT))

from PySide6 import QtCore  # noqa: E402

app = QtCore.QCoreApplication.instance() or QtCore.QCoreApplication([])

import dill  # noqa: E402
import gremlin.osc_persist as osc_persist  # noqa: E402
import gremlin.ui.device as dev  # noqa: E402
from gremlin import (  # noqa: E402
    device_aliases,
    device_initialization,
    event_handler,
    references,
)
from gremlin.modules import hardware  # noqa: E402
from gremlin.osc import OSC_DEVICE_UUID  # noqa: E402
from gremlin.signal import signal  # noqa: E402
from gremlin.types import InputType  # noqa: E402

OUT = pathlib.Path(__file__).with_name("golden.json")
STICK = uuid.UUID("11111111-2222-3333-4444-555555555555")
EMPTY = uuid.UUID("22222222-2222-3333-4444-555555555555")
BAD_NAME = uuid.UUID("33333333-2222-3333-4444-555555555555")
PAD = uuid.UUID("44444444-2222-3333-4444-555555555555")


class Guid:
    """dill.GUID: str() is the uuid text, .uuid the uuid."""

    def __init__(self, value: uuid.UUID) -> None:
        self.uuid = value

    def __str__(self) -> str:
        return str(self.uuid)


CALLS: list[str] = []
SEEN: set[int] = set()


def err(exc: BaseException) -> dict:
    return {"error": type(exc).__name__, "message": str(exc)}


def fake_osc_label(input_type: InputType, input_id: int) -> str:
    CALLS.append(f"osc_label:{InputType.to_string(input_type)}:{input_id}")
    return f"OSC - {InputType.to_string(input_type)} {input_id}"


def fake_shown_name(guid: Any) -> str:  # noqa: ANN401
    guid = getattr(guid, "uuid", guid)
    CALLS.append(f"shown_name:{guid}")
    if guid == BAD_NAME:
        raise ValueError("no name")
    return f"Stick {str(guid)[:8]}"


def fake_input_label(
    input_type: InputType,
    input_id: Any,  # noqa: ANN401
    device: Any = None,  # noqa: ANN401
    mapping: Any = None,  # noqa: ANN401
) -> str:
    device = getattr(device, "uuid", device)
    CALLS.append(
        f"input_label:{InputType.to_string(input_type)}:{input_id}:{device}:{mapping}"
    )
    if input_id == 77:
        raise RuntimeError("boom")
    where = str(device)[:8] if device is not None else str(mapping)
    return f"{InputType.to_string(input_type)} {input_id} on {where}"


def fake_device_info(guid: Any) -> Any:  # noqa: ANN401
    CALLS.append(f"device_info:{guid}")
    key = uuid.UUID(str(guid)) if not isinstance(guid, uuid.UUID) else guid
    if key == STICK:
        return SimpleNamespace(
            device_guid=Guid(STICK),
            axis_count=3,
            button_count=5,
            hat_count=2,
            axis_map=[SimpleNamespace(axis_index=i) for i in (1, 2, 4)],
            uuid=STICK,
        )
    if key == EMPTY:
        return SimpleNamespace(
            device_guid=Guid(EMPTY),
            axis_count=0,
            button_count=0,
            hat_count=0,
            axis_map=[],
            uuid=EMPTY,
        )
    raise ValueError("device not found")


class FakeMapping:
    pass


class FakeDatabase:
    def get_mapping(self, device: Any) -> str:  # noqa: ANN401
        CALLS.append("get_mapping")
        return "MAP"


class FakeListener(QtCore.QObject):
    device_change_event = QtCore.Signal()
    joystick_event = QtCore.Signal(object)


LISTENER = FakeListener()
event_handler.EventListener = lambda: LISTENER  # type: ignore[assignment,misc]
osc_persist.osc_label = fake_osc_label
device_aliases.shown_name = fake_shown_name
references.input_label = fake_input_label
hardware.device_info = fake_device_info
dev.DeviceDatabase = FakeDatabase  # type: ignore[misc]


def take_calls() -> list[str]:
    out = list(CALLS)
    CALLS.clear()
    return out


def guid_of(spec: str | None) -> Any:  # noqa: ANN401
    return None if spec is None else uuid.UUID(spec)


def id_of(spec: Any) -> Any:  # noqa: ANN401
    if isinstance(spec, list):
        return (spec[0], bool(spec[1]))
    return spec


def ident_case(guid: str | None, kind: str | None, ident: object) -> dict:
    CALLS.clear()
    made = dev.InputIdentifier(
        guid_of(guid), None if kind is None else InputType.to_enum(kind), id_of(ident)
    )
    out: dict = {"guid": guid, "type": kind, "id": ident, "valid": made.isValid}
    try:
        out["label"] = made.label
    except Exception as exc:  # noqa: BLE001
        out["label"] = err(exc)
    out["label_calls"] = take_calls()
    try:
        out["linear"] = made.linear_index
    except Exception as exc:  # noqa: BLE001
        out["linear"] = err(exc)
    out["linear_calls"] = take_calls()
    # Signal: deviceNamesChanged makes `changed`.
    seen = []
    made.changed.connect(lambda: seen.append("changed"))
    signal.deviceNamesChanged.emit()
    out["changed_on_names"] = len(seen)
    made.deleteLater()
    return out


def identifiers() -> list[dict]:
    osc = str(OSC_DEVICE_UUID)
    logical = str(dill.UUID_LogicalDevice)
    keyboard = str(dill.UUID_Keyboard)
    s = str(STICK)
    cases = [
        (None, None, None),
        (s, None, None),
        (None, "axis", 1),
        (s, "axis", None),
        (s, "axis", 1),
        (s, "axis", 4),
        (s, "axis", 3),
        (s, "button", 1),
        (s, "button", 5),
        (s, "hat", 2),
        (s, "key", 4),
        (s, "mouse", 1),
        (s, "virtual-button", 1),
        (s, "button", 77),
        (str(BAD_NAME), "button", 1),
        (str(EMPTY), "axis", 1),
        (str(PAD), "button", 1),
        (osc, "button", 3),
        (osc, "axis", 0),
        (osc, "hat", 1),
        (osc, "button", [30, False]),
        (logical, "button", 2),
        (logical, "axis", 1),
        (keyboard, "key", [30, False]),
        (keyboard, "key", [30, True]),
        (s, "button", [30, False]),
        (s, "axis", [30, False]),
        (s, "hat", [30, False]),
    ]
    return [ident_case(*c) for c in cases]


def equality() -> list[dict]:
    s = str(STICK)
    e = str(EMPTY)
    items = [
        (None, None, None),
        (s, "axis", 1),
        (s, "axis", 2),
        (s, "button", 1),
        (e, "axis", 1),
        (s, "key", [30, False]),
        (s, "key", [30, True]),
    ]
    made = [
        dev.InputIdentifier(
            guid_of(g), None if k is None else InputType.to_enum(k), id_of(i)
        )
        for g, k, i in items
    ]
    out = []
    for a in range(len(items)):
        for b in range(len(items)):
            out.append(
                {
                    "a": a,
                    "b": b,
                    "equal": made[a] == made[b],
                    "unequal": made[a] != made[b],
                }
            )
    return [{"items": items, "pairs": out}]


# ---- DeviceListModel ----


def row(i: int) -> Any:  # noqa: ANN401
    guid = uuid.UUID(int=(0xAB0000 + i))
    return SimpleNamespace(
        device_guid=Guid(guid),
        axis_count=i + 1,
        button_count=10 * i,
        hat_count=i % 3,
        product_id=0xB10A + i * 0x21,
        vendor_id=0x044F if i % 2 == 0 else 0x3344,
        joystick_id=i,
        vjoy_id=-1 if i < 2 else i - 1,
    )


LISTS = {
    "input": [row(0), row(1)],
    "physical": [row(2), row(3), row(4)],
    "vjoy": [row(5)],
    "joystick": [row(0), row(1), row(2), row(5)],
    "information": [(row(6), ""), (row(7), "left out: vJoy off"), (row(8), "Xbox pad")],
}


def dev_row(r: Any) -> dict:  # noqa: ANN401
    return {
        "guid": str(r.device_guid),
        "axes": r.axis_count,
        "buttons": r.button_count,
        "hats": r.hat_count,
        "pid": r.product_id,
        "vid": r.vendor_id,
        "joy": r.joystick_id,
        "vjoy": r.vjoy_id,
    }


class Lists:
    """Which list each `device_initialization` call gives."""

    state = dict(LISTS)


def make_source() -> None:
    def make(key: str):  # noqa: ANN202
        def call() -> Any:  # noqa: ANN401
            CALLS.append(f"list:{key}")
            return list(Lists.state[key])

        return call

    device_initialization.input_devices = make("input")
    device_initialization.physical_devices = make("physical")
    device_initialization.vjoy_devices = make("vjoy")
    device_initialization.joystick_devices = make("joystick")
    device_initialization.information_devices = make("information")
    device_initialization.shown_name = fake_shown_name


class Recorder:
    def __init__(self, model: Any) -> None:  # noqa: ANN401
        self.events: list[Any] = []
        model.modelAboutToBeReset.connect(lambda: self.events.append("begin"))
        model.modelReset.connect(lambda: self.events.append("end"))
        model.dataChanged.connect(
            lambda a, b, roles=None: self.events.append(
                ["data", a.row(), b.row(), [int(r) for r in roles]]
            )
        )
        for name in ("deviceTypeChanged", "selectedIndexChanged", "deviceChanged"):
            sig = getattr(model, name, None)
            if sig is not None:
                sig.connect(lambda n=name: self.events.append(n))

    def take(self) -> list[Any]:
        out = self.events
        self.events = []
        return out


def cell(model: Any, r: int, role: int) -> Any:  # noqa: ANN401
    try:
        value = model.data(model.createIndex(r, 0), role)
    except Exception as exc:  # noqa: BLE001
        return err(exc)
    return {"value": value}


def list_model() -> list[dict]:
    make_source()
    out = []
    CALLS.clear()
    model = dev.DeviceListModel()
    rec = Recorder(model)
    base = int(QtCore.Qt.ItemDataRole.UserRole)

    def snap(step: str) -> dict:
        rows = model.rowCount()
        cells = {}
        for r in list(range(-1, rows + 1)):
            for role in list(range(base + 1, base + 11)) + [base, base + 11, 0]:
                cells[f"{r}:{role}"] = cell(model, r, role)
        return {
            "step": step,
            "rows": rows,
            "device_type": model.property("deviceType"),
            "selected": model.property("selectedIndex"),
            "events": rec.take(),
            "calls": take_calls(),
            "cells": cells,
        }

    out.append(snap("construct"))
    # roles
    out[-1]["roles"] = {int(k): bytes(v).decode() for k, v in model.roleNames().items()}
    for step, action in [
        ("same type", lambda: model.setProperty("deviceType", "all")),
        ("physical", lambda: model.setProperty("deviceType", "physical")),
        ("select 1", lambda: model.setProperty("selectedIndex", 1)),
        ("select 1 again", lambda: model.setProperty("selectedIndex", 1)),
        ("select 9", lambda: model.setProperty("selectedIndex", 9)),
        ("select -1", lambda: model.setProperty("selectedIndex", -1)),
        ("select 0", lambda: model.setProperty("selectedIndex", 0)),
        ("names changed", lambda: model._names_changed()),
        ("update", lambda: LISTENER.device_change_event.emit()),
        ("virtual", lambda: model.setProperty("deviceType", "virtual")),
        ("input", lambda: model.setProperty("deviceType", "input")),
        ("information", lambda: model.setProperty("deviceType", "information")),
        ("names changed (info)", lambda: model._names_changed()),
        ("update (info)", lambda: model.update_model()),
        ("bogus type", lambda: model.setProperty("deviceType", "bogus")),
        ("update (bogus)", lambda: model.update_model()),
        ("back to all", lambda: model.setProperty("deviceType", "all")),
    ]:
        CALLS.clear()
        action()
        out.append(snap(step))
    # empty list and names changed
    Lists.state["joystick"] = []
    model.update_model()
    rec.take()
    take_calls()
    model._names_changed()
    out.append(snap("empty list, names changed"))
    # the devices change signals
    signal.deviceNamesChanged.emit()
    out.append(snap("empty list, signal deviceNamesChanged"))
    Lists.state["joystick"] = list(LISTS["joystick"])
    signal.profileChanged.emit()
    out.append(snap("profileChanged signal"))
    return [
        {
            "lists": {
                k: (
                    [
                        dev_row(r)
                        if not isinstance(r, tuple)
                        else [dev_row(r[0]), r[1]]
                        for r in v
                    ]
                )
                for k, v in LISTS.items()
            },
            "steps": out,
        }
    ]


# ---- Device ----


def device_model() -> list[dict]:
    make_source()
    from gremlin import shared_state

    items: dict[str, Any] = {}

    class Item:
        def __init__(self, text: str | None) -> None:
            self.action_name = text

    class FakeProfile:
        def get_input_item(self, guid: Any, kind: Any, ident: int, mode: str) -> Any:  # noqa: ANN401
            CALLS.append(f"item:{guid}:{InputType.to_string(kind)}:{ident}:{mode}")
            return items.get((InputType.to_string(kind), ident, mode))

    shared_state.current_profile = FakeProfile()
    items[("axis", 2, "Default")] = Item("Pitch")
    items[("button", 1, "Default")] = Item(None)
    items[("button", 2, "Alt")] = Item("Fire")
    items[("hat", 1, "Alt")] = Item("")

    CALLS.clear()
    model = dev.Device()
    rec = Recorder(model)
    base = int(QtCore.Qt.ItemDataRole.UserRole)
    steps = []

    def snap(step: str) -> dict:
        rows = model.rowCount()
        cells = {}
        for r in range(0, rows):
            for role in (base + 1, base + 5, base + 2, 0):
                cells[f"{r}:{role}"] = cell(model, r, role)
        kinds = {}
        for r in range(-2, rows + 1):
            for name, call in (("kind", model.kindAt), ("hw", model.hwIdAt)):
                try:
                    kinds[f"{name}:{r}"] = {"value": call(r)}
                except Exception as exc:  # noqa: BLE001
                    kinds[f"{name}:{r}"] = err(exc)
        idents = {}
        for r in range(-1, rows + 1):
            try:
                made = model.inputIdentifier(r)
                fresh = id(made) not in SEEN
                SEEN.add(id(made))
                idents[str(r)] = {
                    "guid": str(made.device_guid),
                    "type": InputType.to_string(made.input_type),
                    "id": made.input_id,
                    "created": fresh,
                }
            except Exception as exc:  # noqa: BLE001
                idents[str(r)] = err(exc)
        return {
            "step": step,
            "rows": rows,
            "guid": model.property("guid"),
            "events": rec.take(),
            "calls": take_calls(),
            "cells": cells,
            "kinds": kinds,
            "identifiers": idents,
        }

    steps.append(snap("construct"))
    s, e = str(STICK), str(EMPTY)
    plan = [
        ("guid '' (no device)", lambda: model.setProperty("guid", "")),
        ("unknown guid", lambda: model.setProperty("guid", str(PAD))),
        (
            "device list changed (wanted PAD, still gone)",
            lambda: LISTENER.device_change_event.emit(),
        ),
        ("stick", lambda: model.setProperty("guid", s)),
        ("stick again", lambda: model.setProperty("guid", s)),
        ("refresh 3", lambda: model.refreshInput(3)),
        ("mode Alt", lambda: model.setMode("Alt")),
        ("profile changed", lambda: model._profile_changed_cb()),
        ("device list changed (has device)", lambda: model._device_list_changed()),
        ("empty device", lambda: model.setProperty("guid", e)),
        ("mode Default (0 rows)", lambda: model.setMode("Default")),
        ("stick again 2", lambda: model.setProperty("guid", s)),
        ("identifiers again (cache)", lambda: None),
        ("unknown guid 2", lambda: model.setProperty("guid", str(PAD))),
        ("list changed brings it back", lambda: LISTENER.device_change_event.emit()),
    ]
    # make PAD known after the second unknown, to test "wanted comes back"
    for step, action in plan:
        CALLS.clear()
        if step == "list changed brings it back":
            orig = fake_device_info

            def back(guid: Any) -> Any:  # noqa: ANN401
                key = uuid.UUID(str(guid))
                if key == PAD:
                    CALLS.append(f"device_info:{guid}")
                    return SimpleNamespace(
                        device_guid=Guid(PAD),
                        axis_count=1,
                        button_count=1,
                        hat_count=0,
                        axis_map=[SimpleNamespace(axis_index=7)],
                        uuid=PAD,
                    )
                return orig(guid)

            hardware.device_info = back
        action()
        steps.append(snap(step))
    hardware.device_info = fake_device_info
    return [{"steps": steps}]


def main() -> None:
    data = {
        "identifiers": identifiers(),
        "equality": equality(),
        "list": list_model(),
        "device": device_model(),
    }
    OUT.write_text(json.dumps(data, indent=1, sort_keys=True), encoding="utf-8")
    print("wrote", OUT, OUT.stat().st_size)


main()
